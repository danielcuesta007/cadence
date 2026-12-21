//! cadence-asr — local ASR runtime bindings (§17.1).
//!
//! Phase 0: [`AsrEngine`] trait + a deterministic mock (for headless orchestrator tests) and a
//! whisper.cpp-backed engine behind the `whisper` feature (ADR-0003). The streaming
//! instant-pass API lands in Phase 1; Phase 0 covers the refined pass (WAV window → text).

use cadence_ipc::Transcript;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum AsrError {
    #[error("no speech detected")]
    Empty,
    #[error("asr engine failed: {0}")]
    Engine(String),
}

pub trait AsrEngine {
    /// Refined (final) pass over a complete utterance window. 16 kHz mono f32 PCM in [-1, 1].
    fn transcribe(&mut self, pcm: &[f32]) -> Result<Transcript, AsrError>;

    /// Instant pass (§12.3 strategy B): a fast, low-latency decode over the audio captured
    /// *so far* — called repeatedly on a growing window while the user is still speaking, to
    /// surface a live partial. Returns a [`Transcript`] whose `instant` carries the partial
    /// text; `refined` mirrors it for callers that ignore the split. Accuracy is traded for
    /// latency, so the refined [`transcribe`](AsrEngine::transcribe) pass is still authoritative.
    ///
    /// Default impl delegates to `transcribe` and relabels the output as instant, so engines
    /// without a dedicated fast path stay correct (just not fast).
    fn transcribe_partial(&mut self, pcm: &[f32]) -> Result<Transcript, AsrError> {
        let t = self.transcribe(pcm)?;
        Ok(Transcript {
            instant: Some(t.refined.clone()),
            refined: t.refined,
            language: t.language,
        })
    }

    /// Drop any per-utterance streaming state carried across [`transcribe_partial`] calls, so
    /// the next utterance's instant pass starts clean. Default no-op for stateless engines.
    fn reset_stream(&mut self) {}

    /// Set the decode language: "auto" (detect per utterance, multilingual models only) or an
    /// ISO code like "en"/"es", or a set like "en+es" (whichever is spoken). Cheap — language is a per-decode parameter, not baked into the
    /// loaded model, so this takes effect on the next `transcribe`. Default no-op for engines
    /// (like the mock) that don't decode. Empty string is ignored by convention.
    fn set_language(&mut self, _lang: &str) {}

    /// Bias decoding toward a set of terms the user cares about (proper nouns, jargon, names)
    /// — whisper's `initial_prompt` mechanism (§ personal dictionary). The prompt is a plain
    /// phrase/list; empty clears it. Takes effect on the next refined `transcribe`. Default
    /// no-op for engines that don't decode.
    fn set_prompt(&mut self, _prompt: &str) {}

    /// Noisy-room mode (Step 16): beam search on the refined pass, which measured ~22 % fewer
    /// errors with background voices at speaker level but ~70 % more decode time. Opt-in from
    /// the menu; takes effect on the next refined `transcribe`. Default no-op for engines that
    /// don't decode.
    fn set_noisy_room(&mut self, _on: bool) {}
}

/// A choice like "en+es" means "whichever of these is being spoken". Whisper's own "auto" weighs
/// all 99 languages and can wander off to a third one; choosing between the two the user speaks
/// cannot. Returns None for a single language or "auto".
#[cfg_attr(not(feature = "whisper"), allow(dead_code))]
fn language_set(code: &str) -> Option<Vec<&str>> {
    let set: Vec<&str> = code.split('+').filter(|c| !c.is_empty()).collect();
    (set.len() > 1).then_some(set)
}

/// The likeliest of `codes`; the first one when nothing scores (an English-only model, say).
#[cfg_attr(not(feature = "whisper"), allow(dead_code))]
fn likeliest<'a>(codes: &[&'a str], score: impl Fn(&str) -> f32) -> &'a str {
    let mut best = codes[0];
    for &code in &codes[1..] {
        if score(code) > score(best) {
            best = code;
        }
    }
    best
}

/// Deterministic mock for tests and for machines without a model present.
pub struct MockAsr {
    pub refined: String,
}

impl AsrEngine for MockAsr {
    fn transcribe(&mut self, pcm: &[f32]) -> Result<Transcript, AsrError> {
        if pcm.is_empty() {
            return Err(AsrError::Empty);
        }
        Ok(Transcript {
            instant: None,
            refined: self.refined.clone(),
            language: Some("en".into()),
        })
    }
}

