# Tasks: Milestone 1
Status: not started

- [ ] 1. Add dependencies (clap, anyhow, thiserror, serde, toml, freedesktop-desktop-entry 0.8, nucleo-matcher 0.3, zbus 6, notify-rust 4, wait-timeout) and the lib/bin split. Done: `cargo build`.
- [ ] 2. `index`: `AppEntry { id, name, generic_name, keywords, path }`, `scan(dirs) -> Vec<AppEntry>`, using `tests/fixtures/applications/`. Done: `cargo test index`.
- [ ] 3. `config`: `~/.config/summon/config.toml` with `[aliases] browser = "org.mozilla.firefox"`; a missing file means defaults. Done: `cargo test config`.
- [ ] 4. `matcher`: `best(query, apps, aliases) -> Match::{Confident(id), Ambiguous(Vec<id>), None}`; tests for "fire fox", "firefx", aliases, close scores. Done: `cargo test matcher`.
- [ ] 5. `launcher`: `KstartLauncher` runs `kstart --application <id>` with a 5 s time limit, kills it on timeout, returns typed errors. Done: unit tests on the argument building plus a manual run.
- [ ] 6. `closer::kwin`: build the script text (unit-tested), load it, run it, wait for the callback (2 s time limit), unload it. Done: `cargo test closer` plus closing KCalc by hand.
- [ ] 7. `closer::units`: list and SIGTERM `app-<id>@*` units over systemd D-Bus. Done: manual test with KCalc started from a terminal vs. through kstart.
- [ ] 8. `notify` + `cli`: subcommands `open`, `close`, `list`; notification and stderr message on each result; exit codes. Done: `cargo run -- list`, then open and close kcalc.
- [ ] 9. Full verify (fmt, clippy, tests); tick the roadmap boxes; update architecture.md with the modules that actually shipped.

