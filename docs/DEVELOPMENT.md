# Development

Set up your system with the guide in [platforms/](../platforms), then:

```sh
cargo run
cargo fmt --all
cargo clippy --workspace --all-targets
cargo test --workspace
```

On macOS and Linux, `HOME=$(mktemp -d) cargo run` starts with an empty profile and leaves your own drawings alone. `RUST_LOG=track=debug` prints what the input code sees.

You can lint the other desktop platforms without leaving yours:

```sh
rustup target add x86_64-pc-windows-msvc x86_64-unknown-linux-gnu
cargo clippy --workspace --target x86_64-pc-windows-msvc
cargo clippy --workspace --target x86_64-unknown-linux-gnu
```

## Files TRACK writes

`settings.toml` and `canvas.json` live in the app data folder, which is `~/Library/Application Support/TRACK` on macOS. A file that cannot be read is renamed to `*.unreadable` and never overwritten.

## Dependency notes

egui 0.38.1 asks for a font crate version that was never published. TRACK depends on `epaint_default_fonts` directly and registers the font itself instead of using egui's `default_fonts` feature.

Dependencies are optimized in development builds, because tessellation runs on every frame of a stroke and is too slow without it.

`resvg` and `svg2pdf` must use the same version of `usvg`, so Dependabot leaves `resvg` alone. Update the two together by hand.

## Supporters on the website

`website/api/donations.js` receives donations from the Saweria webhook and lists the 30 newest on the website, which shows them in turns when there are more than ten. It checks the signature, masks the name and email, and stores only the masked copy. Messages with links or contact details are left out.

The Vercel project needs a public Blob store connected to it, which sets `BLOB_STORE_ID`, and the secret `SAWERIA_STREAM_KEY` with the stream key from the Saweria dashboard. Without them the function answers 503 and the website hides the list. Run its tests with `npm test` in `website`.