/// Convert interleaved i16 PCM to the f32 format the engines expect.
pub fn pcm_i16_to_f32(samples: &[i16]) -> Vec<f32> {
    samples.iter().map(|&s| s as f32 / 32768.0).collect()
}

#[cfg(feature = "whisper")]
pub mod whisper {
    use super::{AsrEngine, AsrError};
    use cadence_ipc::Transcript;
    use whisper_rs::{
        FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters, WhisperState,
    };

    /// Audio the live preview needs before its language guess is kept for the utterance (2 s).
    const SETTLED_SAMPLES: usize = 32_000;

    pub struct WhisperAsr {
        ctx: WhisperContext,
        threads: i32,
        /// Reusable decode state for the instant pass, created lazily and kept alive across a
        /// stream so we pay `whisper_init_state` (KV-cache alloc) once per utterance, not per
        /// partial. Cleared at utterance boundaries via [`reset_stream`](WhisperAsr::reset_stream).
        partial_state: Option<WhisperState>,
        /// Encoder context length for the instant pass (§12.3). 0 = model default (1500 frames
        /// for base = 30 s). Shrinking it caps the encoder cost on short windows — the same knob
        /// whisper.cpp's `stream` example exposes as `--audio-ctx`. Must stay ≥ the window's own
        /// frame count (~50 frames/s) or trailing audio is truncated.
        partial_audio_ctx: i32,
        /// Decode language passed to whisper. "auto" lets whisper detect the spoken language
        /// per utterance (multilingual models only) — this is what makes bilingual dictation
        /// "just work". An explicit ISO code ("en", "es") pins it. Resolved once from
        /// `CADENCE_LANG` at load; see [`resolve_language`].
        lang: String,
        /// The preview's settled language for this utterance when `lang` is a set ("en+es").
        /// The final pass always decides again, from the whole recording.
        partial_lang: Option<String>,
        /// Personal-dictionary bias (§): fed to whisper as `initial_prompt` on the refined pass
        /// so proper nouns / jargon the user added decode with the right spelling. Empty = no
        /// bias. Set by the shell from the stored vocabulary.
        prompt: String,
        /// Noisy-room mode: beam search on the refined pass (see `refined_beam`).
        noisy_room: bool,
    }

    /// Encoder frames per second of audio: whisper's mel is 100 fps, and the encoder's first
    /// conv layer strides by 2.
    const ENCODER_FRAMES_PER_SEC: f32 = 50.0;
    /// Full encoder context — 30 s, what the model was trained at.
    const FULL_AUDIO_CTX: i32 = 1500;
    /// Headroom over the audio's own frame count. The encoder must see past the last frame of
    /// speech (trailing context is what lets it finish a word), and detection of a stray frame
    /// boundary should never clip the tail.
    const REFINED_CTX_MARGIN: i32 = 128;
    /// Never shrink below this. Sizing the window to the audio is *not* free: the model has only
    /// ever seen full-length positional embeddings, so a short window degrades accuracy even
    /// when it covers every frame of speech. Measured on the §30 fixtures (bundled small, 225
    /// ref words, 2026-07-25) — the cliff is steep and 1280 is the knee:
    ///
    /// | audio_ctx | WER | mean ASR |
    /// |---|---|---|
    /// | 1500 (full) | 1.778 % | 642 ms |
    /// | **1280** | **1.778 %** | **566 ms** |
    /// | 1024 | 2.222 % | 556 ms |
    /// | 768 | 3.556 % | 503 ms |
    /// | sized-to-audio (~384) | 4.000 % | 458 ms |
    ///
    /// Accuracy is the daily-use bottleneck, so we take only the free 12 % and stop.
    const MIN_REFINED_CTX: i32 = 1280;

