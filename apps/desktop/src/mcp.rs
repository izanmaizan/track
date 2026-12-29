use std::{
    io::{self, BufRead, Write},
    path::Path,
};

use anyhow::Result;
use serde_json::{Value, json};

use crate::bridge;

const MODERN: &str = "2026-07-28";
const LEGACY: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];
const VERSION_KEY: &str = "io.modelcontextprotocol/protocolVersion";

const INSTRUCTIONS: &str = "TRACK is a drawing app on the user's computer. It has an infinite \
canvas and a transparent layer over the screen. Call get_drawing first to learn the visible area \
in points (x grows right, y grows down) and to see what is already there, place new marks inside \
that area without covering existing ones, then call get_drawing again to check the result. TRACK \
never shows you the user's screen, only the ink.";

pub fn serve(connection: &Path) -> Result<()> {
    let call = |tool: &str, arguments: &Value| {
        bridge::call(connection, tool, arguments).unwrap_or_else(|error| bridge::failure(&error))
    };
    let mut out = io::stdout().lock();
    for line in io::stdin().lock().lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        if let Some(reply) = answer(&line, call) {
            writeln!(out, "{reply}")?;
            out.flush()?;
        }
    }
    Ok(())
}

fn answer(line: &str, call: impl Fn(&str, &Value) -> Value) -> Option<Value> {
    let Ok(message) = serde_json::from_str::<Value>(line) else {
        return Some(error(&Value::Null, -32700, "Parse error"));
    };
    let id = message.get("id")?;
    let method = message.get("method")?.as_str()?;
    let params = &message["params"];
    let version = params["_meta"][VERSION_KEY].as_str();
    if let Some(requested) = version
        && requested != MODERN
        && !LEGACY.contains(&requested)
    {
        let mut reply = error(id, -32022, "Unsupported protocol version");
        reply["error"]["data"] = json!({ "supported": supported(), "requested": requested });
        return Some(reply);
    }
    let info = json!({ "name": "track", "title": "TRACK", "version": env!("CARGO_PKG_VERSION") });
    let mut result = match method {
        "initialize" => {
            let asked = params["protocolVersion"].as_str().unwrap_or_default();
            let version = LEGACY.into_iter().find(|v| *v == asked).unwrap_or(LEGACY[0]);
            json!({
                "protocolVersion": version,
                "capabilities": { "tools": {} },
                "serverInfo": info,
                "instructions": INSTRUCTIONS,
            })
        }
        "server/discover" => json!({
            "supportedVersions": supported(),
            "capabilities": { "tools": {} },
            "_meta": { "io.modelcontextprotocol/serverInfo": info },
            "instructions": INSTRUCTIONS,
            "ttlMs": 3_600_000,
            "cacheScope": "public",
        }),
        "ping" => json!({}),
        "tools/list" => json!({ "tools": tools(), "ttlMs": 3_600_000, "cacheScope": "public" }),
        "tools/call" => {
            let name = params["name"].as_str().unwrap_or_default();
            if !tools().as_array()?.iter().any(|tool| tool["name"] == name) {
                return Some(error(id, -32602, &format!("Unknown tool: {name}")));
            }
            call(name, &params["arguments"])
        }
        _ => return Some(error(id, -32601, "Method not found")),
    };
    if version == Some(MODERN) {
        result["resultType"] = "complete".into();
    }
    Some(json!({ "jsonrpc": "2.0", "id": id, "result": result }))
}

fn supported() -> Vec<&'static str> {
    [MODERN].into_iter().chain(LEGACY).collect()
}

