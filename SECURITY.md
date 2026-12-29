# Security

Please report a vulnerability [privately on GitHub](https://github.com/izanmaizan/track/security/advisories/new), not in a public issue. Include the version, your system and the steps to reproduce it.

Only the latest release receives fixes.

## What TRACK can access

- **Network:** nothing. TRACK opens no connections. A link in Settings opens in your browser.
- **Screen:** TRACK draws above other windows and never captures them.
- **Keyboard:** shortcuts are registered with the system. The optional Space shortcut needs Input Monitoring on macOS. It checks whether a key is Space and stores no keys.
- **Files:** TRACK writes its settings and canvas to your app data folder, and exports to `Pictures/TRACK`.