    /// Encoder context for a refined decode of `samples` at 16 kHz.
    ///
    /// Whisper always encodes a 30 s mel, padding a 4 s utterance with 26 s of silence and paying
    /// full encoder cost for it. Trimming `audio_ctx` (the knob whisper.cpp's `stream` example
    /// exposes) reclaims some of that — but only down to [`MIN_REFINED_CTX`], below which
    /// accuracy falls off a cliff. Long utterances still grow the window to cover their own
    /// audio: truncating real speech is the one thing this must never do.
    ///
    /// `CADENCE_REFINED_CTX` overrides: a frame count pins it, `0` restores the full 30 s
    /// encoder (the pre-2026-07-25 behaviour) for A/B measurement.
    fn refined_audio_ctx(samples: usize) -> i32 {
        if let Some(v) = std::env::var("CADENCE_REFINED_CTX")
            .ok()
            .and_then(|s| s.trim().parse::<i32>().ok())
        {
            return v.clamp(0, FULL_AUDIO_CTX);
        }
        let secs = samples as f32 / 16_000.0;
        let needed = (secs * ENCODER_FRAMES_PER_SEC).ceil() as i32 + REFINED_CTX_MARGIN;
        needed.clamp(MIN_REFINED_CTX, FULL_AUDIO_CTX)
    }

    /// Refined-pass sampling. Greedy by default (the measured latency/accuracy point); the
    /// opt-in noisy-room mode switches to beam search (see [`super::refined_beam`]), and
    /// `CADENCE_BEAM=<n>` still overrides for A/B measurement (qa/noise-bench.sh).
    fn refined_strategy(noisy_room: bool) -> SamplingStrategy {
        let env = std::env::var("CADENCE_BEAM").ok();
        match super::refined_beam(env.as_deref(), noisy_room) {
            Some(beam_size) => SamplingStrategy::BeamSearch {
                beam_size,
                patience: -1.0,
            },
            None => SamplingStrategy::Greedy { best_of: 1 },
        }
    }

    /// `1`/`true`/`on` → true; anything else (or unset) → false. A/B switches only.
    fn env_flag(name: &str) -> bool {
        super::parse_flag(std::env::var(name).ok().as_deref())
    }

