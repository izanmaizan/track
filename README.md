<p align="center">
  <img src="docs/images/banner.png" alt="TRACK: draw on your screen with the trackpad you already have. The logo, a trackpad with a vermilion ink stroke, and an orange crab holding a stylus standing on top of it" width="100%">
</p>

<p align="center">
  <a href="https://github.com/izanmaizan/track/actions/workflows/ci.yml"><img src="https://github.com/izanmaizan/track/actions/workflows/ci.yml/badge.svg" alt="CI status"></a>
  <a href="https://github.com/izanmaizan/track/releases/latest"><img src="https://img.shields.io/github/v/release/izanmaizan/track?color=D9502F" alt="Latest release"></a>
  <a href="LICENSE"><img src="https://img.shields.io/github/license/izanmaizan/track?color=D9502F" alt="MIT license"></a>
  <a href="CONTRIBUTING.md"><img src="https://img.shields.io/badge/contributions-welcome-D9502F" alt="Contributions welcome"></a>
  <a href="#support"><img src="https://img.shields.io/badge/donate-GitHub%20or%20QRIS-D9502F" alt="Donate through GitHub Sponsors or QRIS"></a>
</p>

<p align="center">
  <img src="https://openstrack.vercel.app/api/stats" alt="Views and clones of this repository in the last 14 days" width="800">
</p>

<p align="center">
  <a href="https://openstrack.vercel.app">Website</a> ·
  <a href="#install">Install</a> ·
  <a href="#ai-assistants-and-voice">AI and voice</a> ·
  <a href="#keys">Keys</a> ·
  <a href="ROADMAP.md">Roadmap</a> ·
  <a href="CONTRIBUTING.md">Contributing</a> ·
  <a href="CHANGELOG.md">Changelog</a>
</p>

Press <kbd>Option</kbd>+<kbd>Tab</kbd> and the whole trackpad becomes a drawing surface over whatever is on your screen. Circle a number in a meeting, sketch an arrow on a design, or explain a diagram while teaching. Press <kbd>Esc</kbd> and your cursor is back.

<img src="docs/images/desktop.jpg" alt="Ink drawn over a macOS desktop: a circle around a coastline on the wallpaper, an arrow and the word wow, with the TRACK toolbar above" width="100%">

You do not need a stylus, an S Pen or a drawing tablet. Your finger on the trackpad is enough.

