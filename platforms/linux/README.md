# TRACK for Linux

A preview. CI compiles it on Ubuntu, Debian, Fedora, Arch and openSUSE Tumbleweed. Nobody has reported using it yet, so your [platform report](https://github.com/izanmaizan/track/issues/new?template=platform_report.yml) matters.

```sh
./platforms/linux/install-deps.sh
cargo run --release
```

The script reads `/etc/os-release` and picks the right packages. Distributions that name one of these as their base, such as Mint, Pop!_OS, Manjaro or Nobara, use the same list.

| Family | Package manager |
| --- | --- |
| Debian, Ubuntu | `apt` |
| Fedora | `dnf` |
| Arch | `pacman` |
| openSUSE | `zypper` |

On another distribution, install a C compiler, `pkg-config`, the development files for Wayland, xkbcommon and X11, and a Vulkan driver. If you get it working, please add your distribution to the script.

## State

| Feature | X11 | Wayland |
| --- | --- | --- |
| Canvas, tools, export | Untested | Untested |
| Overlay on top | Untested | winit cannot place a window above others. Needs `wlr-layer-shell` |
| Global shortcuts | Untested | Not available. Needs the GlobalShortcuts portal |
| Finger positions on the touchpad | Open, through `evdev` | Open, through `evdev` |
| Pen pressure | Open | Open |

The functions to fill in are in [src/lib.rs](src/lib.rs). The [macOS adapter](../macos/src/lib.rs) shows what each one should do.

Open work: [Linux issues](https://github.com/izanmaizan/track/issues?q=is%3Aissue+is%3Aopen+label%3Alinux).
