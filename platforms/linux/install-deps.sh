#!/bin/sh
set -eu
. /etc/os-release
if [ "$(id -u)" -eq 0 ]; then root=; else root=sudo; fi
for family in $ID ${ID_LIKE:-}; do
  case "$family" in
  debian | ubuntu)
    $root apt-get update
    exec $root apt-get install -y build-essential curl pkg-config libwayland-dev \
      libxkbcommon-dev libxkbcommon-x11-0 libx11-dev libx11-xcb1 libxi6 libxcursor1 \
      libxrandr2 libvulkan1 mesa-vulkan-drivers xdg-utils
    ;;
  fedora | rhel)
    exec $root dnf install -y gcc curl pkgconf-pkg-config wayland-devel \
      libxkbcommon-devel libxkbcommon-x11 libX11-devel libX11-xcb libXi libXcursor \
      libXrandr vulkan-loader mesa-vulkan-drivers xdg-utils
    ;;
  arch)
    exec $root pacman -Syu --needed --noconfirm base-devel curl wayland libxkbcommon \
      libxkbcommon-x11 libx11 libxi libxcursor libxrandr vulkan-icd-loader xdg-utils
    ;;
  opensuse* | suse)
    exec $root zypper --non-interactive install gcc curl pkgconf wayland-devel \
      libxkbcommon-devel libxkbcommon-x11-0 libX11-devel libX11-xcb1 libXi6 \
      libXcursor1 libXrandr2 libvulkan1 Mesa-libGL1 xdg-utils
    ;;
  esac
done
echo "Unknown distribution: $ID. The packages are listed in platforms/linux/README.md." >&2
exit 1
