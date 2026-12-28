# HexaHub

HexaHub is the start of all Hexa apps, for Windows, written in Rust with egui/eframe.
It is one of the Hexa apps, which look and work alike. `README.md` says what it can do.

## Code
- `find.rs`: the list of apps, finding them (installed or in `Releases`), and recent files.
- `start.rs`: starting programs, and HexaAI, which is a small server shown in the browser. `hub.rs`: the window.

## Checks
- Run `cargo test` before every commit.
- `tests/ui.rs` uses the window off-screen and starts nothing.
- `cargo test --test real -- --ignored` starts HexaGrid and HexaAI for a moment. HexaAI must not be running.

## Rules
- A new Hexa app needs an entry in `find::APPS`; HexaAI stays last (`AI`).
- HexaAI must be started in its own folder. Stop it only if this app started it. Never change its files.
- There is no website, because a page cannot start programs.
- The look comes from `vendor/hexa-ui`, a copy of the shared `Software\Shared\hexa-ui`. Never edit the copy: change the
  shared one and run `Software\Shared\sync.ps1`. Without that folder, leave the shared look as it is and say so.
- For colours use `hexa_ui::Palette` or this app's own theme constants. Dark is the default and greys stay neutral.
- Phones get `phone/index.html` instead, in the shell of `Software\Shared\android`. A new app goes into both lists.
- Releases are made only with `Software\release.ps1`. Raise the version in `Cargo.toml` first.
- Commit every finished change once its tests pass. Push and publish only when asked.
- The `target` folder holds only build output.
- The code is public, under 0BSD (`LICENSE`): commit no private data, addresses or keys. After changing a library or font, run
  `python -X utf8 Shared/licence/make.py <App>` in the `Software` folder, which renews `THIRD-PARTY.txt`.
