# Setup

## Build dependencies
whisper.cpp is compiled from source, and microphone capture needs the ALSA headers:

```sh
sudo dnf install cmake clang-devel gcc-c++ alsa-lib-devel
```

## Speech model
`summon transcribe` and `summon listen` need a whisper.cpp model, downloaded once. summon never downloads it.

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

## Daemon and shortcut
`summon daemon` keeps the model loaded, and `summon trigger` makes it record one command. Run the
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

## Model test
```sh
SUMMON_TEST_MODEL=~/.local/share/summon/ggml-base.en.bin cargo test stt:: -- --ignored
```
