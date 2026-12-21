# Benchmarks

Every number Cadence quotes comes from a run anyone can repeat. The raw results, down to each
clip's transcript, word errors and decode time, are committed next to this page.

## How to read these numbers
- **WER** (word error rate) = substituted + deleted + inserted words ÷ words in the reference.
  Lower is better.
- **The clips are synthesized with macOS `say`**, not recorded from people. That makes them
  reliable for comparing two builds on the same machine, and optimistic as absolute accuracy.
  Real human-speech fixtures are wanted: [#123](https://github.com/danielcuesta007/cadence/issues/123).
- **Decode time** is the speech-recognition step only, in verbatim mode, on the machine named below.

## 2026-12-03: Can the model be smaller without losing words?

**Question.** The speech model is about 98% of Cadence's download (433 MB DMG, 475 MB installed).
Feedback from a first-time user: on-device is great, but that much storage is "not user friendly".
whisper.cpp publishes the same model stored at fewer bits. What does each one cost in accuracy?

**Setup.** One `cadence-headless` binary for all runs, the same 15 English and 15 Spanish
clips (`qa/fixtures/wer/`, `qa/fixtures/wer-es/`), language detection as shipped. Apple M4, 16 GB,
macOS 27.2.1, Rust 1.100.1. Models from `huggingface.co/ggerganov/whisper.cpp`, SHA-256 pinned in
`models/fetch-models.sh`.

| Model | Size | English WER | Spanish WER | Mean decode (EN) |
|---|---|---|---|---|
| `ggml-small.bin` (full precision, shipped through 0.1.8) | 465 MB | 1.778% (4 / 225 words) | 21.50% (46 / 214) | 1265 ms |
| **`ggml-small-q8_0.bin` (8-bit, bundled from the next release)** | **252 MB** | **1.778% (4 / 225)** | **21.03% (45 / 214)** | **1238 ms** |
| `ggml-small-q5_1.bin` (5-bit) | 181 MB | 2.222% (5 / 225) | 17.76% (38 / 214) | 1253 ms |

**Spanish figures withdrawn, 21 December 2026.** Six of the 15 Spanish clips named voices that were not
installed, so macOS read them with an English voice. The Spanish error rates here need a rerun on
fixed clips (`qa/wer-fixtures-es.sh` now stops if a voice is missing). English figures are unaffected.

**What it shows**
- The 8-bit model makes **the same English mistakes, in the same clips** (d01 ×2, m01, k03),
  as the full model, at 46% of the size. In Spanish it is one word better, which is within noise.
- The 5-bit model adds one English error (d01) and makes fewer Spanish errors (mostly e08, e10).
  On 225 and 214 words that is within noise either way, so it waits for human-speech fixtures.
- Speed is unchanged.

**Decision.** Bundle the 8-bit model ([#130](https://github.com/danielcuesta007/cadence/pull/130),
[DECISIONS #27](https://github.com/danielcuesta007/cadence/blob/dev/docs/DECISIONS.md)).

**Raw data:** [`qa/benchmarks/2026-12-03-model-size/`](../qa/benchmarks/2026-12-03-model-size/)
(`wer-en.json`, `wer-es.json`).

**Reproduce**
```sh
models/fetch-models.sh                    # full + 8-bit models, SHA-256 verified
# 5-bit model (not bundled, so not in the fetch script); check its SHA-256 yourself:
curl -fL -o models/artifacts/ggml-small-q5_1.bin \
  https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-small-q5_1.bin
shasum -a 256 models/artifacts/ggml-small-q5_1.bin
# expect ae85e4a935d7a567bd102fe55afc16bb595bdb618e11b2fc7591bc08120411bb
qa/wer-fixtures.sh && qa/wer-fixtures-es.sh
qa/wer-harness.sh models/artifacts/ggml-small.bin models/artifacts/ggml-small-q8_0.bin models/artifacts/ggml-small-q5_1.bin
WER_MANIFEST=qa/fixtures/wer-es/manifest.tsv WER_OUT=qa/wer-results-es.json \
  qa/wer-harness.sh models/artifacts/ggml-small.bin models/artifacts/ggml-small-q8_0.bin models/artifacts/ggml-small-q5_1.bin
```
On macOS 27 with current Xcode, see [#129](https://github.com/danielcuesta007/cadence/issues/129)
for the build toolchain workaround.

## Earlier results
Model selection (July 2026), language-detection cost and the latency budget are recorded in
the README (*Known trade-offs*), `docs/DECISIONS.md` and `qa/wer-results*.json`.
