use std::{
    fs,
    io::{BufRead, BufReader, Read, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::Duration,
};

use anyhow::{Context as _, Result, bail, ensure};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use egui_winit::winit::event_loop::EventLoopProxy;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};
use track_core::{Bounds, Item, Kind, Point, Shape, StrokePoint};

use crate::{
    app::AppEvent,
    files,
    settings::{TEXT_SIZES, WIDTHS},
};

pub const MAX_ITEMS: usize = 500;
const MAX_POINTS: usize = 20_000;
const MAX_TEXT: usize = 5_000;
const MAX_REQUEST: u64 = 4 << 20;
const MAX_COORDINATE: f32 = 1e6;
const PICTURE_SIDE: f32 = 1200.0;
const TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Target {
    Screen,
    Canvas,
}

#[derive(Debug)]
pub enum Action {
    Look,
    Draw { items: Vec<Item>, remove: Vec<usize> },
    Undo,
    Clear,
}

pub struct Drawing {
    pub surface: &'static str,
    pub visible: Bounds,
    pub items: Vec<Arc<Item>>,
}

pub struct Request {
    pub action: Action,
    pub on: Option<Target>,
    pub reply: mpsc::Sender<Result<Drawing>>,
}

#[derive(Serialize, Deserialize)]
struct Connection {
    port: u16,
    token: String,
}

pub struct Bridge {
    file: PathBuf,
    port: u16,
    stop: Arc<AtomicBool>,
}

impl Bridge {
    pub fn open(file: PathBuf, proxy: EventLoopProxy<AppEvent>) -> Result<Self> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        let port = listener.local_addr()?.port();
        let token = secret()?;
        let connection = Connection { port, token: token.clone() };
        files::write_private(&file, &serde_json::to_vec(&connection)?)?;
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = stop.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                if stopped.load(Ordering::Relaxed) {
                    return;
                }
                let Ok(stream) = stream else { continue };
                let (token, proxy) = (token.clone(), proxy.clone());
                std::thread::spawn(move || {
                    if let Err(error) = serve(&stream, &token, &proxy) {
                        tracing::warn!("a local connection was refused: {error:#}");
                    }
                });
            }
        });
        Ok(Self { file, port, stop })
    }
}

impl Drop for Bridge {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        let _ = TcpStream::connect((Ipv4Addr::LOCALHOST, self.port));
        if read_connection(&self.file).is_ok_and(|c| c.port == self.port) {
            let _ = fs::remove_file(&self.file);
        }
    }
}

fn secret() -> Result<String> {
    let mut bytes = [0; 32];
    getrandom::fill(&mut bytes).context("no random numbers")?;
    Ok(STANDARD.encode(bytes))
}

fn proof(token: &str, challenge: &str) -> String {
    STANDARD.encode(Sha256::digest(format!("{token}{challenge}")))
}

fn read_connection(file: &Path) -> Result<Connection> {
    Ok(serde_json::from_slice(&fs::read(file)?)?)
}

fn serve(stream: &TcpStream, token: &str, proxy: &EventLoopProxy<AppEvent>) -> Result<()> {
    stream.set_read_timeout(Some(TIMEOUT))?;
    let mut reader = BufReader::new(stream.take(MAX_REQUEST));
    let mut line = String::new();
    reader.read_line(&mut line)?;
    let mut answer = stream;
    writeln!(answer, "{}", proof(token, line.trim_end()))?;
    line.clear();
    reader.read_line(&mut line)?;
    let (tool, arguments) = authorize(&line, token)?;
    let result = parse(&tool, arguments)
        .and_then(|(action, on)| {
            let (reply, answer) = mpsc::channel();
            let drew = matches!(action, Action::Draw { .. });
            let request = Request { action, on, reply };
            proxy.send_event(AppEvent::Assistant(request)).ok().context("TRACK is closing")?;
            let drawing = answer.recv_timeout(TIMEOUT).context("TRACK did not answer")??;
            describe(&drawing, tool == "get_drawing", drew)
        })
        .unwrap_or_else(|error| failure(&error));
    writeln!(answer, "{result}")?;
    Ok(())
}