    /// Language for the decode: `CADENCE_LANG` if set (e.g. "es" to force Spanish, "en" to
    /// force English), otherwise "auto" so whisper detects it from the audio. Auto-detection
    /// requires a multilingual model — the English-only `.en` tiers ignore it and stay English.
    fn resolve_language() -> String {
        std::env::var("CADENCE_LANG")
            .ok()
            .map(|s| s.trim().to_lowercase())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "auto".into())
    }

    impl WhisperAsr {
        pub fn load(model_path: &str) -> Result<Self, AsrError> {
            let mut cparams = WhisperContextParameters::default();
            // Flash attention: a fused attention kernel, mathematically the same result with a
            // smaller memory footprint — pure latency, no accuracy cost (verified against the
            // §30 harness, not assumed). Off by default in whisper-rs; we opt in.
            // `CADENCE_FLASH_ATTN=0` disables it for A/B measurement.
            cparams.flash_attn = std::env::var("CADENCE_FLASH_ATTN")
                .ok()
                .map(|v| v.trim() != "0")
                .unwrap_or(true);
            let ctx = WhisperContext::new_with_params(model_path, cparams)
                .map_err(|e| AsrError::Engine(format!("model load: {e}")))?;
            let threads = std::thread::available_parallelism()
                .map(|n| (n.get() as i32).min(8))
                .unwrap_or(4);
            Ok(Self {
                ctx,
                threads,
                partial_state: None,
                partial_audio_ctx: 0,
                lang: resolve_language(),
                partial_lang: None,
                prompt: String::new(),
                noisy_room: false,
            })
        }

        /// Cap the instant-pass encoder length (frames; ~50 per second of audio). 0 restores the
        /// model default. Callers should size this to their rolling-window cap.
        pub fn set_partial_audio_ctx(&mut self, frames: i32) {
            self.partial_audio_ctx = frames;
        }

        /// The one language to decode in: `lang` itself, or the likelier member of a set.
        fn spoken_language(&self, state: &mut WhisperState, pcm: &[f32]) -> String {
            let Some(set) = super::language_set(&self.lang) else {
                return self.lang.clone();
            };
            let threads = self.threads as usize;
            let probs = state
                .pcm_to_mel(pcm, threads)
                .and_then(|()| state.lang_detect(0, threads))
                .map(|(_, probs)| probs)
                .unwrap_or_default();
            let score = |code: &str| {
                whisper_rs::get_lang_id(code)
                    .and_then(|id| probs.get(id as usize).copied())
                    .unwrap_or(0.0)
            };
            super::likeliest(&set, score).to_string()
        }
    }

    /// Low-latency instant-pass params. Free function (not a method) so it borrows nothing from
    /// `WhisperAsr` — otherwise the returned [`FullParams`] would pin an immutable borrow of
    /// `self` that collides with the `&mut partial_state` the decode needs.
    fn fast_params<'a>(threads: i32, audio_ctx: i32, lang: &'a str) -> FullParams<'a, 'a> {
        let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
        params.set_n_threads(threads);
        params.set_language(Some(lang));
        params.set_print_special(false);
        params.set_print_progress(false);
        params.set_print_realtime(false);
        params.set_print_timestamps(false);
        params.set_suppress_blank(true);
        // Instant-pass shortcuts: one segment, no cross-window prompt, capped encoder.
        params.set_single_segment(true);
        params.set_no_context(true);
        if audio_ctx > 0 {
            params.set_audio_ctx(audio_ctx);
        }
        params
    }

    /// What to record as the utterance's language: the code it was decoded in. "auto" stays
    /// unknown (whisper detected it internally, but we don't surface the id here).
    fn reported_language(decoded: String) -> Option<String> {
        (decoded != "auto").then_some(decoded)
    }

    impl AsrEngine for WhisperAsr {
        fn transcribe(&mut self, pcm: &[f32]) -> Result<Transcript, AsrError> {
            if pcm.is_empty() {
                return Err(AsrError::Empty);
            }
            let mut state = self
                .ctx
                .create_state()
                .map_err(|e| AsrError::Engine(format!("state: {e}")))?;
            let lang = self.spoken_language(&mut state, pcm);
            let mut params = FullParams::new(refined_strategy(self.noisy_room));
            params.set_n_threads(self.threads);
            params.set_language(Some(&lang));
            if env_flag("CADENCE_SUPPRESS_NST") {
                params.set_suppress_nst(true);
            }
            params.set_print_special(false);
            params.set_print_progress(false);
            params.set_print_realtime(false);
            params.set_print_timestamps(false);
            params.set_suppress_blank(true);
            // Personal-dictionary bias: proper nouns/jargon spell correctly (§). Refined pass
            // only — the instant pass stays lean, and the refined text is authoritative.
            if !self.prompt.is_empty() {
                params.set_initial_prompt(&self.prompt);
            }
            // Encode only as much context as the audio occupies (see `refined_audio_ctx`).
            let ctx_frames = refined_audio_ctx(pcm.len());
            if ctx_frames > 0 && ctx_frames < FULL_AUDIO_CTX {
                params.set_audio_ctx(ctx_frames);
            }
            state
                .full(params, pcm)
                .map_err(|e| AsrError::Engine(format!("decode: {e}")))?;
            let refined = collect_text(&state);
            if refined.is_empty() {
                return Err(AsrError::Empty);
            }
            Ok(Transcript {
                instant: None,
                refined,
                language: reported_language(lang),
            })
        }

        fn transcribe_partial(&mut self, pcm: &[f32]) -> Result<Transcript, AsrError> {
            if pcm.is_empty() {
                return Err(AsrError::Empty);
            }
            // A state that has decoded a preview keeps the capped encoder, and detecting on that is
            // unreliable for Spanish. Listen for the language on a fresh one.
            let detecting = self.partial_lang.is_none() && super::language_set(&self.lang).is_some();
            if self.partial_state.is_none() || detecting {
                self.partial_state = Some(
                    self.ctx
                        .create_state()
                        .map_err(|e| AsrError::Engine(format!("partial state: {e}")))?,
                );
            }
            let mut state = self.partial_state.take().expect("state just ensured");
            let lang = match &self.partial_lang {
                Some(settled) => settled.clone(),
                None => self.spoken_language(&mut state, pcm),
            };
            if pcm.len() >= SETTLED_SAMPLES {
                self.partial_lang = Some(lang.clone());
            }
            let params = fast_params(self.threads, self.partial_audio_ctx, &lang);
            let decoded = state.full(params, pcm);
            let text = collect_text(&state);
            self.partial_state = Some(state);
            decoded.map_err(|e| AsrError::Engine(format!("partial decode: {e}")))?;
            if text.is_empty() {
                return Err(AsrError::Empty);
            }
            Ok(Transcript {
                instant: Some(text.clone()),
                refined: text,
                language: reported_language(lang),
            })
        }

        fn reset_stream(&mut self) {
            self.partial_state = None;
            self.partial_lang = None;
        }

        fn set_language(&mut self, lang: &str) {
            let lang = lang.trim();
            if !lang.is_empty() && !lang.eq_ignore_ascii_case(&self.lang) {
                self.lang = lang.to_lowercase();
                self.partial_lang = None;
            }
        }

        fn set_prompt(&mut self, prompt: &str) {
            self.prompt = prompt.trim().to_string();
        }

        fn set_noisy_room(&mut self, on: bool) {
            self.noisy_room = on;
        }
    }

    fn collect_text(state: &WhisperState) -> String {
        let mut out = String::new();
        for segment in state.as_iter() {
            if let Ok(text) = segment.to_str() {
                out.push_str(text);
            }
        }
        // Noise makes whisper caption the room instead of the speaker ("[indistinct chatter]",
        // "(music)") — never words the user said, so they must not be typed into their document.
        // `CADENCE_KEEP_CAPTIONS=1` keeps them, for before/after measurement only.
        if super::parse_flag(std::env::var("CADENCE_KEEP_CAPTIONS").ok().as_deref()) {
            return out.trim().to_string();
        }
        super::strip_non_speech(&out)
    }
}

