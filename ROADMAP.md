# Roadmap

There are no dates, because this is volunteer work. Order shows priority. Pick anything without an assignee in the [issue list](https://github.com/izanmaizan/track/issues).

## 1. Solid on macOS

- Confirm pressure, pinch and pan by hand on several trackpads.
- Confirm the overlay above full-screen apps and while displays are plugged in and out.
- Test on Intel Macs.
- Notarize the app, so it opens without a warning.

## 2. Windows and Linux out of preview

- Test the overlay, click-through and global shortcuts on real computers.
- Read finger positions: precision touchpads through Raw Input on Windows, `evdev` on Linux.
- Read pen pressure from Windows Ink and from tablets on Linux.
- Overlay on Wayland through `wlr-layer-shell`, where the compositor offers it.
- Packages: winget and MSI, Flatpak, AUR, `.deb` and `.rpm`.

## 3. Android

- Canvas app for tablets on top of `track-core`, with stylus pressure.
- Drawing over other apps, with the permission Android requires.

## 4. Drawing

- Keep screen drawings between sessions.
- Fading ink for presentations.
- Custom palettes.

## 5. AI and voice

- Talk to an assistant from inside TRACK, so "draw the login flow" needs no second app.
- Turn a rough sketch into clean shapes, or into Mermaid text.
- Recognize handwriting on the device, so a canvas can be searched.
- Work with local models.
- A set of drawing tasks with scores, to notice when a change makes assistants draw worse.
- Voice on Windows and Linux.

## Later: a virtual pen

Other apps accept pen input only from a device driver. macOS needs a HIDDriverKit extension with an entitlement from Apple, Windows needs a signed driver, and Linux can do it with `uinput`. Linux is the likely first step.
