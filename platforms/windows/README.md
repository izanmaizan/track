# TRACK for Windows

Works with a mouse, tested on one Windows 10 computer; [platform support](../../docs/PLATFORM_SUPPORT.md) lists what was checked. Your [platform report](https://github.com/izanmaizan/track/issues/new?template=platform_report.yml) matters.

Download `windows-x64-preview.zip` from [Releases](https://github.com/izanmaizan/track/releases/latest), unpack it and open `track.exe`. It is not signed, so Windows may warn you the first time.

To build it yourself, install [Rust](https://rustup.rs) and the Visual Studio C++ build tools, then:

```powershell
cargo run --release
```

## State

| Feature | State |
| --- | --- |
| Canvas, tools | Works. Export is untested here |
| Overlay on top, click-through | Works |
| Global shortcuts | Through global-hotkey, untested here |
| Show an exported file in Explorer | Written, untested |
| Finger positions on the touchpad | Open. Precision touchpads report them through Raw Input (HID usage page 0x0D, usage 0x05) |
| Pen pressure | Open. `WM_POINTER` messages |
| Give focus back to the previous app | Open. `GetForegroundWindow` and `SetForegroundWindow` |

The functions to fill in are in [src/lib.rs](src/lib.rs). The [macOS adapter](../macos/src/lib.rs) shows what each one should do.

Open work: [Windows issues](https://github.com/izanmaizan/track/issues?q=is%3Aissue+is%3Aopen+label%3Awindows).
