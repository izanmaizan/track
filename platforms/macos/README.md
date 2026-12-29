# TRACK for macOS

The reference platform. Needs macOS 12 or newer.

```sh
xcode-select --install
cargo run
```

## Build the app

```sh
./platforms/macos/bundle.sh            # target/TRACK.app for this Mac
./platforms/macos/bundle.sh dev        # faster build for testing
./platforms/macos/bundle.sh universal  # Apple Silicon and Intel, needs both Rust targets
```

The app is signed ad hoc. macOS treats every rebuild as a new app, so Input Monitoring has to be allowed again: remove TRACK from the list in System Settings, then add it back.

## What the adapter does

| Task | API |
| --- | --- |
| Finger positions | `NSTouch` through a local event monitor |
| Click pressure | `NSEvent.pressure` |
| Trackpad size and Force Touch | IORegistry |
| Overlay above full-screen apps | Window level and collection behavior, as an accessory app |
| Voice | `SFSpeechRecognizer` and `AVAudioEngine`, only in the built app |
| Space from other apps | Global event monitor, with Input Monitoring |

Open work: [macOS issues](https://github.com/izanmaizan/track/issues?q=is%3Aissue+is%3Aopen+label%3Amacos).
