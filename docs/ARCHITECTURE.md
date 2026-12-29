# Architecture

```
apps/desktop            windows, interface and files
crates/track-core       strokes, undo, geometry, tessellation and export; no OS code
crates/track-platform   types shared by the platform adapters
platforms/macos         adapter: AppKit windows, touches, permissions
platforms/windows       adapter, preview
platforms/linux         adapter, preview
platforms/android       plan only
```

Every adapter re-exports `track-platform` and offers the same functions. `main.rs` imports the one for the current system as `platform`, so the rest of the app has no OS checks. An adapter crate is empty on other systems, which lets `cargo test --workspace` run everywhere.

## Flow of a stroke

1. A pointer event (`surface.rs`) or a trackpad touch (`app.rs`) becomes a `PointerSample`.
2. `Surface::sample` smooths it and adds it to the current gesture.
3. On release the item enters the `Document`, which keeps undo snapshots that share items.
4. `tessellate` turns it into triangles in world coordinates, cached per zoom level.
5. egui and wgpu draw them. Export goes item to SVG, and PNG and PDF are made from that SVG.

Opaque ink uses lyon. See-through ink is unioned with `i_triangle` so it does not darken where it overlaps itself.

## Flow of an assistant's drawing

1. The AI app starts `track mcp`, a second process that speaks MCP on stdin and stdout (`mcp.rs`).
2. That process reads the port and token from `assistant.json` and passes the call to the running app over 127.0.0.1 (`bridge.rs`).
3. The bridge thread checks the token and the input, then sends the request to the event loop and waits.
4. `App::assist` picks the surface, changes the `Document` and answers with the items, which `get_drawing` also renders as PNG.

## Windows

Each window is a `Host`: its own egui context and surface on one shared GPU device. The canvas window, one overlay per display and the toolbar all use it. `App` moves between three modes: `Off`, `Drawing` (overlays take the pointer) and `Interacting` (overlays let clicks through). The toolbar is a separate window so it stays usable in every mode.

winit and wgpu are used directly instead of eframe because TRACK needs pressure events, window levels and click-through per window.

## Why the code is the way it is

Source files carry no comments. Reasons that the code cannot show are listed here by function.

### App

- `show_problem` exists because a Windows release build has no console, and an app that cannot start would close without a word.
- `wgpu` is listed for Windows and Linux only to turn on their graphics backends. `egui-wgpu` turns on Metal by itself.
- Windows uses DirectX 12 only. OpenGL has no see-through windows there and crashed on an Intel HD 2500. Without a suitable GPU, DirectX 12 draws on the processor.
- `Gpu::new` asks for `DxgiFromVisual`, the only way DirectX 12 draws a see-through window. With the default the overlay would be black.
- `Gpu::for_window` opens a device for each window on Windows. When DirectX 12 draws on the processor (WARP), windows that share a device pick up each other's size, and the drawing lands outside the screen.
- `Host::new` opens windows hidden. They are shown after the first paint so they never flash.
- `Display` measures in points, the unit all displays share. Pixels would be converted with the scale of whichever display a new window happens to open on.
- `sync_escape` registers Esc with the system while drawing takes the pointer. The cursor may be frozen, so Esc must work even if focus went astray.
- `set_mode` activates the previous app before it hides the overlays. Otherwise macOS would focus the canvas and switch to its Space. It also hides the canvas on the way in, because activating TRACK would raise it over the app being drawn on.
- `try_mode` turns everything off after an error, so a half-open overlay never swallows clicks.
- `sync_cursor` parks the cursor on the drawing before freezing it, because macOS sends touches to the window under the cursor.
- `on_touch` keeps tracking while finger drawing is off, so a resting finger does not start a stroke later.
- The last samples of a stroke arrive after the click pressure has returned to zero, so the previous pressure is kept.
- Changing settings saves after a delay, and saves run one after another so they land in order.

### AI assistants and voice

- `mcp` is written by hand. The server has four tools and no streaming, so an SDK with an async runtime would be larger than the code it replaces. It answers both the current protocol, which has no handshake, and older versions, which start with `initialize`.
- `main` handles `track mcp` before logging starts, because stdout belongs to the protocol.
- `Bridge` uses a token as well as the loopback address. Any program or web page on the computer can reach a local port, but only the user's own programs can read the file.
- `call` asks for a proof before it sends anything. After a crash `assistant.json` can point to a port that another program has taken since.
- `assist` uses the click-through mode for the screen, so an assistant never takes the pointer or the focus.
- `picture` puts the ink on grey. Black and white ink would vanish on a paper of the same color.
- `insert` leaves a stroke in progress alone, and adds everything as one undo step.
- `Ask::start` runs the user's own Claude Code, so TRACK holds no API key. The flags take away its built-in tools, other MCP servers and the user's settings. The Mermaid request may only look.
- `folders` adds the usual install places, because an app opened from Finder gets a short PATH.
- `seen` holds the items of the last `get_drawing`. An index in `remove` points there, so a change made by the user in between cannot make it hit another item.
- `show_message` shows an answer from Claude without logging it, because it can repeat what is in the drawing.
- `asking_permission` lets clicks through the overlay until the system dialogs are answered.
- `groups` reads nearby strokes as one picture. One picture of the whole canvas would make the words too small.
- `read_handwriting` keeps several guesses per line and skips language correction, which would bend Indonesian words into English ones.
- `Transcript` keeps finished sentences, because the recognizer starts over after a pause.
- `Dictation` refuses to use Apple's servers unless the setting allows it, instead of falling back silently.

### Drawing engine

- `Document` history stores lists of items shared through `Arc`. A snapshot costs one pointer per item, and every kind of edit undoes the same way.
- `tessellate` uses lyon for opaque ink. lyon draws nothing for a single point, so dots use the same route as see-through ink.
- `to_svg` applies opacity to the group, because overlapping segments of one item would darken otherwise.
- `to_png` limits the image size. Two marks far apart on an infinite canvas could ask for gigabytes of pixels.
- The box around selected text is estimated from the number of characters. Measure the font if it needs to be exact.
- `DoublePressDetector` ignores Space soon after another key, because two spaces after a word are text.
- `TouchTracker` cancels the stroke when a second finger lands, and waits until every finger has lifted.

### Unsafe code in the macOS adapter

- `view`: the handle borrows a live window, so its pointer is a valid `NSView`. All callers run on the main thread, where winit runs its event loop.
- `watch_keys` and `watch_touches`: AppKit passes an event that is valid for the duration of the call. The touch handler returns the event it was given, as AppKit requires.
- `Monitor::drop`: the token came from AppKit and is removed exactly once.
- `speech`: the calls have no safety conditions beyond valid arguments. Pointers passed to the two blocks are valid for the duration of the call and are not kept, and the recognizer may pass null, which `as_ref` covers. `Dictation::drop` stops the engine before it removes the tap.

### macOS behavior

- `set_accessory` runs before the overlays are created. Only windows of accessory apps may float over another app's full-screen Space, and only windows created after the switch.
- `enable_drawing_input` asks for resting touches. Fingers near the edges often count as resting, and the edges must draw too.
- `freeze_cursor` is undone by macOS when the process exits, so a crash does not leave the cursor stuck.
