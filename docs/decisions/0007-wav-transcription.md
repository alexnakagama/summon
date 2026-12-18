# ADR 0007: Transcribing WAV files

Status: Accepted
Date: 2026-12-18

## Context
`summon transcribe <file.wav>` proves speech-to-text (ADR 0001) before the mic, VAD and daemon exist.

## Decisions
- `Transcriber` takes 16 kHz mono `f32` samples, not a path, so mic capture can reuse it.
- WAV input is 16 kHz only, with no resampling. 16-bit integer or 32-bit float; channels are averaged.
- Model path: `--model`, then `model` in config.toml, then
  `$XDG_DATA_HOME/summon/ggml-base.en.bin` (default `~/.local/share`). summon never downloads it.
- Audio shorter than 1.1 s is padded with silence, because whisper.cpp rejects input under 1 s.
- Non-speech tags (`[BLANK_AUDIO]`, `(music)`) are removed, so anything bracketed is dropped. If
  nothing is left, no command was heard (exit code 5).
- The transcript goes to stdout, then runs like `summon say`. `--dry-run` stops after printing it.

## Accuracy: not measured with a real voice
No microphone was available. The only check used `espeak-ng` synthetic speech with `base.en`:
"open firefox" gave `Open Firefox.` and "close firefox" gave `Close firefox`. That shows the pipeline
works, not how well it hears a person, so **`base.en` is a provisional choice**.

To measure it, record about 8 commands over real apps (open and close, multi-word and odd names):

```sh
mkdir -p models/samples
arecord -f S16_LE -r 16000 -c 1 -d 3 models/samples/<name>.wav
cargo run -- transcribe --dry-run models/samples/<name>.wav
```

Record hits and misses here, and try `small.en` if `base.en` misses too often.
