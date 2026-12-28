<p align="center">
  <img src="assets/banner.png" alt="Cadence: keep your cadence. Private, on-device voice dictation for Mac" width="100%">
</p>

# Cadence

<p align="center">
  <a href="https://cadence-dictation.pages.dev">Website</a> | <a href="#install">Install</a> | <a href="https://github.com/danielcuesta007/cadence/discussions">Discussions</a> | <a href="https://github.com/danielcuesta007/cadence/releases/latest">Latest release</a>
</p>
<p align="center">
  <a href="https://cadence-dictation.pages.dev"><img src="https://img.shields.io/badge/Website-cadence--dictation.pages.dev-2443C4?style=for-the-badge" alt="Website"></a>
  <a href="https://github.com/danielcuesta007/cadence/actions/workflows/tests.yml"><img src="https://img.shields.io/github/actions/workflow/status/danielcuesta007/cadence/tests.yml?branch=dev&style=for-the-badge&label=tests" alt="Tests"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-F2A2BF?style=for-the-badge" alt="License: MIT"></a>
  <a href="https://github.com/danielcuesta007/cadence/releases/latest"><img src="https://img.shields.io/github/v/release/danielcuesta007/cadence?style=for-the-badge&color=2443C4" alt="Release"></a>
  <img src="https://img.shields.io/badge/macOS-Apple%20Silicon-14204f?style=for-the-badge&logo=apple&logoColor=white" alt="macOS on Apple Silicon">
  <a href="https://danielcuesta007.com"><img src="https://img.shields.io/badge/Built%20by-DC%20Labs-2443C4?style=for-the-badge" alt="Built by DC Labs"></a>
</p>

**Keep your cadence.** Your words. Your rhythm.

Private, on-device voice dictation for macOS. Hold Right-Option, speak, release: the text
lands in whatever field has focus. Transcription runs entirely on-device (Whisper via Metal);
nothing leaves the machine, and the app contains no networking code. Speak English or Spanish.
Hold Left-Option instead and it translates: say it in one, get it in the other.

<table>
<tr><td><b>Dictate into any app</b></td><td>Direct Accessibility insertion where the field allows it, clipboard paste with restore where it doesn't, and a verified readback either way, so it never claims success for text that didn't land.</td></tr>
<tr><td><b>Nothing leaves your Mac</b></td><td>Whisper runs on-device through Metal. No account, no subscription, no networking code in the app.</td></tr>
<tr><td><b>Two languages, two keys</b></td><td>Right-Option types what you say, in English or Spanish. Left-Option translates it into the other one, on your Mac (macOS 26 or later).</td></tr>
<tr><td><b>Fast, then right</b></td><td>A quick partial appears while you speak; a refined pass produces the text that gets inserted.</td></tr>
<tr><td><b>Cleanup you can predict</b></td><td>Fillers and stutters go; "no no" and "had had" stay. Say "scratch that" to drop the last clause. A personal dictionary keeps your proper nouns right.</td></tr>
<tr><td><b>Encrypted history and a dashboard</b></td><td>Transcripts in SQLCipher with a retention window you choose; time saved, words, pace and streak on a local dashboard.</td></tr>
</table>

<p align="center">
  <img src="assets/demo.svg" alt="Hold Right-Option, speak, release: Cadence types the words into the focused field" width="820">
</p>

