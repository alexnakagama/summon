# Conventions

> Initial conventions for a new codebase; refine as code lands.

## Layout
- One module per responsibility (see [architecture.md](architecture.md)); `main.rs` stays thin (CLI wiring only).
- Library logic in `src/lib.rs` + modules so it can be unit-tested; binary in `src/main.rs`.

## Errors
- `thiserror` for typed errors inside modules; `anyhow` at the binary/CLI boundary.
- No `unwrap()`/`expect()` outside tests and truly impossible cases (comment why).
- User-facing failures ("no app matches 'xyz'") go to a notification and stderr, not a panic.

## Testing
- Pure logic (command parsing, `.desktop` parsing, matching, building `kstart`/unit-name arguments) gets unit tests.
- Side effects (spawning, D-Bus/KWin, audio, notifications) sit behind traits; tests use fakes.
- `.desktop` parsing tests use fixture files under `tests/fixtures/`, not the real system dirs.

## Logging
- `tracing` with `RUST_LOG` control; log transcripts and match scores at `debug`.

## Naming
- Rust defaults (`snake_case` fns/modules, `CamelCase` types). Desktop app ids keep their `.desktop` file stem.
