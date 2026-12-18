# Setup

## Build dependencies
whisper.cpp is compiled from source:

```sh
sudo dnf install cmake clang-devel gcc-c++
```

## Speech model
`summon transcribe` needs a whisper.cpp model, downloaded once. summon never downloads it.

```sh
mkdir -p ~/.local/share/summon
curl -fL -o ~/.local/share/summon/ggml-base.en.bin \
  https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-base.en.bin
```

To use another model, pass `--model <path>` or set `model = "/path/to/model.bin"` in
`~/.config/summon/config.toml`, above any `[aliases]` table.

## Model test
```sh
SUMMON_TEST_MODEL=~/.local/share/summon/ggml-base.en.bin cargo test stt:: -- --ignored
```
