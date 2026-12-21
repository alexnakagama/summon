<p align="center">
  <img src="assets/logo.svg" alt="summon logo" width="140">
</p>

<h1 align="center">summon</h1>

<p align="center">
  Offline voice launcher for KDE Plasma (Wayland) on Fedora.<br>
  Say "open firefox", "move this to the left" or "close spotify and switch to kate", and it happens.
</p>

<p align="center">
  <img alt="License: MIT" src="https://img.shields.io/badge/license-MIT-blue">
  <img alt="Rust edition 2024" src="https://img.shields.io/badge/rust-edition%202024-orange">
  <img alt="Offline" src="https://img.shields.io/badge/network-none-2de2c4">
</p>

https://github.com/user-attachments/assets/f36c8292-64ef-464c-80f1-cceeb60724ba

## Why

Reaching for the mouse to launch, find or tidy a window is slow. summon listens when you press a
shortcut, turns your speech into text **on your machine**, and drives your desktop: it opens apps,
switches between windows, tiles them, controls media and closes things gracefully.

- **Fully offline.** Speech recognition runs locally with [whisper.cpp](https://github.com/ggerganov/whisper.cpp).
  No network calls, no telemetry, no cloud APIs.
- **English only**, by design.
- **Native to Plasma.** It uses `kstart`, KWin scripts, MPRIS and `wpctl`, not screen scraping.
- **Safe by default.** Closing is graceful first, and ambiguous matches ask you instead of guessing.

> **Status:** the text CLI, speech-to-text, microphone capture and the daemon with its trigger are built.
> They haven't been tried with a real microphone yet. See the [roadmap](docs/roadmap.md).

## What you can say

| Say | What happens |
|---|---|
| "open firefox" | Launches the app (`kstart --application <id>`) |
| "switch to firefox" | Activates the app's topmost window |
| "maximize firefox", "minimize ...", "full screen ...", "restore ..." | Changes the window state |
| "move firefox to the left" / "put it on the right" | Tiles to half of the screen |
| "move firefox to desktop two" | Sends the window to another virtual desktop |
| "close firefox" | Closes it like clicking X (SIGTERM to its systemd unit is only the fallback) |
| "close this", "maximize this", "move this to the left" | Acts on the window that had focus when you started speaking |
| "pause", "play", "next song", "previous track" | Controls the active MPRIS media player |
| "volume up", "volume down", "mute", "unmute" | Changes the default output in 5% steps |
| "close spotify and switch to kate" | Chains commands with "and" / "then", in order |

"move", "put", "send" and "snap" all place a window. Filler words ("please", "the") are ignored, and
"it" refers to the previous command's app.

If a name is ambiguous or the match is weak, summon shows a notification with one button per
candidate and does nothing until you pick one.

## How it works

```
Meta+Space ──▶ summon trigger ──socket──▶ summon daemon (model stays loaded)
  mic ─▶ VAD ─▶ whisper ─▶ command parser ─▶ fuzzy matcher ─▶ launcher | closer | focuser | arranger | media | volume ─▶ notification
```

| Concern | How |
|---|---|
| Speech | `whisper-rs` with a local `ggml` English model, app names passed as the initial prompt |
| Audio | `cpal` capture with energy-based endpointing (stops after 0.8 s of silence) |
| Apps | freedesktop `.desktop` index (system, user, Flatpak), fuzzy-matched with `nucleo` |
| Opening | `kstart --application <id>`, always with a timeout |
| Windows | One-shot KWin scripts over D-Bus (`zbus`): focus, maximize, tile, move desktop, close |
| Media and volume | MPRIS over D-Bus, `wpctl` |
| Feedback | Desktop notifications (`notify-rust`) |

More detail is in [docs/architecture.md](docs/architecture.md), and the reasoning behind each choice
is in [docs/decisions/](docs/decisions/).

## Requirements

- Fedora with KDE Plasma 6 on Wayland
- A working microphone (PipeWire; check `wpctl status` lists one under Sources)
- Build only: Rust (edition 2024) plus `cmake clang-devel gcc-c++ alsa-lib-devel`

## Install

### From a release (RPM)

Download the RPM and `SHA256SUMS` from the GitHub Releases page (Fedora, x86_64):

```sh
sha256sum -c SHA256SUMS
sudo dnf install ./summon-*.x86_64.rpm
systemctl --user enable --now summon
```

### From source

```sh
sudo dnf install cmake clang-devel gcc-c++ alsa-lib-devel
git clone https://github.com/alexnakagama/summon.git
cd summon
cargo install --path .

install -D -m 644 packaging/summon.service ~/.config/systemd/user/summon.service
systemctl --user daemon-reload
systemctl --user enable --now summon
```

### Speech model

summon never downloads anything itself. Fetch the model once:

```sh
mkdir -p ~/.local/share/summon
curl -fL -o ~/.local/share/summon/ggml-base.en.bin \
  https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-base.en.bin
```

### Bind the shortcut

System Settings → Keyboard → Shortcuts → Add New → Command, enter `summon trigger`
(`~/.cargo/bin/summon trigger` for a source install, `/usr/bin/summon trigger` for the RPM) and assign
**Meta+Space**. Press it, wait for "Listening…", and speak.

Recording ends after 0.8 s of silence or at 6 s, and gives up if nothing is said within 4 s.

## Usage without a microphone

Every command also works from the terminal, which is handy for scripting and debugging:

```sh
summon open firefox
summon focus firefox
summon maximize firefox          # also: minimize, fullscreen, restore
summon move firefox --to left    # left, right, or a desktop number
summon close firefox
summon say "close spotify and switch to kate"   # parse text as if it were spoken
summon list                      # show the indexed apps

summon listen                    # record one command and run it
summon listen --dry-run          # only print what was heard
summon transcribe recording.wav
summon eval models/samples       # score labelled recordings without acting
```

Exit codes: `0` ok, `1` failed, `3` no match, `4` unclear, `5` no command heard, `6` daemon lost its socket.

## Configuration

`~/.config/summon/config.toml`:

```toml
# Optional: use another whisper model (must come before [aliases])
model = "/path/to/ggml-small.en.bin"

# Say "browser" and get Firefox. Values are desktop ids.
[aliases]
browser = "org.mozilla.firefox"
```

Apps and aliases are re-read on every trigger. After changing `model` or reinstalling, run
`systemctl --user restart summon`. Daemon logs are in `journalctl --user -u summon`.

## Safety rules

- Fully offline: nothing leaves the machine.
- Closing is graceful first (KWin close, as if you clicked X). SIGTERM is only a fallback, and
  never SIGKILL. If KWin was reached but did not reply, nothing is killed, so a "save changes?"
  prompt is never discarded.
- Ambiguous or low-confidence matches never act silently.
- Only ids from summon's own `.desktop` index are passed to `kstart`, always with a timeout.

## Development

```sh
cargo build
cargo run -- <args>
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt
```

Before sending a change, run everything:

```sh
cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test
```

KWin/D-Bus, audio and process spawning all sit behind traits, so the core logic is unit-tested with
fakes. To measure speech accuracy with your own voice, see [docs/setup.md](docs/setup.md#measuring-accuracy).

Releases are built by GitHub Actions: pushing a `v*` tag builds the RPM ([ADR 0019](docs/decisions/0019-release-packaging.md)).

## Documentation

- [docs/setup.md](docs/setup.md): build dependencies, speech model, daemon, accuracy testing
- [docs/architecture.md](docs/architecture.md): components and data flow
- [docs/conventions.md](docs/conventions.md): code style, errors, testing
- [docs/roadmap.md](docs/roadmap.md): what is built and what is planned
- [docs/decisions/](docs/decisions/): architecture decision records

## License

[MIT](LICENSE)
