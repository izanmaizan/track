# TRACK for Android

Not started. There is no app to install yet. The drawing engine, `crates/track-core`, compiles for `aarch64-linux-android`, and CI checks that on every change.

An Android device has no trackpad. The goal is a canvas for tablets with stylus pressure first, and drawing over other apps second.

## Plan

1. A small Android app that shows a `track-core` document through wgpu, using winit's Android support.
2. Stylus input: position, pressure and eraser from `MotionEvent`.
3. A touch interface. The desktop panels are too small for fingers.
4. Drawing over other apps in a foreground service with the `SYSTEM_ALERT_WINDOW` permission.

To start, comment on the [Android issues](https://github.com/izanmaizan/track/issues?q=is%3Aissue+is%3Aopen+label%3Aandroid) so we can agree on the first step.

```sh
rustup target add aarch64-linux-android
cargo check -p track-core --target aarch64-linux-android
```
