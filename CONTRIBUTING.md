# Contributing to TRACK

Bug reports, platform reports, documentation, design and code are all useful. By taking part you agree to the [Code of Conduct](CODE_OF_CONDUCT.md).

## Without writing code

- Run TRACK on your computer and file a [platform report](https://github.com/izanmaizan/track/issues/new?template=platform_report.yml). Windows and Linux need this most.
- Report a bug with the steps that trigger it.
- Answer questions in [Discussions](https://github.com/izanmaizan/track/discussions).

## Your first pull request

1. Pick an issue and comment that you are working on it. For a larger change, open an issue first so we can agree on the approach before you spend a weekend on it.
2. Fork the repository, then create a branch from `main`.
3. Set up your system with the guide in [platforms/](platforms).
4. Make the change, and add a test when it touches logic in `track-core`.
5. Run the checks:

   ```sh
   cargo fmt --all
   cargo clippy --workspace --all-targets
   cargo test --workspace
   ```

6. Open the pull request and fill in the template. CI builds it on macOS, Windows and five Linux distributions.

@izanmaizan reviews every pull request, and nothing reaches `main` without that approval and a green CI. Small pull requests get reviewed sooner.

## Ground rules

- Drawing logic goes in `crates/track-core`, which must stay free of OS code. OS code and `unsafe` go in `platforms/`.
- Source files carry no comments. Choose names that explain the code, and write the reasons down in [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md). Every `unsafe` block needs its reason there.
- `capabilities()` reports only what the hardware and the code really do. Mouse input is never presented as pen input.
- A platform counts as working after someone has used TRACK on it, not when it compiles. Record what you tested in [docs/PLATFORM_SUPPORT.md](docs/PLATFORM_SUPPORT.md).
- Discuss a new dependency in the issue first.
- Add a line under Unreleased in [CHANGELOG.md](CHANGELOG.md) when users will notice the change.

## Commit messages

Write one short sentence in the imperative: "Add pressure for Windows pens". Explain the reason in the body if the change does not.

Contributions are licensed under the [MIT License](LICENSE).