fn authorize(line: &str, token: &str) -> Result<(String, Value)> {
    #[derive(Deserialize)]
    struct Call {
        token: String,
        tool: String,
        arguments: Value,
    }
    let call: Call = serde_json::from_str(line).ok().context("not a TRACK request")?;
    ensure!(call.token == token, "wrong token");
    Ok((call.tool, call.arguments))
}

pub fn call(file: &Path, tool: &str, arguments: &Value) -> Result<Value> {
    const CLOSED: &str = "TRACK is not reachable. Ask the user to open TRACK and turn on \
        \"Let AI assistants draw\" in its Settings.";
    let Connection { port, token } = read_connection(file).ok().context(CLOSED)?;
    let stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).ok().context(CLOSED)?;
    stream.set_read_timeout(Some(TIMEOUT * 2))?;
    let (mut reader, mut stream) = (BufReader::new(&stream), &stream);
    let challenge = secret()?;
    writeln!(stream, "{challenge}")?;
    let mut line = String::new();
    reader.read_line(&mut line)?;
    ensure!(line.trim_end() == proof(&token, &challenge), CLOSED);
    writeln!(stream, "{}", json!({ "token": token, "tool": tool, "arguments": arguments }))?;
    line.clear();
    reader.read_line(&mut line)?;
    serde_json::from_str(&line).context("TRACK closed the connection")
}

pub fn failure(error: &anyhow::Error) -> Value {
    json!({ "content": [{ "type": "text", "text": format!("{error:#}") }], "isError": true })
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Mark {
    Pen,
    Highlighter,
    Line,
    Arrow,
    Rectangle,
    Ellipse,
    Text,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    r#type: Mark,
    points: Vec<[f32; 2]>,
    text: Option<String>,
    color: Option<String>,
    size: Option<f32>,
}

fn parse(tool: &str, arguments: Value) -> Result<(Action, Option<Target>)> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Arguments {
        #[serde(default)]
        items: Vec<Entry>,
        #[serde(default)]
        remove: Vec<usize>,
        surface: Option<Target>,
    }
    let arguments = if arguments.is_null() { json!({}) } else { arguments };
    let Arguments { items, remove, surface } = serde_json::from_value(arguments)?;
    let action = match tool {
        "get_drawing" => Action::Look,
        "undo" => Action::Undo,
        "clear" => Action::Clear,
        "draw" => {
            ensure!(!items.is_empty() || !remove.is_empty(), "items is empty");
            ensure!(items.len() <= MAX_ITEMS, "at most {MAX_ITEMS} items per call");
            let points: usize = items.iter().map(|e| e.points.len()).sum();
            ensure!(points <= MAX_POINTS, "at most {MAX_POINTS} points per call");
            let items = items.into_iter().enumerate();
            let items = items.map(|(i, e)| item(e).with_context(|| format!("item {i}")));
            Action::Draw { items: items.collect::<Result<_>>()?, remove }
        }
        _ => bail!("unknown tool: {tool}"),
    };
    Ok((action, surface))
}