**Free and open source (MIT).** Install on an Apple Silicon Mac by pasting this into Terminal
([details and Homebrew](#install)):

```sh
curl -fsSL https://cadence-dictation.pages.dev/install.sh | sh
```

## Get started with Claude Code

Want to build it yourself or hack on it? Open Claude Code (or Codex, or Hermes) in an empty
folder and paste:

```
Clone https://github.com/danielcuesta007/cadence.git into this folder. Read README.md
and CONTRIBUTING.md, then follow "Requirements (to build it yourself)", "Getting a model"
and "Building" to build Cadence locally on my Apple Silicon Mac. Run the tests in the
"Tests" section and tell me what passed before changing anything.
```

## Community

Questions and ideas go in [Discussions](https://github.com/danielcuesta007/cadence/discussions);
bugs go in [Issues](https://github.com/danielcuesta007/cadence/issues). Code
contributions are welcome: before your first pull request merges, sign the short
[contributor agreement](CLA.md) with one comment on the PR. Issues, ideas and testing on your
Mac help just as much. Please read the [code of conduct](CODE_OF_CONDUCT.md) and [CONTRIBUTING](CONTRIBUTING.md);
security reports go privately through the Security tab ([SECURITY.md](SECURITY.md)).

**Status:** Phase 1, in daily use on Apple Silicon. `platform-windows/` and `cloud/` are
reserved by the blueprint and currently empty.

**Single source of truth:** [`docs/CADENCE_BLUEPRINT.md`](docs/CADENCE_BLUEPRINT.md) (PRD + TDD +
UX spec + roadmap). Progress: [`docs/STATUS.md`](docs/STATUS.md) · Decisions:
[`docs/DECISIONS.md`](docs/DECISIONS.md) · ADRs: [`docs/adr/`](docs/adr/)

## Dictation controls and recovery

Hold either Option key to dictate as before. For long dictation, go **hands-free**: tap
the same Option key twice, or tap it once and then press and hold. Either way the pill says
**hands-free** and you can let go. Tap that key once to finish and insert (finishing never
presses Return). Or just keep holding: after 10 seconds the pill says **long dictation on**,
you can let go and keep talking, and one tap finishes.

It's forgiving on purpose. The first tap just needs to be short (under about half a
second), and the second press can come up to 0.7 s later: your macOS double-click speed
(System Settings › Accessibility › Pointer Control) plus 0.2 s, between 0.6 and 1 s.
After the first tap the pill says **tap again for hands-free**, so you can see it
registered. Right-Option and Left-Option keep their own language assignments. Escape
cancels. A single short tap finishes when that pause runs out; releasing a normal hold
(under 10 seconds) finishes immediately. Option shortcuts still work.
Recordings automatically finish at 29 minutes so the audio buffer cannot silently discard
the beginning. Streaming previews copy only the recent eight seconds of audio.

Open the Cadence menu → **Dictation Settings**. Read-only **Input** and **Voice filtering**
labels report the actual capture device and processing state (including any fallback).
The Mac microphone is preferred by default; earbud playback does not mean the earbud
microphone is recording. Voice Isolation stays experimental and opt-in.

Settings:

- **Keep Latest Dictation on Clipboard** (on by default): the completed text is ready for
  Command-V even when insertion reports success, so you can recover a missed target.
  Turn it off to preserve your previous clipboard after successful insertion. Failed
  insertion still copies the text for recovery. A newer clipboard write during the paste
  transaction is preserved.
- **Hands-Free: Double-Tap or Hold 10 s** (on by default): turn off for hold-only controls (no double-tap, and a hold of any length finishes on release).
- **Noisy Room Mode** (off by default): a more careful decode for rooms with other people talking. In testing it made about a fifth fewer mistakes with chatter as loud as you, but results take roughly 70% longer. **Triple-tap** either dictation key to turn it on or off: the pill flashes "noisy room on" or "off", and shows a pink "noisy room" tag while you dictate with it on. Triple-tap needs Hands-Free on.
- **Experimental Features → Live Insertion (Supported Fields)** (off by default): provisional
  words appear in readable, editable Accessibility fields while you speak; the final
  transcript replaces the preview once. This does not send/submit a form or press Return.
  Unsupported fields use the usual insert-on-finish flow. If focus, caret or field contents
  change, Cadence stops updating that preview and puts the final text on the clipboard.
  Your edits are preserved; remove any remaining provisional text before pasting the final.
  Escape removes a preview only while it is still safe to do so. Sliding-window previews
  reconcile overlapping words; ambiguous revisions wait for the authoritative final text.

The pill distinguishes **Preview**, **Live preview · provisional**, **Inserted**,
**Sent · not confirmed**, and **Not inserted · ⌘V to paste**. The microphone waveform alone
indicates sound capture, not successful insertion. Settings persist in the existing encrypted
store; if that store is unavailable, changes last for the current app session.

## What it does

- **Push-to-talk dictation** into any app — direct Accessibility insertion where the target
  allows it, clipboard paste with restore where it doesn't, and a verified readback either way
  so it never claims success for text that did not land.
- **Two-pass ASR** — a fast partial appears in the overlay while you speak; a refined pass
  produces the text that gets inserted.
- **Bilingual on two keys** — Right-Option hears English or Spanish and types what you said.
  Left-Option translates: speak Spanish and English lands at the cursor, or the reverse. Either
  key can be pinned to one language in the menu, which is a little faster, and the second key can
  be unbound entirely.
- **Translation stays on your Mac** — it uses Apple's on-device translation (macOS 26 or later;
  before that, Left-Option dictates in Spanish). macOS needs English and Spanish downloaded
  once: System Settings, General, Language & Region, Translation Languages. If a translation
  fails, your own words are typed instead. Read a translation before you send it.
- **Cleanup you can predict** — fillers ("um", and "you know" / "I mean" when set off by
  commas) and stutters ("the the") are removed; "no no" and "had had" are not. Say "scratch
  that" or "delete that" as its own phrase to drop the clause before it. Every removal is
  logged by count only, and the raw transcript stays in history.
- **Personal dictionary** for proper nouns, applied to the refined pass as a Whisper prompt.
- **Encrypted history** in SQLCipher, with an optional retained-audio mode (off by default) and
  a retention window you choose.
- **Dashboard** — time saved, words dictated, speaking pace, streak, per-day activity, and
  where you dictate, plus a searchable transcript history with copy, re-insert, and delete.
- **Light and dark** — follows macOS by default; pin Light or Dark from the menu (Appearance)
  or the switch in the dashboard header. The choice is kept in the encrypted settings.
- **Undo** the last insertion with Control-Option-Command-Z. Holding a modifier chord never
  starts a dictation, so the undo shortcut cannot trip the push-to-talk keys.
- **Verbatim mode** (menu, or Control-Option-Command-V anywhere) inserts exactly what was
  heard, with no cleanup — for paths, flags, commands and code. It stays on until you turn it
  off, and the setting is kept in the encrypted store.

## Install

The easiest way: open **Terminal** (⌘ Space, type Terminal, Return), paste this, press Return:

```sh
curl -fsSL https://cadence-dictation.pages.dev/install.sh | sh
```

It downloads the release, checks its SHA-256, puts Cadence in Applications (or
`~/Applications` if you aren't an admin) and opens it. No password and no security
warning: Terminal downloads aren't flagged the way browser downloads (or AirDrop, Mail and
Messages) are, and the script checks the file itself.
Run the same line again to update. [Read the script](site/install.sh) first; it's short.

Homebrew works too, also without admin rights or a warning (it installs into
`~/Applications`, checks the sha256, then clears the download flag on Cadence alone):

```sh
brew tap danielcuesta007/cadence https://github.com/danielcuesta007/cadence
brew install --cask --appdir=~/Applications cadence
```

Already installed with the one-line command? Keep updating with that same command
rather than mixing in Homebrew, so you never end up with two copies.

Or download `Cadence.dmg` from [the latest release](https://github.com/danielcuesta007/cadence/releases/latest)
or https://cadence-dictation.pages.dev. Cadence isn't notarized by Apple (that costs $99 a
year, and Cadence is free), so an app from the .dmg needs **System Settings › Privacy &
Security › Open Anyway** the first time (on macOS 14, Control-click the app › Open also
works; if neither appears, `xattr -dr com.apple.quarantine /Applications/Cadence.app`, or
`~/Applications/Cadence.app` if that's where you put it).
The one-line install and Homebrew skip that step.
Releases:
`qa/package-app.sh && qa/make-dmg.sh <version>` (it refuses a wrong model, missing licenses
or a broken signature, and fills in the checksum for the cask and site).

## Requirements (to build it yourself)

No Homebrew or admin rights needed. Everything below is user-local.

| Requirement | Notes |
| --- | --- |
| Apple Silicon Mac | Whisper runs on Metal; Intel is untested |
| Rust (1.97+, edition 2021) | `rustup` installs user-local; the build sources `~/.cargo/env` |
| Swift toolchain (6.2+) | Command Line Tools are enough: `xcode-select --install`. No Xcode, no XCTest |
| CMake (3.31+) | Needed to build vendored whisper.cpp. Not in this repo — see below |
| `curl`, `shasum`, `python3` | Preinstalled on macOS; `python3` is only used by the WER harness |

**CMake** is the one dependency a fresh clone does not get for free: `tools/cmake-local/` is
gitignored. Either point the build at any CMake you already have —

```sh
export CMAKE=$(command -v cmake)
```

— or download the official macOS universal build and unpack it to
`tools/cmake-local/cmake-<version>-macos-universal/`, which is the path `qa/build-shell.sh`
defaults to.

## Getting a model

Model weights are gitignored and fetched on demand, with SHA-256 pins verified after download:

```sh
models/fetch-models.sh          # ~700 MB total across tiers
```

The app bundles `ggml-small-q8_0.bin`: the multilingual small model stored at 8 bits, 252 MB instead of 465 MB, with the same measured accuracy (see DECISIONS #27). `ggml-base.en.bin` is kept as the golden
rollback and as the baseline the accuracy harness compares against.

## Building

```sh
qa/build-shell.sh               # Rust core (staticlib, whisper + Metal), then the Swift shell
qa/setup-signing.sh             # once: creates a stable self-signed identity in its own keychain
qa/package-app.sh --install     # builds Cadence.app and installs to ~/Applications
```

Signing matters more than it looks: macOS ties Accessibility and Microphone grants to the code
signature, so an ad-hoc signature makes every rebuild silently lose its Accessibility permission
(the toggle keeps showing as ON). `setup-signing.sh` produces a stable identity so grants survive
rebuilds.

On first launch, grant **Microphone** and **Accessibility** (and **Input Monitoring** if
prompted). The app is an agent — it has no Dock window; its home is the menu-bar mic icon.
Clicking the Dock tile or reopening the app opens the dashboard.

## Where your data lives

| Path | Contents |
| --- | --- |
| `~/.cadence/store.db` | Encrypted history (SQLCipher), plus optional retained audio |
| `~/.cadence/logs/cadence.log` | Diagnostics, trimmed at 2 MB |
| login keychain, `dev.cadence.app/store-key` | The 32-byte database key, non-syncing |
| `~/.cadence/store.key` | A second copy of that key (0600), so a replaced keychain can't lock you out |
| `~/.cadence/store.locked-*.db` | A store no key could open, kept (never deleted) in case its key turns up |
| `~/.cadence/recovered.json` | Per-day counts rebuilt from the log by `tools/recover_from_log.py` |

The key exists in two places because macOS can replace the login keychain (it did on
11 Oct 2026, and a keychain-only key took months of history with it). Losing *both* copies
still makes the history unreadable, so back up `~/.cadence` (Time Machine does).
Disk-level protection is FileVault's job.

## Tests

`qa/build-shell.sh` finds the CMake in `tools/cmake-local/` by itself, but plain `cargo` does not.
If you downloaded CMake there, run this from the repo folder first, or the `whisper` tests stop
with "is `cmake` not installed?":

```sh
export CMAKE="$PWD/tools/cmake-local/cmake-3.31.7-macos-universal/CMake.app/Contents/bin/cmake"
```

The website tests also need [Node.js](https://nodejs.org) (its tests use no packages), and
`qa/spine-selftest.sh` needs Accessibility allowed for your terminal. It types into TextEdit and
replaces what is on your clipboard.

```sh
qa/wer-fixtures.sh                                 # once: makes the speech clips (not in git)
cargo test --workspace                             # core: orchestrator, cleanup, store, models, ffi
cargo test -p cadence-asr --features whisper       # ASR settings and text handling, whisper compiled in
cargo test -p cadence-ffi --features whisper       # a real model hearing a real clip
platform-macos/.build/release/insertctl selftest   # insertion + readback logic
platform-macos/.build/release/cadence selftest-widget    # desktop stats, stale data and settings
platform-macos/.build/release/cadence selftest-stats     # dashboard metric maths
platform-macos/.build/release/cadence selftest-store     # store key: keep, rescue, or reset
python3 -m unittest discover -s tools -p 'test_*.py'      # log recovery (tools/recover_from_log.py)
platform-macos/.build/release/cadence selftest-hotkeys   # PTT, double/triple-tap gestures, pill tags, app chords
platform-macos/.build/release/cadence selftest-delivery  # safe live previews, recovery, UTF-16 ranges
platform-macos/.build/release/cadence selftest-lifecycle # startup, heartbeat, shutdown evidence
platform-macos/.build/release/cadence selftest-appearance [--out dir]  # light/dark renders
platform-macos/.build/release/cadence selftest-history   # isolated save failures, recovery, legacy preservation, quit
platform-macos/.build/release/cadence selftest-capture   # mic route log, built-in pin policy
platform-macos/.build/release/cadence selftest-status    # menu-bar tooltip/icon only rewritten on change
qa/wer-harness.sh                                  # word error rate + ASR latency together
qa/noise-bench.sh <model.bin> [label]              # same, under synthetic babble/music at 10/5/0 dB
qa/spine-selftest.sh                               # end-to-end WAV to inserted text
(cd site && npm run build && npm test)             # website: links, CSP, honesty, checksums
python3 -B -m unittest qa.test_make_dmg qa.test_noise qa.test_wer_harness  # disk image, noise mixing, scoring guards
```

Is Start at Login really registered? Ask the installed bundle, not the menu checkmark
(`sfltool dumpbtm` needs an admin password): `~/Applications/Cadence.app/Contents/MacOS/Cadence login-item`.

### If encrypted history cannot be saved

From 0.1.8, failed history saves stay in memory; Cadence never falls back to a new
plaintext history file. A warning and **Recover Unsaved Dictations…** menu item let
you copy the words or retry encrypted saving. Normal quit asks before discarding
unsaved history. A crash, forced quit or shutdown loses memory-only recovery;
audio is not retained for recovery. Dictation into the target app still works.

Versions through 0.1.7 could create plaintext `~/.cadence/history.jsonl`; imported
copies may remain as `history.jsonl.imported*`. Updates preserve those files.
Review them yourself before deciding whether to remove them. The local
owner-readable `store.key` is a recovery copy of the database key; protect the
whole disk with FileVault. SQLCipher is not protection from an attacker who can
read both the database and its key.

### When dictation stops working

Run `~/Applications/Cadence.app/Contents/MacOS/Cadence doctor` (use `/Applications` if
installed there). It prints a read-only JSON report with running processes, recorded engine
and hotkey readiness, microphone/Accessibility status, Start at Login, bundled-model
availability, and suggested recovery steps. Exit 0 means the checks passed; exit 1 means
something needs attention. Permission checks describe the diagnostic executable, so run
the installed bundle rather than a bare development binary. No permission prompts appear.

If the app is stopped, `open ~/Applications/Cadence.app` starts it again. Start at Login
launches it when you log in; it does not restart it after every quit or termination.

The menu's **Open Diagnostic Logs…** opens `~/.cadence/logs`. `lifecycle.json` keeps the
current and previous session: startup time, PID, version, a heartbeat every 60 seconds,
readiness, and a shutdown reason when available. Launch and exit events also go into
`cadence.log`, with queued logs flushed at shutdown. Normal menu quits, application quits,
system shutdown requests, and known startup failures are recorded. A missing shutdown
record is reported as unexplained; it cannot distinguish crashes, force quits, SIGKILL,
or power loss. Boot-session changes identify an intervening reboot. Sleep can delay a
heartbeat, so an old heartbeat alone is not evidence of a hang.

Lifecycle records contain no transcripts, audio, or encryption keys. `doctor` reads only
these records and crash-report metadata, and does not read the history store or raw log
contents. Older `cadence.log` entries can contain personal data from earlier versions;
review them locally before sharing. Malformed or newer-format lifecycle records are
preserved and diagnosed; logging failures never prevent dictation.

The Swift layer has no XCTest (Command Line Tools do not ship it), so pure logic is covered by
the `selftest` commands above instead.

## Measured behaviour

Numbers from the harness and from real-use logs, not estimates. See `docs/STATUS.md` for method.

| Metric | Value |
| --- | --- |
| Word error rate (bundled `small.bin`, 15 fixtures) | 1.78% |
| Refined ASR pass | ~500 ms |
| End-to-end, speech end to inserted text | ~600 ms |
| Capture start | 43 ms median, 79 ms p90 |
| Idle memory, after the 5-minute model unload | ~36 MB |

## Known trade-offs

Every accuracy and speed number has its raw data and a way to rerun it in [docs/BENCHMARKS.md](docs/BENCHMARKS.md).


- **Hearing either language costs about 160 ms per dictation** compared with pinning one, because
  Cadence listens for which it is first. Right-Option does this by default, choosing only between
  English and Spanish; pin a language in the menu to get the time back. The Spanish error
  rates published before 21 December 2026 (21.5% automatic, 13.6% pinned) are withdrawn: six of
  the 15 clips had been read by an English voice.
- **Translation adds a moment** after you let go of Left-Option, and Esc cannot cancel once it has
  started. ⌃⌥⌘Z still undoes the result.
- The refined pass at ~500 ms means end-to-end sits above the blueprint's 700 ms target once
  insertion is included. Recorded as a miss rather than quietly restated.
- Accuracy fixtures are synthesized with `say`, not human speech, so absolute WER is optimistic;
  it is reliable for comparing two builds, which is what it is used for.

## Non-negotiable gates

1. Never lose a user's words. 2. Never freeze or corrupt the target app (zero freezes and zero
clipboard corruption is a release blocker). 3. Fully offline baseline. 4. Legible privacy
(per-utterance badge, zero retention by default, no screenshots). 5. Idle under 150 MB RAM,
under 1% CPU, zero network. 6. Flagship onboarding, under 60 seconds to first dictation.

## Repo layout (blueprint §25)

```
core/               shared Rust core (orchestrator, asr, cleanup, store, models, ipc)
platform-macos/     Swift/AppKit shell (capture, hotkeys, overlay, insertion, dashboard)
platform-windows/   reserved — empty
cloud/              reserved — empty
models/             fetch + eval pipelines and pinned hashes
shared-protocol/    API + IPC schema
qa/                 harnesses: insertion matrix, soak, latency, WER
docs/               blueprint, ADRs, status, decisions
tools/              headless CLI and local toolchain helpers
```

## Plans

What is free today, the plan for a paid version, and the checkpoints ahead are public on
the site: [cadence-dictation.pages.dev/promises](https://cadence-dictation.pages.dev/promises)
(source `site/promises.html`, decision in [ADR-0008](docs/adr/0008-open-core-and-paid-convenience.md)).

### Optional desktop widget

In the Cadence menu, turn on **Show Desktop Widget** for the same wide Cadence stats tile: today’s and this week’s words, streak, pace, time saved and all-time words. Click its logo to open Cadence. Drag it to place it; hide it from the menu or its close button. It remembers your choice and position across launches. The tile is included in Cadence and reads only local aggregate stats; no Command Center or extra download is needed. It stays on the desktop while Cadence runs.

## License

MIT — see [LICENSE](LICENSE). Note that the vendored dependencies carry their own terms that
continue to apply to any built artifact: whisper.cpp and ggml (MIT), SQLCipher (BSD-style),
OpenSSL (Apache-2.0). Model weights are downloaded from their publishers under their own terms
and are not redistributed here.

## Built with

Cadence is designed and directed by Daniel J. Cuesta, with AI coding agents doing much of the hands-on work:

- **Claude Code** (Anthropic): most of the code, plus a written "Review by Claude" on most pull requests.
- **Codex** (OpenAI): an independent "Review by Codex" on 20+ pull requests.

---

Built by DC Labs, a Daniel J. Cuesta company.
