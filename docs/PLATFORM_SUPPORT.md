# Platform support

| Platform | Status |
| --- | --- |
| macOS, Apple Silicon | Works. Tested on a MacBook Air M2, macOS 26.5, one external display |
| macOS, Intel | Not tested |
| Windows | Works with a mouse, since 0.2.0. Tested on one Windows 10 computer |
| Linux, X11 | Runs, since 0.2.0. Tested on one Arch computer with i3. Mouse drawing needs testers |
| Linux, Wayland | Not tested |
| Android | Not started. Only the drawing engine compiles |

## Tested on macOS

| Feature | Result |
| --- | --- |
| Canvas rendering, all tools | Seen on screen |
| Overlay above other apps and the menu bar | Seen on screen |
| Click-through while using apps, toolbar still reachable | Checked with synthetic events |
| Pen, highlighter, arrow and undo on the overlay | Checked with synthetic events |
| PNG export from the overlay | File checked |
| SVG and PDF export | Unit tests only |
| Leaving annotation returns to the previous app | Seen once, from Chrome |
| Overlay above another app's full-screen Space | Fix made, not confirmed |
| Finger drawing on the overlay | One real stroke seen, landing where the finger was |
| Area editor: resize, move, Start | Checked with synthetic events |
| Space twice from another app | Not tested |
| Click pressure, pinch and two-finger pan | Not tested with a hand on the trackpad |
| Two displays with different scales | Overlay size and position checked |
| AI assistant drawing on the screen and the canvas | Driven through MCP, seen on screen |
| Asking AI, tidying a sketch, Mermaid code | Run with Claude Code on the screen and the canvas |
| Finding handwriting | Tried with generated handwriting only |
| Voice | Text handling has unit tests. Not tested with a person speaking |
| Plugging and unplugging a display while drawing | Not tested |

## Tested on Windows

One computer: Windows 10, Intel HD Graphics 2500, one display. That GPU has no DirectX 12, so TRACK drew on the processor.

| Feature | Result |
| --- | --- |
| Canvas and toolbar | Seen on screen |
| Overlay above other apps, see-through | Seen on screen |
| Drawing on the overlay with the pointer | Checked with synthetic events, seen on screen |
| Click-through while using apps | Checked by asking Windows which window is under the pointer |
| AI assistant drawing on the screen and the canvas | Driven through MCP, seen on screen |
| Message when TRACK cannot start | Seen on screen |
| Global shortcuts, export, a GPU with DirectX 12, several displays | Not tested |

## Tested on Linux

One computer: Arch, X11, i3 with picom, one display. It had no Vulkan driver, so TRACK used OpenGL.

| Feature | Result |
| --- | --- |
| Canvas and toolbar | Seen on screen |
| Overlay above other apps, see-through | Seen on screen. Needs a compositor such as picom |
| Overlay position | i3 places it 24 pixels too high, so the bottom edge of the screen is not covered |
| AI assistant drawing on the screen and the canvas | Driven through MCP, seen on screen |
| Drawing with the pointer, click-through, global shortcuts, export | Not tested |

## Virtual pen

Other apps accept pen input only from a HID device. On macOS that is a HIDDriverKit system extension, which needs a paid developer account, an entitlement granted by Apple and the user's approval. Windows needs a signed driver using the Virtual HID Framework. Linux can do it from user space with `uinput`. None of this exists in TRACK, and Settings shows it as not available.
