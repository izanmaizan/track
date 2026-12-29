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

## Windows

Each window is a `Host`: its own egui context and surface on one shared GPU device. The canvas window, one overlay per display and the toolbar all use it. `App` moves between three modes: `Off`, `Drawing` (overlays take the pointer) and `Interacting` (overlays let clicks through). The toolbar is a separate window so it stays usable in every mode.

winit and wgpu are used directly instead of eframe because TRACK needs pressure events, window levels and click-through per window.

## Why the code is the way it is

Source files carry no comments. Reasons that the code cannot show are listed here by function.

### App

- `Host::new` opens windows hidden. They are shown after the first paint so they never flash.
- `Display` measures in points, the unit all displays share. Pixels would be converted with the scale of whichever display a new window happens to open on.
- `sync_escape` registers Esc with the system while drawing takes the pointer. The cursor may be frozen, so Esc must work even if focus went astray.
- `set_mode` activates the previous app before it hides the overlays. Otherwise macOS would focus the canvas and switch to its Space. It also hides the canvas on the way in, because activating TRACK would raise it over the app being drawn on.
- `try_mode` turns everything off after an error, so a half-open overlay never swallows clicks.
- `sync_cursor` parks the cursor on the drawing before freezing it, because macOS sends touches to the window under the cursor.
- `on_touch` keeps tracking while finger drawing is off, so a resting finger does not start a stroke later.
- The last samples of a stroke arrive after the click pressure has returned to zero, so the previous pressure is kept.
- Changing settings saves after a delay, and saves run one after another so they land in order.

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

### macOS behavior

- `set_accessory` runs before the overlays are created. Only windows of accessory apps may float over another app's full-screen Space, and only windows created after the switch.
- `enable_drawing_input` asks for resting touches. Fingers near the edges often count as resting, and the edges must draw too.
- `freeze_cursor` is undone by macOS when the process exits, so a crash does not leave the cursor stuck.