fn item(entry: Entry) -> Result<Item> {
    let Entry { r#type: mark, points, text, color, size } = entry;
    let inside = |v: &f32| v.is_finite() && v.abs() <= MAX_COORDINATE;
    ensure!(points.iter().flatten().all(inside), "a coordinate is out of range");
    let points: Vec<_> = points.into_iter().map(|[x, y]| Point::new(x, y)).collect();
    let [r, g, b] = color.as_deref().map_or(Ok([229, 72, 45]), rgb)?;
    let range = if mark == Mark::Text { TEXT_SIZES } else { WIDTHS };
    let default = match mark {
        Mark::Text => 24.0,
        Mark::Highlighter => 22.0,
        _ => 4.0,
    };
    let size = size.unwrap_or(default);
    ensure!(range.contains(&size), "size must be {} to {}", range.start(), range.end());
    let shape = |shape| {
        let [from, to] = points[..] else { bail!("this type needs exactly two points") };
        ensure!(from != to, "the two points are the same");
        Ok(Kind::Shape { shape, from, to })
    };
    let kind = match mark {
        Mark::Pen | Mark::Highlighter => {
            ensure!(!points.is_empty(), "points is empty");
            Kind::Freehand(points.iter().map(|&pos| StrokePoint { pos, width: 1.0 }).collect())
        }
        Mark::Line => shape(Shape::Line)?,
        Mark::Arrow => shape(Shape::Arrow)?,
        Mark::Rectangle => shape(Shape::Rectangle)?,
        Mark::Ellipse => shape(Shape::Ellipse)?,
        Mark::Text => {
            let [pos] = points[..] else { bail!("text needs exactly one point") };
            let text = text.filter(|t| !t.trim().is_empty()).context("text is empty")?;
            ensure!(text.len() <= MAX_TEXT, "text is too long");
            Kind::Text { pos, text, size }
        }
    };
    let alpha = if mark == Mark::Highlighter { 102 } else { 255 };
    let width = if mark == Mark::Text { 1.0 } else { size };
    Ok(Item { kind, color: [r, g, b, alpha], width })
}

fn rgb(text: &str) -> Result<[u8; 3]> {
    let hex = text.strip_prefix('#').filter(|h| h.len() == 6);
    let value = hex.and_then(|h| u32::from_str_radix(h, 16).ok());
    let [_, r, g, b] = value.context("color must look like #e5482d")?.to_be_bytes();
    Ok([r, g, b])
}

fn describe(drawing: &Drawing, picture: bool, drew: bool) -> Result<Value> {
    let area = |b: Bounds| json!([b.min.x, b.min.y, b.max.x, b.max.y].map(f32::round));
    let mut content = Vec::new();
    let mut about = json!({
        "surface": drawing.surface,
        "visible_area": area(drawing.visible),
        "item_count": drawing.items.len(),
    });
    if picture {
        let recent = drawing.items.iter().enumerate().rev().take(MAX_ITEMS).rev();
        about["items"] = recent
            .map(|(index, item)| {
                let [r, g, b, _] = item.color;
                let mut entry = json!({
                    "index": index,
                    "type": match &item.kind {
                        Kind::Freehand(_) => "stroke",
                        Kind::Shape { shape: Shape::Line, .. } => "line",
                        Kind::Shape { shape: Shape::Arrow, .. } => "arrow",
                        Kind::Shape { shape: Shape::Rectangle, .. } => "rectangle",
                        Kind::Shape { shape: Shape::Ellipse, .. } => "ellipse",
                        Kind::Text { .. } => "text",
                    },
                    "area": area(item.bounds()),
                    "color": format!("#{r:02x}{g:02x}{b:02x}"),
                });
                if let Kind::Text { text, .. } = &item.kind {
                    entry["text"] = text.as_str().into();
                }
                entry
            })
            .collect();
    }
    if drew {
        about["note"] = "Call get_drawing to see how it looks.".into();
    }
    content.push(json!({ "type": "text", "text": about.to_string() }));
    if picture {
        let view = drawing.items.iter().map(|i| i.bounds()).fold(drawing.visible, Bounds::union);
        let scale = (PICTURE_SIDE / view.width().max(view.height())).min(1.0);
        let data = STANDARD.encode(files::picture(&drawing.items, view, scale, "#c4c4c4")?);
        content.push(json!({ "type": "image", "data": data, "mimeType": "image/png" }));
    }
    Ok(json!({ "content": content, "isError": false }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn draw(items: Value) -> Result<Vec<Item>> {
        match parse("draw", json!({ "items": items }))? {
            (Action::Draw { items, .. }, _) => Ok(items),
            _ => unreachable!(),
        }
    }

    #[test]
    fn marks_become_ink() {
        let items = draw(json!([
            { "type": "text", "points": [[10, 20]], "text": "Login", "size": 30 },
            { "type": "arrow", "points": [[0, 0], [50, 5]], "color": "#246ee0" },
            { "type": "highlighter", "points": [[0, 0], [9, 9], [20, 0]] },
        ]))
        .unwrap();
        let text = Kind::Text { pos: Point::new(10.0, 20.0), text: "Login".into(), size: 30.0 };
        assert_eq!(items[0].kind, text);
        assert_eq!((items[1].color, items[1].width), ([0x24, 0x6e, 0xe0, 255], 4.0));
        assert_eq!((items[2].color[3], items[2].width), (102, 22.0));
    }

    #[test]
    fn a_program_on_an_old_port_learns_nothing() {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let file = std::env::temp_dir().join(format!("track-bridge-{port}.json"));
        let connection = Connection { port, token: secret().unwrap() };
        fs::write(&file, serde_json::to_vec(&connection).unwrap()).unwrap();
        let impostor = std::thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(&stream);
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            writeln!(&stream, "{line}").unwrap();
            let mut rest = String::new();
            let _ = reader.read_to_string(&mut rest);
            line + &rest
        });
        assert!(call(&file, "get_drawing", &Value::Null).is_err());
        let _ = fs::remove_file(&file);
        let heard = impostor.join().unwrap();
        assert!(!heard.contains(&connection.token) && !heard.contains("get_drawing"));
    }

    #[test]
    fn every_tool_can_name_a_surface() {
        for tool in ["get_drawing", "undo", "clear"] {
            let (_, on) = parse(tool, json!({ "surface": "canvas" })).unwrap();
            assert_eq!(on, Some(Target::Canvas));
            assert_eq!(parse(tool, Value::Null).unwrap().1, None);
        }
    }

    #[test]
    fn bad_input_is_refused_with_a_reason() {
        for (bad, reason) in [
            (json!([]), "empty"),
            (json!([{ "type": "line", "points": [[0, 0]] }]), "two points"),
            (json!([{ "type": "pen", "points": [[1e30, 0]] }]), "out of range"),
            (json!([{ "type": "pen", "points": [[0, 0]], "size": 900 }]), "size must be"),
            (json!([{ "type": "pen", "points": [[0, 0]], "color": "#éa12" }]), "color"),
            (json!([{ "type": "text", "points": [[0, 0]], "text": " " }]), "text is empty"),
        ] {
            let error = format!("{:#}", draw(bad.clone()).unwrap_err());
            assert!(error.contains(reason), "{bad} gave {error}");
        }
    }

    #[test]
    fn strangers_are_turned_away() {
        let line =
            |token: &str| json!({ "token": token, "tool": "clear", "arguments": {} }).to_string();
        assert!(authorize(&line("right"), "right").is_ok());
        assert!(authorize(&line("wrong"), "right").is_err());
        assert!(authorize("POST / HTTP/1.1", "right").is_err());
    }

    #[test]
    fn the_picture_covers_ink_outside_the_visible_area() {
        let items = draw(json!([{ "type": "line", "points": [[0, 0], [2400, 0]] }])).unwrap();
        let visible = Bounds { min: Point::default(), max: Point::new(100.0, 100.0) };
        let items = items.into_iter().map(Arc::new).collect();
        let reply = describe(&Drawing { surface: "canvas", visible, items }, true, false).unwrap();
        let png = STANDARD.decode(reply["content"][1]["data"].as_str().unwrap()).unwrap();
        let width = u32::from_be_bytes(png[16..20].try_into().unwrap());
        assert!((1190..=1200).contains(&width), "{width}");
    }
}