You can also dictate text, or let an AI assistant draw for you through [MCP](#ai-assistants-and-voice).

TRACK is written in Rust and draws with the GPU. It has no account and does not record your screen. Nothing leaves your computer unless you turn on AI assistants or online speech recognition.

> [!NOTE]
> TRACK is young. macOS on Apple Silicon is the platform we use and test. Windows works with a mouse and Linux runs on X11, each tested on one computer, and both need more testers. The Android app has not been started. [Platform support](docs/PLATFORM_SUPPORT.md) lists what has been checked and how.

## Your finger is where the ink is

<img src="docs/images/how-it-works.jpg" alt="A laptop with the same curve on its screen and on its trackpad, with a finger at the upper right end of the curve" width="100%">

A mouse moves a cursor from where it was. TRACK works like a pen tablet: the top right corner of the trackpad is the top right corner of the drawing area. The area keeps the proportions of your trackpad, so a circle stays a circle, and you choose which part of the screen it covers.

## What it does

<img src="docs/images/canvas.png" alt="The TRACK canvas with pen strokes, a highlighter, shapes, an arrow and text" width="100%">

- Draws over every app on every display, with a mode that lets clicks through to the app underneath.
- Has an infinite canvas with pan, zoom, and dots, grid or lined paper. It saves by itself.
- Includes pen, highlighter, eraser, line, arrow, rectangle, ellipse, text and selection, with undo for all of them.
- Reads click pressure on Force Touch trackpads, so the pen gets wider as you press harder.
- Exports transparent PNG and SVG, and PDF from the canvas.

## AI assistants and voice

<img src="docs/images/assistant.gif" alt="Illustration: the TRACK crab speaks, and its voice becomes a line that turns into a flow chart on a laptop" width="100%">

New in 0.2.0. Voice still needs testers.

**Ask from inside TRACK.** Press <kbd>I</kbd> while drawing or on the canvas, then type or speak: "draw a login flow". The same bar can tidy your sketch into clean shapes, or give you Mermaid code for it. TRACK runs [Claude Code](https://claude.com/claude-code) with your own account and gives it the TRACK tools only, no files and no terminal. Your request and the ink go to Claude.

**Find your handwriting, on macOS.** Press <kbd>Cmd</kbd>+<kbd>F</kbd> on the canvas. Apple's Vision reads the handwriting on your Mac and nothing is sent anywhere. Typed text can be found on every system.

**Let another assistant draw.** TRACK is an [MCP](https://modelcontextprotocol.io) server. Open Settings, turn on "Let AI assistants draw", and copy the command or the settings for your AI app. For Claude Code it looks like this:

```sh
claude mcp add --scope user track -- /Applications/TRACK.app/Contents/MacOS/track mcp
```

Keep TRACK open and ask for something like "draw the login flow on my TRACK canvas".

| Tool | What it does |
| --- | --- |
| `get_drawing` | Returns the ink as data and as a picture. Your screen is never in it |
| `draw` | Adds pen strokes, highlights, lines, arrows, rectangles, ellipses and text, and can replace items |
| `undo` | Takes back the last change |
| `clear` | Removes everything. Undo brings it back |

TRACK shows a message each time an assistant does something. It is off by default.

**Write by voice, on macOS.** Press <kbd>M</kbd> while drawing or on the canvas, and talk. This needs the app built with `platforms/macos/bundle.sh`, because macOS gives the microphone only to apps that say why they want it. macOS recognizes some languages without a connection. For the others, Indonesian among them, allow Apple's servers in Settings.

## Install

### Download

Get the latest build from [Releases](https://github.com/izanmaizan/track/releases/latest).

| System | File | State |
| --- | --- | --- |
| <img src="docs/images/logos/apple.svg" alt="" height="16"> macOS 12 or newer | `macos-universal.zip` | Tested on Apple Silicon |
| <img src="docs/images/logos/windows.svg" alt="" height="16"> Windows, 64-bit | `windows-x64-preview.zip` | Works with a mouse. Tested on Windows 10 |
| <img src="docs/images/logos/linux.svg" alt="" height="16"> Linux, 64-bit | `linux-x64-preview.tar.gz` | Runs on X11. Tested on Arch, mouse drawing needs testers |

On macOS, move `TRACK.app` to Applications. The app is not notarized by Apple yet, so the first launch is blocked: open System Settings, Privacy & Security, and choose Open Anyway.

### Homebrew on macOS

```sh
brew tap izanmaizan/tap
brew trust --cask izanmaizan/tap/track-draw
brew install --cask track-draw
```

Homebrew asks you to trust a tap that is not its own, which is what the second line does. The first launch is blocked here too.

### Build from source

You need [Rust](https://rustup.rs) 1.95 or newer.

```sh
git clone https://github.com/izanmaizan/track.git
cd track
cargo run --release
```

macOS also needs the Xcode command line tools (`xcode-select --install`). On Linux, run `./platforms/linux/install-deps.sh` first. It recognizes Debian, Ubuntu, Fedora, Arch, openSUSE and distributions based on them.

Each platform has its own guide: [macOS](platforms/macos), [Windows](platforms/windows), [Linux](platforms/linux), [Android](platforms/android).

## Keys

These work from any app on macOS. Change them in Settings.

| Action | Key |
| --- | --- |
| Trackpad as drawing area, on or off | <kbd>Option</kbd>+<kbd>Tab</kbd> |
| Draw on the screen with the pointer | <kbd>Cmd</kbd>+<kbd>Shift</kbd>+<kbd>A</kbd> |
| Switch between drawing and using apps | <kbd>Cmd</kbd>+<kbd>Shift</kbd>+<kbd>D</kbd> |
| Open the canvas and Settings | <kbd>Cmd</kbd>+<kbd>Shift</kbd>+<kbd>C</kbd> |

<details>
<summary>All other keys</summary>

| Action | Key |
| --- | --- |
| Start drawing | <kbd>Space</kbd> twice |
| Choose the area on screen, then Start | <kbd>Space</kbd> twice, hold the second press |
| Stop | <kbd>Esc</kbd> |
| Tools: select, pen, highlighter, eraser, line, arrow, rectangle, ellipse, text | <kbd>V</kbd> <kbd>P</kbd> <kbd>H</kbd> <kbd>E</kbd> <kbd>L</kbd> <kbd>A</kbd> <kbd>R</kbd> <kbd>O</kbd> <kbd>T</kbd> |
| Write by voice, on macOS | <kbd>M</kbd> |
| Ask AI | <kbd>I</kbd> |
| Find on the canvas | <kbd>Cmd</kbd>+<kbd>F</kbd> |
| Colors | <kbd>1</kbd> to <kbd>6</kbd> |
| Undo, redo | <kbd>Cmd</kbd>+<kbd>Z</kbd>, <kbd>Cmd</kbd>+<kbd>Shift</kbd>+<kbd>Z</kbd> |
| Clear everything | <kbd>Cmd</kbd>+<kbd>Backspace</kbd> |
| Export PNG | <kbd>Cmd</kbd>+<kbd>E</kbd> |
| Reset zoom | <kbd>Cmd</kbd>+<kbd>0</kbd> |
| Quit | <kbd>Cmd</kbd>+<kbd>Q</kbd> |

Space works from other apps only with Input Monitoring permission. On Windows and Linux, read Ctrl for Cmd. The drawing area key there is Ctrl+Alt+D, but reading the trackpad is not implemented yet.

</details>

## Where it is going

<img src="docs/images/vision.gif" alt="Illustration of the goal: three laptops and a tablet, each with a finger drawing. The line on each trackpad appears larger on the screen above it" width="100%">

On every system, the whole trackpad is the pen and it covers the whole drawing area. On a tablet, the screen itself is. The animation is an illustration of the goal, not a recording of the app. The [roadmap](ROADMAP.md) has the steps, and most of them are open for anyone to take.

| Platform | Canvas | Draw on screen | Trackpad as drawing area | AI assistants | Voice |
| --- | --- | --- | --- | --- | --- |
| <img src="docs/images/logos/apple.svg" alt="" height="16"> [macOS](platforms/macos) | Works | Works | Works | Works | New, needs testers |
| <img src="docs/images/logos/windows.svg" alt="" height="16"> [Windows](platforms/windows) | Works | Works with a mouse | Planned | Through MCP | Planned |
| <img src="docs/images/logos/linux.svg" alt="" height="16"> [Linux](platforms/linux) | Runs, needs testers | Runs, needs testers | Planned | Through MCP | Planned |
| <img src="docs/images/logos/android.svg" alt="" height="16"> [Android](platforms/android) | Planned | Planned | Does not apply | Planned | Planned |

## How it is built

```
apps/desktop            windows, interface and files
crates/track-core       strokes, undo, geometry, tessellation and export
crates/track-platform   types shared by the platform adapters
platforms/              one folder per operating system
website/                openstrack.vercel.app, built with Astro
```

The drawing engine knows nothing about operating systems. It has unit tests and also compiles for Android. All unsafe code sits in the platform adapters. [Architecture](docs/ARCHITECTURE.md) follows a stroke from finger to pixel, and [Input](docs/INPUT_SYSTEM.md) explains what macOS allows an app to read.

Built on [egui](https://github.com/emilk/egui), [wgpu](https://github.com/gfx-rs/wgpu), [winit](https://github.com/rust-windowing/winit), [lyon](https://github.com/nical/lyon), [iTriangle](https://github.com/iShape-Rust/iTriangle) and [resvg](https://github.com/linebender/resvg).

## Known limits

- TRACK is not a virtual pen tablet. Photoshop, Krita and other apps do not receive pen input from it.
- macOS gives finger positions only to the focused app, so finger drawing stops when another app comes to the front.
- Drawings on the screen are gone when TRACK quits, unless you export them. The canvas is saved.

## Contributing

You do not need to know Rust to help. A [platform report](https://github.com/izanmaizan/track/issues/new?template=platform_report.yml) from your Windows or Linux computer tells us more than a week of guessing.

For code, start with [CONTRIBUTING.md](CONTRIBUTING.md) and the issues labeled [good first issue](https://github.com/izanmaizan/track/issues?q=is%3Aissue+is%3Aopen+label%3A%22good+first+issue%22). Questions and ideas go to [Discussions](https://github.com/izanmaizan/track/discussions). [GOVERNANCE.md](GOVERNANCE.md) describes how decisions are made and how contributors become maintainers.

<a href="https://github.com/izanmaizan/track/graphs/contributors"><img src="https://contrib.rocks/image?repo=izanmaizan/track" alt="Contributors"></a>

## Support

TRACK is free. Donations go toward Apple notarization, so the app opens without a warning, and toward testing on Windows and Linux.

<a href="https://github.com/sponsors/izanmaizan"><img src="docs/images/coffee.png" alt="The TRACK crab raising a coffee mug with the GitHub logo on it" width="260"></a>

[Buy me a coffee on GitHub Sponsors](https://github.com/sponsors/izanmaizan), once or monthly, from anywhere. From Indonesia, use Saweria:

<a href="https://saweria.co/izanmaizan"><img src="docs/images/saweria-qr.svg" alt="QR code that opens saweria.co/izanmaizan" width="180"></a>

<img src="docs/images/logos/saweria.svg" alt="" height="28" align="top"> Scan the code with your phone camera, not a banking app, or open [saweria.co/izanmaizan](https://saweria.co/izanmaizan), then pay with QRIS or another Indonesian payment method.

## License

TRACK was created by [izanmaizan](https://github.com/izanmaizan) and is available under the [MIT License](LICENSE).

The crab is an original character inspired by [Ferris](https://rustacean.net), the mascot of the Rust community. TRACK is not affiliated with the Rust Foundation. The mascot and the device illustrations were made with Gemini and Google Flow. The desktop and canvas pictures show the real app with sample drawings; the desktop one is put together from separate captures of the wallpaper and the TRACK windows.