/// Sound words: a `(...)`/`*...*` span must contain at least one of these to be a caption.
const CAPTION_SOUNDS: &[&str] = &[
    "music", "laugh", "laughs", "laughing", "laughter", "applause", "clapping", "cheering",
    "chatter", "chattering", "inaudible", "indistinct", "unintelligible", "silence", "cough",
    "coughs", "coughing", "sigh", "sighs", "sniffs", "mumbling", "mumbles", "crosstalk",
    "blank_audio", "humming", "beep", "beeping", "whispering", "whispers", "noise", "noises",
];

/// Words allowed alongside a sound word in a caption ("upbeat music", "speaking in foreign
/// language", "crowd chattering"). EVERY word of a `(...)`/`*...*` span must be a sound or one of
/// these — so "(talking points)", "(background)" and "(foreign policy)" stay as the user's text.
const CAPTION_MODIFIERS: &[&str] = &[
    "upbeat", "soft", "gentle", "dramatic", "loud", "light", "quiet", "background", "crowd",
    "audience", "people", "speaking", "talking", "in", "a", "foreign", "language", "and",
    "playing", "continues", "plays", "static", "electronic", "piano", "guitar", "instrumental",
];

/// Whole captions whisper emits that carry no sound word.
const CAPTION_PHRASES: &[&str] = &[
    "speaking in foreign language",
    "speaking foreign language",
    "foreign language",
    "no speech",
];

/// Close the gap a removed caption leaves in `out`, given the input `chars` resuming at `next`;
/// returns where copying continues. Only the gap is touched (issue #95), never the rest:
/// - spaces/tabs on both sides of the caption go;
/// - at the start of the text or of a line, punctuation the caption left behind goes too
///   ("[Music], send it" → "send it", also after a line break) — but not a decimal point
///   (".5 mg" stays: a dropped point is a 10x dose);
/// - a caption alone on a line doesn't add line breaks: the run of breaks around it keeps the
///   longer of its two sides (one break stays one, a paragraph break stays one paragraph break);
/// - otherwise one space rejoins the halves, unless closing punctuation follows.
fn close_caption_gap(out: &mut String, chars: &[char], mut next: usize) -> usize {
    fn skip_blanks(chars: &[char], mut j: usize) -> usize {
        while j < chars.len() && matches!(chars[j], ' ' | '\t') {
            j += 1;
        }
        j
    }
    fn line_break_len(chars: &[char], j: usize) -> usize {
        match (chars.get(j), chars.get(j + 1)) {
            (Some('\r'), Some('\n')) => 2,
            (Some('\n' | '\r'), _) => 1,
            _ => 0,
        }
    }
    while out.ends_with([' ', '\t']) {
        out.pop();
    }
    next = skip_blanks(chars, next);
    let at_line_start = out.is_empty() || out.ends_with(['\n', '\r']);
    if at_line_start {
        // Punctuation the caption orphaned at a line start; never a decimal point.
        while let Some(&c) = chars.get(next) {
            let decimal = c == '.' && chars.get(next + 1).is_some_and(|d| d.is_ascii_digit());
            if !matches!(c, ',' | '.' | ';' | ':' | '!' | '?') || decimal {
                break;
            }
            next = skip_blanks(chars, next + 1);
        }
        if !out.is_empty() {
            // Keep the longer run of line breaks, not both runs.
            let before = out.matches('\n').count() - out.trim_end_matches(['\n', '\r']).matches('\n').count();
            let mut skipped = 0;
            while skipped < before.max(1) {
                let n = line_break_len(chars, next);
                if n == 0 {
                    break;
                }
                next += n;
                skipped += 1;
            }
        }
        return next;
    }
    let closes = matches!(
        chars.get(next),
        None | Some('\n' | '\r' | ',' | '.' | '!' | '?' | ';' | ':' | ')' | ']' | '}' | '\u{201D}' | '\u{2019}' | '\u{2026}')
    );
    if !closes {
        out.push(' ');
    }
    next
}

