#!/bin/zsh
# §30 model eval: run every fixture through the REAL pipeline (cadence-headless, verbatim
# mode so cleanup doesn't rewrite the hypothesis) for each candidate model; score WER +
# ASR latency; write qa/wer-results.json and print a ranking table.
#
# Usage: qa/wer-harness.sh [model.bin ...]   (default: every ggml-*.bin in models/artifacts)
set -euo pipefail
cd "$(dirname "$0")/.."

# Corpus + output are overridable so a second language can be scored without disturbing the
# English baseline: WER_MANIFEST=qa/fixtures/wer-es/manifest.tsv WER_OUT=qa/wer-results-es.json
MANIFEST="${WER_MANIFEST:-qa/fixtures/wer/manifest.tsv}"
[[ -s "$MANIFEST" ]] || {
    echo "no manifest at $MANIFEST — run qa/wer-fixtures.sh (or wer-fixtures-es.sh) first" >&2
    exit 1
}
# The manifest is in git but the clips are not. On a fresh clone every clip failed to open, and
# the empty total printed as "WER 0.000%" over the saved results (27 Dec 2026).
while IFS=$'\t' read -r wav _; do
    [[ -f "${MANIFEST:h}/$wav" ]] || {
        echo "no clip at ${MANIFEST:h}/$wav — run qa/wer-fixtures.sh (or wer-fixtures-es.sh) first" >&2
        exit 1
    }
done < "$MANIFEST"

source ~/.cargo/env
export CMAKE="${CMAKE:-$PWD/tools/cmake-local/cmake-3.31.7-macos-universal/CMake.app/Contents/bin/cmake}"

BIN=target/release/cadence-headless
[[ -n "${WER_NO_BUILD:-}" ]] || cargo build --release -p cadence-headless --features whisper 2>/dev/null | true
[[ -x "$BIN" ]] || { echo "build failed: $BIN missing" >&2; exit 1; }

MODELS=("$@")
if (( ${#MODELS[@]} == 0 )); then
    MODELS=(models/artifacts/ggml-*.bin)
fi

OUT="${WER_OUT:-qa/wer-results.json}"
python3 - "$BIN" "$MANIFEST" "$OUT" "${MODELS[@]}" <<'EOF'
import json, os, subprocess, sys, time
sys.path.insert(0, "qa")
from wer import normalize, wer

bin_, manifest, out_path, *models = sys.argv[1:]
# WAVs live beside their manifest, so a second corpus needs no further wiring.
wav_dir = os.path.dirname(manifest)
fixtures = []
for line in open(manifest):
    wav, ref = line.rstrip("\n").split("\t")
    fixtures.append((wav, ref))

results, broken = {}, []
for model in models:
    rows, total_err, total_ref, asr_ms = [], 0, 0, []
    for wav, ref in fixtures:
        p = subprocess.run(
            [bin_, "--wav", os.path.join(wav_dir, wav), "--verbatim", "--model", model],
            capture_output=True, text=True, timeout=180)
        try:
            rep = json.loads(p.stdout)
        except ValueError:
            rep = {}
        # Hearing no words is a result, and scores as every word missed. Anything else that
        # exits non-zero never ran properly.
        if p.returncode != 0 and not rep.get("no_speech"):
            rows.append({"wav": wav, "error": p.stderr.strip()[-200:] or "speech recognition failed"})
            continue
        hyp = rep.get("refined_transcript") or ""
        m = wer(normalize(ref), normalize(hyp))
        m.update(wav=wav, hyp=hyp, asr_ms=rep["timings_ms"]["asr"])
        rows.append(m)
        total_err += m["errors"]; total_ref += m["ref_words"]
        asr_ms.append(rep["timings_ms"]["asr"])
    failed = [r for r in rows if "error" in r]
    if failed or not total_ref:
        # A clip that never ran is not a clip with no mistakes. Other models still get scored.
        first = f"{failed[0]['wav']}: {failed[0]['error']}" if failed else "the manifest has no words"
        broken.append(f"{model}: not scored, {len(failed)} of {len(rows)} clips failed. First: {first}")
        continue
    agg = {
        "wer": total_err / max(total_ref, 1),
        "errors": total_err, "ref_words": total_ref,
        "asr_ms_mean": sum(asr_ms) / max(len(asr_ms), 1),
        "asr_ms_max": max(asr_ms) if asr_ms else None,
        "fixtures": rows,
    }
    results[model] = agg
    print(f"{model}: WER {agg['wer']:.3%} ({total_err}/{total_ref}) "
          f"asr {agg['asr_ms_mean']:.0f} ms mean / {agg['asr_ms_max']} ms max")

if results:
    json.dump({"generated": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
               "results": results}, open(out_path, "w"), indent=1)
    print(f"wrote {out_path}")
if broken:
    sys.exit("\n".join(broken))
EOF