fn error(id: &Value, code: i32, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

fn tools() -> Value {
    let surface = json!({
        "type": "string",
        "enum": ["screen", "canvas"],
        "description": "screen is the layer over the user's apps, canvas is the TRACK window. \
            Leave it out to use the one the user has open.",
    });
    let only_surface = json!({
        "type": "object",
        "additionalProperties": false,
        "properties": { "surface": surface },
    });
    json!([
        {
            "name": "get_drawing",
            "title": "Look at the drawing",
            "description": "Returns the surface in use, its visible area in points, a list of the \
                items on it and a picture of the ink. The picture has a grey background and never \
                contains the user's screen.",
            "inputSchema": only_surface,
            "annotations": { "readOnlyHint": true, "openWorldHint": false },
        },
        {
            "name": "draw",
            "title": "Draw and write",
            "description": "Adds ink and text to TRACK, and takes away the items listed in remove. \
                One undo takes back the whole call. \
                Coordinates are points in the space reported by get_drawing.",
            "inputSchema": {
                "type": "object",
                "additionalProperties": false,
                "required": ["items"],
                "properties": {
                    "surface": surface,
                    "remove": {
                        "type": "array",
                        "items": { "type": "integer", "minimum": 0 },
                        "description": "Items to take away in the same step, by their index in \
                            the last get_drawing. Use it to replace marks. Leave out the user's \
                            marks unless they asked to change them.",
                    },
                    "items": {
                        "type": "array",
                        "maxItems": bridge::MAX_ITEMS,
                        "items": {
                            "type": "object",
                            "additionalProperties": false,
                            "required": ["type", "points"],
                            "properties": {
                                "type": {
                                    "type": "string",
                                    "enum": [
                                        "pen", "highlighter", "line", "arrow", "rectangle",
                                        "ellipse", "text",
                                    ],
                                },
                                "points": {
                                    "type": "array",
                                    "minItems": 1,
                                    "items": {
                                        "type": "array",
                                        "items": { "type": "number" },
                                        "minItems": 2,
                                        "maxItems": 2,
                                    },
                                    "description": "[x, y] pairs. pen and highlighter: the path, \
                                        smoothed into a curve. line and arrow: start, end. \
                                        rectangle and ellipse: two opposite corners. text: the \
                                        top left corner.",
                                },
                                "text": {
                                    "type": "string",
                                    "description": "Only for text. Break lines yourself with \
                                        newlines. A character is about 0.5 times the size wide, a \
                                        line 1.2 times the size high. Latin letters only.",
                                },
                                "color": {
                                    "type": "string",
                                    "pattern": "^#[0-9a-fA-F]{6}$",
                                    "description": "Defaults to #e5482d. On the screen surface the \
                                        background is unknown, so avoid black and white.",
                                },
                                "size": {
                                    "type": "number",
                                    "description": "Stroke width, 1 to 80, default 4 (highlighter \
                                        22). For text the font size, 8 to 160, default 24.",
                                },
                            },
                        },
                    },
                },
            },
            "annotations": {
                "readOnlyHint": false, "destructiveHint": true, "openWorldHint": false,
            },
        },
        {
            "name": "undo",
            "title": "Undo",
            "description": "Undoes the last change on the surface, which may be the user's.",
            "inputSchema": only_surface,
            "annotations": { "destructiveHint": true, "openWorldHint": false },
        },
        {
            "name": "clear",
            "title": "Clear",
            "description": "Removes everything on the surface, including the user's own \
                drawing. Only when the user asks. undo brings it back.",
            "inputSchema": only_surface,
            "annotations": { "destructiveHint": true, "openWorldHint": false },
        },
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(message: Value) -> Option<Value> {
        answer(
            &message.to_string(),
            |tool, arguments| json!({ "content": [], "tool": tool, "arguments": arguments }),
        )
    }

    #[test]
    fn older_clients_get_the_handshake_they_expect() {
        let hello = |version: &str| {
            ask(json!({ "id": 1, "method": "initialize", "params": { "protocolVersion": version } }))
                .unwrap()["result"]["protocolVersion"]
                .clone()
        };
        assert_eq!(hello("2025-06-18"), "2025-06-18");
        assert_eq!(hello("1999-01-01"), "2025-11-25");
        assert_eq!(ask(json!({ "method": "notifications/initialized" })), None);
        let list = ask(json!({ "id": "a", "method": "tools/list" })).unwrap();
        assert_eq!(list["id"], "a");
        assert_eq!(list["result"]["tools"].as_array().unwrap().len(), 4);
        assert!(list["result"].get("resultType").is_none());
    }

    #[test]
    fn current_clients_need_no_handshake() {
        let meta = |version: &str| json!({ VERSION_KEY: version });
        let found = ask(
            json!({ "id": 1, "method": "server/discover", "params": { "_meta": meta(MODERN) } }),
        )
        .unwrap();
        assert_eq!(found["result"]["supportedVersions"][0], MODERN);
        assert_eq!(found["result"]["resultType"], "complete");
        let params = json!({ "_meta": meta("2099-01-01") });
        let refused = ask(json!({ "id": 2, "method": "tools/list", "params": params })).unwrap();
        assert_eq!(refused["error"]["code"], -32022);
        assert_eq!(refused["error"]["data"]["requested"], "2099-01-01");
    }

    #[test]
    fn only_known_tools_reach_the_app() {
        let call = |name: &str| {
            let params = json!({ "name": name, "arguments": { "items": [] } });
            ask(json!({ "id": 1, "method": "tools/call", "params": params })).unwrap()
        };
        assert_eq!(call("draw")["result"]["tool"], "draw");
        assert_eq!(call("format_disk")["error"]["code"], -32602);
        assert_eq!(answer("{ half", |_, _| Value::Null).unwrap()["error"]["code"], -32700);
    }
}
