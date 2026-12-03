# DECISIONS.md — running log of assumptions & judgment calls

Format: date · decision · why · reversibility. Larger decisions get an ADR in `docs/adr/`.

## 2026-07-14 (Phase 0 kickoff)

1. **Repo lives at `~/cadence`** (separate from `~/cadence-blueprint`); blueprint copied into
   `docs/` per §25. Reversible (move dir).
2. **Rust toolchain installed via rustup** (stable, minimal profile + clippy/rustfmt), user-local.
   Machine had no Rust/Homebrew/CMake. Reversible (`rustup self uninstall`).
3. **Windows spike deferred** — this dev environment is a single macOS machine; no Windows
   hardware/VM available. Phase-0 insertion de-risking proceeds on macOS; the Windows spike is the
   first task once a Windows environment exists. See ADR-0004. Risk: Windows insertion (UIA/TSF)
   is exactly where Wispr's freeze bug lives; do NOT declare the Phase-0 gate fully passed until
   the Windows spike runs.
4. **Phase-0 cleanup engine is deterministic/rule-based** (filler removal, casing, punctuation
   normalization, whitespace) with the §17.2 hallucination guard. The small local LLM is a
   Phase-1 integration; the `CleanupEngine` trait keeps the swap trivial. See ADR-0002.
5. **Local ASR spike = whisper.cpp via `whisper-rs`**, Metal-accelerated, `base.en` as the
   working "golden model candidate" (final golden model chosen per §17.5/§30 eval harness later).
   See ADR-0003.
6. **Orchestrator is a pure event→effects Mealy machine** (no threads, no I/O) interpreted by a
   thin `Pipeline` runner that owns the engine traits. Maximizes headless testability per §16.2,
   §26. See ADR-0001.
7. **CMake installed locally into `tools/cmake-local/`** (not system-wide) solely to build
   whisper.cpp; gitignored. Reversible (delete dir).
8. **Test fixture audio synthesized with macOS `say`** (16 kHz WAV) — deterministic, no
   recording/licensing concerns. Real-voice eval sets come with the §30 eval harness.
9. **IDs**: Phase-0 utterance ids are monotonic strings (`utt-N`) from the orchestrator —
   deterministic for tests, zero deps. The `core/store` layer (Phase 1) will mint UUIDv4 per
   §24 when records are persisted.
10. **whisper-rs pinned to 0.16** (not 0.14): the older crate's whisper.cpp ran the encoder on
    the CPU/BLAS path on this M4 (9.4 s for 3.5 s audio); 0.16's whisper.cpp Metal path does the
    same file in 144–553 ms. Perf measurements below in STATUS.md.
11. **Insertion spike scope**: AX-direct → paste-with-clipboard-restore → notify+copy cascade
    with `AXUIElementSetMessagingTimeout` (250 ms) as the no-freeze mechanism + all AX work off
    the calling thread. Full 20-app matrix run requires the user to grant Accessibility to the
    terminal running `qa/insertion-matrix.sh` — flagged in STATUS.md.

## 2026-07-15 (Phase 1 spine)

12. **FFI = C ABI + JSON-serialized ipc effects; compute interpreted in-core** — see ADR-0005.
    Chosen over swift-bridge (Windows-useless codegen) and sockets (latency/lifecycle cost).
13. **Capture via AVAudioEngine** (CoreAudio-backed) + `AVAudioConverter` → 16 kHz mono i16.
    Direct CoreAudio/AudioUnit is a later optimization if tap latency shows up in §28 numbers;
    the FFI contract (push_audio/capture_stopped) is capture-API-agnostic. Reversible.
14. **Default PTT = hold Right-Option (keycode 61), Esc cancels** (§12.4 suggestion). Esc is
    consumed only while a dictation is active; the CGEvent tap re-enables itself if macOS
    disables it for latency. Rebindable triggers land with F4 settings work.
15. **Selftest insertion guard is non-optional**: `cadence selftest-wav` refuses to insert
    unless the expected app (default TextEdit) is frontmost. Encodes the Phase-0 WhatsApp
    lesson structurally; live `cadence run` has no guard by design (the focused field IS the
    target).
16. **History stand-in**: inserted utterances append to `~/.cadence/history.jsonl` until the
    encrypted SQLite store (§24) lands — keeps the AC-22 "words recoverable" baseline from day
    one of live dictation.
17. **Earcons are system sounds** (Tink/Bottle/Pop/Basso) until designed assets exist (§12.6).
18. **App Nap defense**: the shell holds a `ProcessInfo` activity assertion
    (userInitiated+latencyCritical) during dictation — one unreproduced 30 s Metal decode stall
    in a backgrounded selftest is on the watchlist; this is cheap insurance and correct per §28
    regardless.
