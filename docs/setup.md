# Setup

## Build dependencies
whisper.cpp is compiled from source, and microphone capture needs the ALSA headers:

```sh
sudo dnf install cmake clang-devel gcc-c++ alsa-lib-devel
```

## Speech model
`summon transcribe`, `listen` and `eval` need a whisper.cpp model, downloaded once. summon never downloads it.

```sh
mkdir -p ~/.local/share/summon
curl -fL -o ~/.local/share/summon/ggml-base.en.bin \
  https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-base.en.bin
```

To use another model, pass `--model <path>` or set `model = "/path/to/model.bin"` in
`~/.config/summon/config.toml`, above any `[aliases]` table.

## Listening
```sh
summon listen                      # record one command and run it
summon listen --dry-run            # only print what was heard
summon listen --save /tmp/a.wav    # also keep the recording
```

It records from the default microphone (on Fedora, ALSA goes through PipeWire), so check that
`wpctl status` lists one under Sources. Wait for "Listening…", then speak. Recording stops after
0.8 s of silence or at 6 s, and gives up if nothing is said within 4 s (exit code 5).

"close this", "minimize this", "maximize this", "full screen this" and "restore this" act on the window
that had focus when recording started. With `summon say` from a terminal, that is the terminal.

"move", "put", "send" or "snap" place a window: "move this to the left", "put firefox on the right",
"move firefox to desktop two". Typed: `summon move firefox --to left` (or `right`, or a desktop number).

## Install from a release
Download the RPM from the GitHub Releases page (Fedora, x86_64), then:

```sh
sha256sum -c SHA256SUMS
sudo dnf install ./summon-*.x86_64.rpm
systemctl --user enable --now summon
```

Get the speech model as above, and bind `/usr/bin/summon trigger` as below.

## Daemon and shortcut
`summon daemon` keeps the model loaded, and `summon trigger` makes it record one command; press it again to stop recording and run it at once. Run the
daemon as a systemd user service. From the repository:

```sh
cargo install --path .
# install -m 644 also clears an executable bit, which systemd warns about
install -D -m 644 packaging/summon.service ~/.config/systemd/user/summon.service
systemctl --user daemon-reload
systemctl --user enable --now summon
```

Then bind a key: System Settings → Keyboard → Shortcuts → Add New → Command, enter
`~/.cargo/bin/summon trigger` and assign Meta+Space.

The daemon's output is in `journalctl --user -u summon`. Apps and aliases are re-read on every
trigger, but restart it after changing `model` or reinstalling:

```sh
systemctl --user restart summon
```

## Measuring accuracy
`summon eval` scores labelled recordings without opening, closing, focusing, arranging or moving anything (ADR 0012). Record your
own commands into `models/samples/` (gitignored):

```sh
mkdir -p models/samples
cargo run -- listen --dry-run --save models/samples/open-firefox.wav
# silence or background noise, for "nothing should happen"
arecord -f S16_LE -r 16000 -c 1 -d 3 models/samples/silence.wav
```

Label each file in `models/samples/expected.toml`. Every command must name one installed app or say
"this", and an empty string means nothing should happen. A label may chain commands (ADR 0017):

```toml
"open-firefox.wav" = "open firefox"
"switch-firefox.wav" = "switch to firefox"
"close-this.wav" = "close this"
"open-and-move.wav" = "open firefox and move it to the left"
"silence.wav" = ""
```

Download `small.en` the same way as `base.en`, then run both on the same files:

```sh
cargo run --release -- eval models/samples --model ~/.local/share/summon/ggml-base.en.bin
cargo run --release -- eval models/samples --model ~/.local/share/summon/ggml-small.en.bin
```

Add `--no-prompt` to leave out the app-name prompt. Each line shows the verdict (`ok`, `WRONG`, `asks`
or `missed`), the time, the file and what was heard, followed by a summary. The exit code is 0 only if
every file is `ok`.

## Model test
```sh
SUMMON_TEST_MODEL=~/.local/share/summon/ggml-base.en.bin cargo test stt:: -- --ignored
```
