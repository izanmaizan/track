# Security

Please report a vulnerability [privately on GitHub](https://github.com/izanmaizan/track/security/advisories/new), not in a public issue. Include the version, your system and the steps to reproduce it.

Only the latest release receives fixes.

## What TRACK can access

- **Network:** nothing by default. A link in Settings opens in your browser. Two settings change this, and both start off:
  - "Let AI assistants draw" listens on 127.0.0.1 only. A program needs the token in `assistant.json`, which only your user account can read. An assistant can read, add to, undo and clear your drawing, and what it reads goes to the service behind it.
  - "Allow Apple's servers" lets macOS send speech to Apple while you dictate.
- **Microphone:** used only between starting and stopping voice. TRACK stores no sound.
- **Screen:** TRACK draws above other windows and never captures them.
- **Keyboard:** shortcuts are registered with the system. The optional Space shortcut needs Input Monitoring on macOS. It checks whether a key is Space and stores no keys.
- **Files:** TRACK writes its settings and canvas to your app data folder, and exports to `Pictures/TRACK`.