/// Remove whisper's non-speech captions from a transcript (Step 15, noise in loud rooms).
///
/// - `[...]`: whisper's caption convention ("[BLANK_AUDIO]", "[Music]", "[indistinct chatter]").
///   Removed when non-empty, letters/spaces/`_`/`-` only and at most six words — anything with
///   digits or symbols ("[0]", "[TODO: x]") stays.
/// - `(...)` and `*...*`: removed only when every word is caption vocabulary and at least one is
///   a sound ([`CAPTION_SOUNDS`], [`CAPTION_MODIFIERS`]): "(upbeat music)", "*laughs*" go;
///   "(talking points)", "(see appendix)", "init()", "**bold**" stay.
/// - `♪ ... ♪` / `♫`: lyrics transcribed off background music; the span and stray notes go.
///
/// Text with no caption is returned exactly as before this filter existed (only trimmed): the
/// user's own spacing, newlines and leading punctuation (".5 mg") are never touched. Tidying runs
/// only around a removed span. A transcript that was nothing but captions comes back empty, which
/// callers already treat as "no speech".
pub fn strip_non_speech(text: &str) -> String {
    fn word_key(w: &str) -> String {
        w.trim_matches(|c: char| !c.is_alphanumeric() && c != '_').to_lowercase()
    }
    fn plain(inner: &str) -> bool {
        inner
            .chars()
            .all(|c| c.is_alphabetic() || c.is_whitespace() || c == '_' || c == '-' || c == '\'')
    }
    fn square_caption(inner: &str) -> bool {
        let n = inner.split_whitespace().count();
        (1..=6).contains(&n) && plain(inner)
    }
    fn sound_caption(inner: &str) -> bool {
        let words: Vec<String> = inner.split_whitespace().map(word_key).collect();
        if words.is_empty() || words.len() > 6 || !plain(inner) {
            return false;
        }
        if CAPTION_PHRASES.contains(&words.join(" ").as_str()) {
            return true;
        }
        let known = |w: &String| {
            CAPTION_SOUNDS.contains(&w.as_str()) || CAPTION_MODIFIERS.contains(&w.as_str())
        };
        words.iter().all(known) && words.iter().any(|w| CAPTION_SOUNDS.contains(&w.as_str()))
    }

    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut dropped = false;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let close = match c {
            '[' => Some(']'),
            '(' => Some(')'),
            '*' => Some('*'),
            '\u{266A}' | '\u{266B}' => Some(c),
            _ => None,
        };
        if let Some(close) = close {
            let span_end = chars[i + 1..].iter().position(|&x| x == close);
            let drop_len = match (c, span_end) {
                (_, Some(off)) => {
                    let inner: String = chars[i + 1..i + 1 + off].iter().collect();
                    let is_caption = match c {
                        '[' => square_caption(&inner),
                        '(' | '*' => sound_caption(&inner),
                        _ => true, // ♪ lyrics ♪
                    };
                    is_caption.then_some(off + 2)
                }
                ('\u{266A}' | '\u{266B}', None) => Some(1),
                _ => None,
            };
            if let Some(len) = drop_len {
                dropped = true;
                i = close_caption_gap(&mut out, &chars, i + len);
                continue;
            }
        }
        out.push(c);
        i += 1;
    }

    if !dropped {
        return text.trim().to_string();
    }
    out.trim().to_string()
}

