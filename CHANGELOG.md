# Changelog

All notable changes are listed here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow [Semantic Versioning](https://semver.org).

## [Unreleased]

### Changed

- While finger drawing, the key hints are a list on the left side, and Tab shows every key.

## [0.2.1] - 2026-12-29

### Fixed

- Key hints say Ctrl instead of Cmd on Windows and Linux, and the link to an exported file no longer mentions Finder there.

## [0.2.0] - 2026-12-29

TRACK now starts on Windows and Linux. Both are still previews, tried on one computer each. AI, voice and handwriting search are new.

### Added

- AI assistants can read and add to the drawing through MCP, with `track mcp`. Off by default.
- Writing by voice on macOS, with M.
- Asking Claude from inside TRACK, typed or spoken, with I. It can also tidy a sketch or turn it into Mermaid code. Needs Claude Code.
- Finding typed and handwritten words on the canvas, with Cmd+F. Handwriting is read on the Mac itself.
- `draw` can replace items in one undo step.

### Fixed

- TRACK 0.1.0 closed at once on Windows and Linux, because it was built without their graphics backends.
- On Windows a problem at the start now shows a message, and the download no longer needs the Visual C++ runtime.
- Messages now show while the trackpad is the drawing area.
- Permission dialogs for the microphone can be clicked while drawing on the screen.

## [0.1.0] - 2026-12-29

First public release. macOS is the tested platform. The Windows and Linux builds compile and pass the unit tests, but nobody has used them yet.

### Added

- The trackpad as drawing area, with Option+Tab or Space twice, and an editor for the area on screen.
- Drawing over other apps on every display, with a floating toolbar and a click-through mode.
- An infinite canvas that saves itself.
- Pen, highlighter, eraser, line, arrow, rectangle, ellipse, text, selection, undo and redo.
- Click pressure on Force Touch trackpads.
- PNG, SVG and PDF export.
- Preview adapters for Windows and Linux.

[Unreleased]: https://github.com/izanmaizan/track/compare/v0.2.1...HEAD
[0.2.1]: https://github.com/izanmaizan/track/compare/v0.2.0...v0.2.1
[0.2.0]: https://github.com/izanmaizan/track/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/izanmaizan/track/releases/tag/v0.1.0
