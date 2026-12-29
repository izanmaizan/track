# TRACK for Linux

Runs on X11. CI compiles it on Ubuntu, Debian, Fedora, Arch and openSUSE Tumbleweed. It has run on one Arch computer with X11 and i3; [platform support](../../docs/PLATFORM_SUPPORT.md) lists what was checked. Your [platform report](https://github.com/izanmaizan/track/issues/new?template=platform_report.yml) matters.

Download `linux-x64-preview.tar.gz` from [Releases](https://github.com/izanmaizan/track/releases/latest), unpack it and run `./track`. To build it yourself:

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

On another distribution, install a C compiler, `pkg-config`, the development files for Wayland, xkbcommon and X11, and a Vulkan or OpenGL driver. If you get it working, please add your distribution to the script.

## State

| Feature | X11 | Wayland |
| --- | --- | --- |
| Canvas | Works. Export is untested | Untested |
| Overlay on top | Works with a compositor such as picom | winit cannot place a window above others. Needs `wlr-layer-shell` |
| Global shortcuts | Untested | Not available. Needs the GlobalShortcuts portal |
| Finger positions on the touchpad | Open, through `evdev` | Open, through `evdev` |
| Pen pressure | Open | Open |

The functions to fill in are in [src/lib.rs](src/lib.rs). The [macOS adapter](../macos/src/lib.rs) shows what each one should do.

Open work: [Linux issues](https://github.com/izanmaizan/track/issues?q=is%3Aissue+is%3Aopen+label%3Alinux).