/// Beam width from a `CADENCE_BEAM` value: `Some(n)` for n >= 2 (capped at 8), `None` (greedy)
/// for unset, garbage, 0 or 1.
pub(crate) fn parse_beam(v: Option<&str>) -> Option<i32> {
    match v?.trim().parse::<i32>().ok()? {
        n if n >= 2 => Some(n.min(8)),
        _ => None,
    }
}

/// Beam width the noisy-room mode uses: the width qa/noise-bench.sh measured in Step 15
/// (babble at speaker level: 17.8 % → ~13.9 % WER; one extra error on quiet audio).
pub const NOISY_ROOM_BEAM: i32 = 5;

/// Refined-pass beam width: an explicit `CADENCE_BEAM` (n >= 2) wins, for A/B measurement;
/// otherwise noisy-room mode means [`NOISY_ROOM_BEAM`], and off means greedy (`None`).
pub(crate) fn refined_beam(env: Option<&str>, noisy_room: bool) -> Option<i32> {
    parse_beam(env).or(noisy_room.then_some(NOISY_ROOM_BEAM))
}

/// A/B switch value: `1`/`true`/`on` (any case) → true, everything else → false.
pub(crate) fn parse_flag(v: Option<&str>) -> bool {
    v.map(|v| matches!(v.trim().to_lowercase().as_str(), "1" | "true" | "on"))
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_plus_makes_a_language_set() {
        assert_eq!(language_set("en+es"), Some(vec!["en", "es"]));
        for single in ["en", "es", "auto", "", "en+", "+"] {
            assert_eq!(language_set(single), None, "{single}");
        }
    }

    #[test]
    fn likeliest_picks_within_the_set_and_falls_back_to_the_first() {
        let heard = |code: &str| match code {
            "pt" => 0.6, // a third language scoring highest must not win
            "es" => 0.3,
            "en" => 0.1,
            _ => 0.0,
        };
        assert_eq!(likeliest(&["en", "es"], heard), "es");
        assert_eq!(likeliest(&["en", "es"], |_| 0.0), "en");
    }

    #[test]
    fn captions_are_stripped() {
        assert_eq!(strip_non_speech("[indistinct chatter]"), "");
        assert_eq!(strip_non_speech(" [BLANK_AUDIO]"), "");
        assert_eq!(strip_non_speech("(upbeat music)"), "");
        assert_eq!(
            strip_non_speech("[Music] Send the invoice by Friday."),
            "Send the invoice by Friday."
        );
        assert_eq!(
            strip_non_speech("Send it (laughs) by Friday, okay?"),
            "Send it by Friday, okay?"
        );
        assert_eq!(strip_non_speech("Sure *coughs* that works."), "Sure that works.");
        assert_eq!(strip_non_speech("Hello [crowd noise], team."), "Hello, team.");
        assert_eq!(strip_non_speech("\u{266A} la la love \u{266A} Call me."), "Call me.");
        assert_eq!(strip_non_speech("Done \u{266B}"), "Done");
    }

    #[test]
    fn real_text_in_brackets_survives() {
        // Parentheses without a sound word are the user's own punctuation.
        assert_eq!(
            strip_non_speech("Budget (see appendix) is final."),
            "Budget (see appendix) is final."
        );
        // Ordinary words that also appear in captions do not make prose a caption.
        for keep in [
            "The agenda (talking points) is attached.",
            "Use the (background) layer.",
            "We discussed (foreign policy) today.",
            "We met (after the music festival last summer in town) again.",
        ] {
            assert_eq!(strip_non_speech(keep), keep);
        }
        // Digits/symbols mean it is content, not a caption.
        assert_eq!(strip_non_speech("Use items[0] here."), "Use items[0] here.");
        assert_eq!(strip_non_speech("[TODO: fix] later"), "[TODO: fix] later");
        // Empty pairs are code/markdown, not captions.
        assert_eq!(strip_non_speech("Call init() first."), "Call init() first.");
        assert_eq!(strip_non_speech("use foo[] here"), "use foo[] here");
        assert_eq!(strip_non_speech("**Note** this"), "**Note** this");
        // Lone markers stay.
        assert_eq!(strip_non_speech("a * b = c"), "a * b = c");
        assert_eq!(strip_non_speech("Plain dictation."), "Plain dictation.");
    }

    #[test]
    fn uncaptioned_text_is_untouched() {
        // No caption removed → identical to the old trim-only behaviour.
        assert_eq!(strip_non_speech(".5 milligrams twice a day"), ".5 milligrams twice a day");
        assert_eq!(strip_non_speech("...so anyway, send it"), "...so anyway, send it");
        assert_eq!(strip_non_speech("ratio 3 : 1"), "ratio 3 : 1");
        assert_eq!(strip_non_speech("line one\nline two"), "line one\nline two");
        assert_eq!(strip_non_speech("  padded  "), "padded");
        // A caption mid-text tidies only the gap, and leading punctuation is kept.
        assert_eq!(
            strip_non_speech(".5 mg (coughs) daily"),
            ".5 mg daily"
        );
        // Typical whisper captions with modifiers.
        assert_eq!(strip_non_speech("(speaking in foreign language)"), "");
        assert_eq!(strip_non_speech("(crowd chattering) Hi."), "Hi.");
    }

    #[test]
    fn removing_a_caption_only_tidies_its_own_gap() {
        // Issue #95: a dropped caption used to re-space the WHOLE transcript.
        assert_eq!(strip_non_speech("line one\n[Music]\nline two"), "line one\nline two");
        assert_eq!(strip_non_speech("ratio 3 : 1 (coughs)"), "ratio 3 : 1");
        assert_eq!(strip_non_speech("a  b [Music] c"), "a  b c");
        assert_eq!(strip_non_speech("first.\n[applause] Second"), "first.\nSecond");
        assert_eq!(strip_non_speech("[Music], send it"), "send it");
        // Review of #97: line starts, paragraph breaks, CRLF, ! and ?, decimals, closers.
        assert_eq!(strip_non_speech("para one\n\n[Music]\n\npara two"), "para one\n\npara two");
        assert_eq!(strip_non_speech("Thanks.\n[Music], send it"), "Thanks.\nsend it");
        assert_eq!(strip_non_speech("line one\r\n[Music]\r\nline two"), "line one\r\nline two");
        assert_eq!(strip_non_speech("[Applause]! Great, thanks"), "Great, thanks");
        assert_eq!(strip_non_speech("[Music] .5 mg twice daily"), ".5 mg twice daily");
        assert_eq!(strip_non_speech("wait [Music]\u{2026}"), "wait\u{2026}");
        assert_eq!(strip_non_speech("(see [Music])"), "(see)");
    }

    #[test]
    fn beam_override_parses_and_caps() {
        assert_eq!(parse_beam(None), None);
        assert_eq!(parse_beam(Some("")), None);
        assert_eq!(parse_beam(Some("1")), None);
        assert_eq!(parse_beam(Some("0")), None);
        assert_eq!(parse_beam(Some("five")), None);
        assert_eq!(parse_beam(Some(" 5 ")), Some(5));
        assert_eq!(parse_beam(Some("64")), Some(8));
    }

    #[test]
    fn noisy_room_picks_beam_and_env_still_wins() {
        assert_eq!(refined_beam(None, false), None, "default stays greedy");
        assert_eq!(refined_beam(None, true), Some(NOISY_ROOM_BEAM));
        assert_eq!(refined_beam(Some("3"), true), Some(3), "explicit A/B width wins");
        assert_eq!(refined_beam(Some("3"), false), Some(3));
        assert_eq!(refined_beam(Some("junk"), true), Some(NOISY_ROOM_BEAM));
    }

    #[test]
    fn flag_override_is_strict() {
        assert!(parse_flag(Some("1")));
        assert!(parse_flag(Some("On")));
        assert!(parse_flag(Some("TRUE")));
        assert!(!parse_flag(Some("0")));
        assert!(!parse_flag(Some("yes please")));
        assert!(!parse_flag(None));
    }

    #[test]
    fn mock_returns_configured_text() {
        let mut m = MockAsr {
            refined: "hello world".into(),
        };
        assert_eq!(m.transcribe(&[0.1, 0.2]).unwrap().refined, "hello world");
    }

    #[test]
    fn mock_reports_empty_on_silence_window() {
        let mut m = MockAsr {
            refined: "x".into(),
        };
        assert!(matches!(m.transcribe(&[]), Err(AsrError::Empty)));
    }

    #[test]
    fn i16_conversion_is_normalized() {
        let f = pcm_i16_to_f32(&[0, i16::MAX, i16::MIN]);
        assert_eq!(f[0], 0.0);
        assert!((f[1] - 0.99997).abs() < 1e-4);
        assert_eq!(f[2], -1.0);
    }
}