19. **Instant pass = whisper.cpp growing-window re-decode** (not a second streaming engine) —
    fast params (greedy/single_segment/no_context) + reused per-utterance state + `audio_ctx=512`
    hit ~40–90 ms/partial on M4/base.en, well under the 0.4 s cadence. Parakeet/ONNX deferred.
    See ADR-0006. Reversible (behind `AsrEngine`; `transcribe_partial` has a default impl).
20. **Instant-pass cadence lives in a shared `PartialScheduler`** (pure struct in
    `core/orchestrator`), consumed by both the headless `Pipeline` and the FFI core loop, so the
    partial timing policy can't drift between interpreters (§16.2). Warmup decode runs on the ASR
    worker at startup; `reset_stream` fires at each utterance boundary. Verified over real whisper
    by an FFI integration test (no mic). See ADR-0006.
21. **Model integrity = pinned SHA-256, not signatures (yet)** — dependency-free streaming
    sha256 in `core/models` (no crypto crate; offline; validated vs FIPS vectors + system
    `shasum` on the real model). `ModelRegistry.resolve_verified` verifies the active model and
    rolls back to the bundled golden on corruption (§17.5/§29), storage-agnostic behind a
    `ModelStore` trait (SQLite §24 plugs in later; JSON manifest for now). FFI gate
    `cadence_model_verify`. Idle model unload (<150 MB) designed but deferred — tension with the
    ~7 s cold load (ADR-0006). See ADR-0007.
22. **Noise: measure first, filter captions, keep decode defaults** (Step 15, 2026-11-02) —
    `qa/noise-bench.sh` mixes babble/music under the §30 fixtures at fixed SNRs. Music barely
    matters (2.2% WER at 0 dB); nearby voices do (17.8%). Whisper's sound captions
    ("[indistinct chatter]") are stripped before anything is typed (`strip_non_speech`, strict:
    real brackets survive). Beam 5 cut babble-0 dB errors ~22% but cost one clean error and ~70%
    ASR time, so greedy stays the default; beam/suppress-nst remain env A/B switches only. Voice
    Isolation stays experimental/off until a consented live A/B proves it (and its teardown).
    The capture log/menu now name the real mic behind aggregates and the pin result.
23. **Noisy Room Mode = opt-in beam 5** (Step 16, 2026-11-02) — the one lever the Step 15
    bench showed helping with nearby voices (babble 0 dB ~-22% errors) ships as a Dictation
    Settings toggle (`noisy_room` feature, default OFF), not a default: it costs ~70% refined
    decode time and one extra error on quiet audio. Refined pass only; the instant pass stays
    greedy. `CADENCE_BEAM` still overrides for A/B. Real-room benefit is unmeasured until
    Daniel uses it in a loud room; don't claim more than the bench shows.

## 2026-11-02 (business model)

24. **Open core plus a paid convenience build** — Daniel chose it over going private or a
    source-available licence. The core stays MIT and public; money comes from a signed,
    notarized, auto-updating build with support, and from extra features in a separate
    private repo that depends on the core (never the reverse). Privacy and offline use are
    never paywalled. Repo stays public through TreeHacks 2027; READINESS gates (name, ND IP,
    LLC, merchant of record) clear before any sale. Already-published versions stay MIT
    regardless. See ADR-0008. Reversible until something is sold.

25. **Extension points: trait + empty registry, not wired yet** (Step 18, 2026-11-02) — new
    std-only crate `core/extensions` with `Extension` (no-op default hooks) and `Registry`
    (empty = the free build). Tests prove a full dictation runs with zero extensions and that
    no workspace crate depends on anything outside the repo. No licence or payment code. See
    ADR-0009 (follows ADR-0008 checkpoint 4).

26. **Fail-private history recovery (Step 19, 5 Nov 2026):** replaces decision 16's
    plaintext fallback from version 0.1.8. Failed encrypted saves remain in RAM
    with visible recovery, explicit copy/retry and a normal-quit discard check.
    Forced quit/crash/shutdown can lose those unsaved records. Legacy plaintext
    files are preserved, not automatically deleted. Audio is not retained for
    memory-only recovery. Existing local key custody is unchanged and disclosed.

## 2026-12-03 (smaller download)

27. **Bundle the 8-bit small model (`ggml-small-q8_0.bin`)** — a friend's feedback: on-device
    is great, but a 433 MB download "would be a lot, not user friendly". The model is ~98% of
    the app. On the §30 harness (same binary, same fixtures) q8_0 matched ggml-small.bin in
    English (1.778% WER, 4/225 words) and Spanish (21.0% vs 21.5%) at the same speed, for 252
    MB instead of 465 MB. q5_1 (181 MB) was within noise (2.222% EN, 17.8% ES) but costs one
    English word on this set, so it waits for human-speech fixtures (#123). Fixtures are
    synthesized with `say`; reliable for comparing builds, not as absolute accuracy.

