//! Live transcription engine: Silero VAD → Conformer ca-es (partial + final) → online speaker
//! clustering. Port of `mvp/live.py` on top of sherpa-onnx.

use crate::i18n::tr;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, anyhow};
use serde::Serialize;
use sherpa_onnx::{
    OfflineNemoEncDecCtcModelConfig, OfflineRecognizer, OfflineRecognizerConfig,
    OfflineTransducerModelConfig, SileroVadModelConfig,
    SpeakerEmbeddingExtractor, SpeakerEmbeddingExtractorConfig, VadModelConfig,
    VoiceActivityDetector,
};

pub const SAMPLE_RATE: usize = 16_000;
const VAD_WINDOW: usize = 512;
/// How often the in-progress utterance is re-decoded, in seconds of audio.
pub const PARTIAL_EVERY_S: f32 = 0.6;
/// Shorter utterances can't create or update speakers (their embeddings are too noisy).
const MIN_EMBED_S: f32 = 1.0;

/// A voice known before the meeting (the user's saved one) is recognised a little more easily
/// than two voices are told apart: its print was recorded elsewhere (close to the microphone,
/// reading), so in a meeting the same person scores lower. This much under the threshold…
const KNOWN_SLACK: f32 = 0.10;
/// …as long as it's clearly the closest: this far above any other speaker. The meeting of
/// 1 December 2026: the user 0.67 against their print (threshold 0.70), the next one 0.37; the
/// other person, 0.05 and 0.21 against the print. To measure with more meetings (voice_probe).
const KNOWN_MARGIN: f32 = 0.15;

/// Shortest utterance that may start a new speaker (shorter ones join the closest one): short
/// phrases, above all on calls, have the least reliable voice prints. On the hand-labelled
/// meeting 1–2.5 s score the same (88%), 3 s drops to 75%. `TRANSCRIPTOR_NEW_SPEAKER_S` overrides it.
fn new_speaker_min_s() -> f32 {
    std::env::var("TRANSCRIPTOR_NEW_SPEAKER_S").ok().and_then(|v| v.parse().ok()).unwrap_or(2.0)
}
/// Audio kept before the VAD fires, so partials don't miss the first syllable.
const PREROLL_S: f32 = 0.4;
const MAX_SPEECH_S: f32 = 15.0;
/// Partials only re-decode the tail of the utterance, to bound CPU on long sentences.
const PARTIAL_MAX_S: f32 = 8.0;

/// Speaker-embedding model for live clustering. On hand-labelled lines of a real meeting, NeMo
/// TitaNet-small at threshold 0.7 got 88% right vs 75% for 3D-Speaker (see bench/speakers_eval.py).
/// `TRANSCRIPTOR_EMBEDDING` overrides it for experiments.
pub fn embedding_model() -> String {
    std::env::var("TRANSCRIPTOR_EMBEDDING").unwrap_or_else(|_| "nemo_en_titanet_small.onnx".into())
}

static APP_MODELS: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

/// Set at startup: `<app data>/models`, where downloaded models go.
pub fn set_app_models_dir(dir: PathBuf) {
    let _ = APP_MODELS.set(dir);
}

/// Where the model files live: `TRANSCRIPTOR_MODELS`, else the repo's `models/` folder when the
/// app was built on this Mac (development), else the app's data folder.
pub fn models_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("TRANSCRIPTOR_MODELS") {
        return PathBuf::from(dir);
    }
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../models");
    if repo.is_dir() {
        return repo;
    }
    APP_MODELS.get().cloned().unwrap_or(repo)
}

fn path_str(p: PathBuf) -> Result<String> {
    if !p.exists() {
        return Err(anyhow!(tr!("model_missing", path = p.display())));
    }
    Ok(p.to_string_lossy().into_owned())
}

/// Models loaded once and shared by sessions.
pub struct Models {
    pub kind: LiveModel,
    recognizer: OfflineRecognizer,
    embedder: SpeakerEmbeddingExtractor,
    vad_model: String,
}

/// Which speech model transcribes live, by the meeting's language.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LiveModel {
    /// The AINA Conformer: Catalan and Spanish, also mixed in one sentence.
    CatalanSpanish,
    /// NVIDIA Parakeet TDT-CTC 110M (models.rs ENGLISH).
    English,
    /// HiTZ's Basque and Spanish Conformer, in beta (models.rs BASQUE).
    Basque,
}

impl LiveModel {
    /// `language`: "ca", "es", "ca-es", "en" or "eu-es" (Settings.language in the UI).
    pub fn for_language(language: &str) -> Self {
        match language {
            "en" => Self::English,
            "eu-es" => Self::Basque,
            _ => Self::CatalanSpanish,
        }
    }
}

/// How the live models are loaded. The computer uses the full-precision Conformer on 4 threads;
/// a phone, the int8 one (137 MB instead of 481) on fewer.
#[derive(Debug, Clone, Copy)]
pub struct LoadOptions {
    pub int8: bool,
    pub threads: i32,
}

impl Default for LoadOptions {
    fn default() -> Self {
        Self { int8: false, threads: 4 }
    }
}

impl Models {
    pub fn load(dir: &Path, kind: LiveModel) -> Result<Self> {
        Self::load_with(dir, kind, LoadOptions::default())
    }

    pub fn load_with(dir: &Path, kind: LiveModel, opts: LoadOptions) -> Result<Self> {
        Self::load_split(dir, dir, kind, opts)
    }

    /// As `load_with`, with the transcription model's folder under `asr_root` and the voice
    /// activity and speaker models under `dir`: the phone has the latter in the app and downloads
    /// Basque into its data folder.
    pub fn load_split(dir: &Path, asr_root: &Path, kind: LiveModel, opts: LoadOptions) -> Result<Self> {
        let mut config = OfflineRecognizerConfig::default();
        let file = |name: &str| if opts.int8 { format!("{name}.int8.onnx") } else { format!("{name}.onnx") };
        match kind {
            LiveModel::CatalanSpanish => {
                let asr = asr_root.join("conformer-ca-es-sherpa");
                config.model_config.transducer = OfflineTransducerModelConfig {
                    encoder: Some(path_str(asr.join(file("encoder")))?),
                    decoder: Some(path_str(asr.join(file("decoder")))?),
                    joiner: Some(path_str(asr.join(file("joiner")))?),
                };
                config.model_config.tokens = Some(path_str(asr.join("tokens.txt"))?);
                config.model_config.model_type = Some("nemo_transducer".into());
            }
            LiveModel::Basque => {
                let asr = crate::models::BASQUE.path(asr_root);
                config.model_config.transducer = OfflineTransducerModelConfig {
                    encoder: Some(path_str(asr.join(file("encoder")))?),
                    decoder: Some(path_str(asr.join(file("decoder")))?),
                    joiner: Some(path_str(asr.join(file("joiner")))?),
                };
                config.model_config.tokens = Some(path_str(asr.join("tokens.txt"))?);
                config.model_config.model_type = Some("nemo_transducer".into());
            }
            LiveModel::English => {
                let asr = crate::models::ENGLISH.path(asr_root);
                config.model_config.nemo_ctc = OfflineNemoEncDecCtcModelConfig {
                    model: Some(path_str(asr.join("model.onnx"))?),
                };
                config.model_config.tokens = Some(path_str(asr.join("tokens.txt"))?);
            }
        }
        config.model_config.num_threads = opts.threads;
        config.decoding_method = Some("greedy_search".into());
        let recognizer =
            OfflineRecognizer::create(&config).context(tr!("speech_model_load_failed"))?;

        let embedder = SpeakerEmbeddingExtractor::create(&SpeakerEmbeddingExtractorConfig {
            model: Some(path_str(dir.join(embedding_model()))?),
            num_threads: 2,
            ..Default::default()
        })
        .context(tr!("speaker_model_load_failed"))?;

        Ok(Self {
            kind,
            recognizer,
            embedder,
            vad_model: path_str(dir.join("silero_vad.onnx"))?,
        })
    }

    pub fn transcribe(&self, samples: &[f32]) -> String {
        let stream = self.recognizer.create_stream();
        stream.accept_waveform(SAMPLE_RATE as i32, samples);
        self.recognizer.decode(&stream);
        stream
            .get_result()
            .map(|r| r.text.trim().to_string())
            .unwrap_or_default()
    }

    /// A voice print of `samples` (TitaNet, normalised), as live clustering compares them.
    pub fn embed(&self, samples: &[f32]) -> Option<Vec<f32>> {
        let stream = self.embedder.create_stream()?;
        stream.accept_waveform(SAMPLE_RATE as i32, samples);
        stream.input_finished();
        if !self.embedder.is_ready(&stream) {
            return None;
        }
        let mut emb = self.embedder.compute(&stream)?;
        let norm = emb.iter().map(|x| x * x).sum::<f32>().sqrt() + 1e-9;
        emb.iter_mut().for_each(|x| *x /= norm);
        Some(emb)
    }
}

/// Online clustering: each utterance joins the closest speaker or starts a new one.
struct SpeakerClusters {
    max_speakers: usize,
    threshold: f32,
    sums: Vec<Vec<f32>>,
    /// The speaker number of each cluster in `sums` (in order, unless the meeting goes on).
    ids: Vec<usize>,
    /// The number the next new speaker gets.
    next: usize,
    /// Index into `sums` of the last speaker heard (past the end: nobody yet, in a meeting that
    /// starts with known voices).
    last: usize,
    /// The first `known` clusters are voices known before the meeting (the user's, or those of a
    /// meeting that goes on): their prints only take in what sounds like them.
    known: usize,
}

impl SpeakerClusters {
    fn assign(&mut self, emb: Option<Vec<f32>>, duration: f32) -> usize {
        let id = |c: &Self, i: usize| c.ids.get(i).copied().unwrap_or(c.next);
        let Some(emb) = emb else { return id(self, self.last) };
        let reliable = duration >= MIN_EMBED_S;
        if self.sums.is_empty() {
            if reliable {
                self.sums.push(emb);
                self.ids.push(self.next);
                self.next += 1;
                return self.ids[0];
            }
            return self.next;
        }
        let sims: Vec<f32> = self
            .sums
            .iter()
            .map(|s| {
                let norm = s.iter().map(|x| x * x).sum::<f32>().sqrt() + 1e-9;
                s.iter().zip(&emb).map(|(a, b)| a * b).sum::<f32>() / norm
            })
            .collect();
        let (mut best, best_sim) =
            sims.iter()
                .copied()
                .enumerate()
                .fold(
                    (0, f32::MIN),
                    |acc, (i, s)| if s > acc.1 { (i, s) } else { acc },
                );

        // The closest is a known voice: does it sound enough like it, and clearly more than like anyone else?
        let known_match = best < self.known && {
            let second = sims.iter().enumerate().filter(|&(i, _)| i != best).map(|(_, &s)| s).fold(f32::MIN, f32::max);
            best_sim >= self.threshold - KNOWN_SLACK && best_sim - second.max(0.0) >= KNOWN_MARGIN
        };

        if known_match {
            if reliable {
                add_into(&mut self.sums[best], &emb);
            }
        } else if !reliable {
            // Short interjection: never create speakers from it; if unsure keep the current one.
            if best_sim < self.threshold {
                best = self.last;
            }
        } else if best_sim >= self.threshold {
            add_into(&mut self.sums[best], &emb);
        } else if self.sums.len() >= self.max_speakers || duration < new_speaker_min_s() {
            // It has to join someone, but never a known voice it doesn't sound like: that would
            // blur its print, and the person would stop being recognised (a short "holi" from
            // someone else at the start once took the user's place). The closest of the others,
            // or a new speaker if there are no others yet.
            if best < self.known {
                let other = (self.known..self.sums.len()).max_by(|&a, &b| sims[a].total_cmp(&sims[b]));
                match other {
                    Some(i) => {
                        best = i;
                        add_into(&mut self.sums[best], &emb);
                    }
                    None if self.sums.len() < self.max_speakers => {
                        self.sums.push(emb);
                        self.ids.push(self.next);
                        self.next += 1;
                        best = self.sums.len() - 1;
                    }
                    None => {}
                }
            } else {
                add_into(&mut self.sums[best], &emb);
            }
        } else {
            self.sums.push(emb);
            self.ids.push(self.next);
            self.next += 1;
            best = self.sums.len() - 1;
        }
        self.last = best;
        id(self, best)
    }
}

fn add_into(acc: &mut [f32], v: &[f32]) {
    acc.iter_mut().zip(v).for_each(|(a, b)| *a += b);
}

/// Where an utterance was heard. Each channel is transcribed by its own session, so the remote
/// side of a call never gets mixed with (or echoed into) the local microphone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Channel {
    Mic,
    System,
}

/// Speaker ids heard on the system channel start here, so both channels can share one id space.
pub const SYSTEM_SPEAKER_BASE: usize = 100;

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Event {
    Partial {
        channel: Channel,
        text: String,
    },
    Final {
        id: u32,
        channel: Channel,
        start: f32,
        end: f32,
        speaker: usize,
        text: String,
    },
}

pub struct LiveSession<'m> {
    models: &'m Models,
    channel: Channel,
    vad: VoiceActivityDetector,
    speakers: SpeakerClusters,
    leftover: Vec<f32>,
    preroll: VecDeque<f32>,
    speech: Vec<f32>,
    in_speech: bool,
    samples_seen: usize,
    last_partial: usize,
    partial_shown: bool,
    /// Provisional text while someone speaks; off while the recording is behind (a busy Mac).
    partials: bool,
    /// How often it's re-decoded, in seconds of audio (PARTIAL_EVERY_S; a phone saves battery with more).
    partial_every: f32,
    next_id: u32,
}

impl<'m> LiveSession<'m> {
    /// Caps how many speakers this channel can tell apart (1: everything is the same person).
    pub fn set_max_speakers(&mut self, max: usize) {
        self.speakers.max_speakers = max.max(1);
    }

    /// A meeting that goes on ("Continua"): the voices already heard on this channel, by speaker
    /// number (from 0), so they keep their number; new voices are numbered from `next`.
    pub fn known_speakers(&mut self, voices: Vec<(usize, Vec<f32>)>, next: usize) {
        let (ids, sums) = voices.into_iter().unzip();
        self.speakers.ids = ids;
        self.speakers.sums = sums;
        self.speakers.next = next;
        // Nobody has spoken yet: an unsure interjection mustn't go to a known voice.
        self.speakers.known = self.speakers.sums.len();
        self.speakers.last = self.speakers.known;
    }

    /// Turns the provisional text on or off (it costs about ten times the final text).
    pub fn set_partials(&mut self, on: bool) {
        self.partials = on;
    }

    /// How often the provisional text is redone, in seconds of audio.
    pub fn set_partial_every(&mut self, seconds: f32) {
        self.partial_every = seconds.max(0.2);
    }

    pub fn new(
        models: &'m Models,
        channel: Channel,
        max_speakers: usize,
        threshold: f32,
    ) -> Result<Self> {
        let config = VadModelConfig {
            silero_vad: SileroVadModelConfig {
                model: Some(models.vad_model.clone()),
                threshold: 0.5,
                min_silence_duration: 0.5,
                min_speech_duration: 0.25,
                window_size: VAD_WINDOW as i32,
                max_speech_duration: MAX_SPEECH_S,
            },
            sample_rate: SAMPLE_RATE as i32,
            num_threads: 1,
            ..Default::default()
        };
        let vad = VoiceActivityDetector::create(&config, 60.0)
            .ok_or_else(|| anyhow!(tr!("vad_load_failed")))?;
        Ok(Self {
            models,
            channel,
            vad,
            speakers: SpeakerClusters {
                max_speakers,
                threshold,
                sums: vec![],
                ids: vec![],
                next: 0,
                last: 0,
                known: 0,
            },
            leftover: vec![],
            preroll: VecDeque::new(),
            speech: vec![],
            in_speech: false,
            samples_seen: 0,
            last_partial: 0,
            partial_shown: false,
            partials: true,
            partial_every: PARTIAL_EVERY_S,
            next_id: 0,
        })
    }

    pub fn accept(&mut self, samples: &[f32]) -> Vec<Event> {
        let mut events = vec![];
        self.leftover.extend_from_slice(samples);
        let n = self.leftover.len() / VAD_WINDOW * VAD_WINDOW;
        let buf: Vec<f32> = self.leftover.drain(..n).collect();
        for window in buf.chunks(VAD_WINDOW) {
            self.vad.accept_waveform(window);
            self.track_speech(window);
            self.drain(&mut events);
        }
        self.samples_seen += samples.len();
        if let Some(e) = self.partial() {
            events.push(e);
        }
        events
    }

    pub fn finish(&mut self) -> Vec<Event> {
        let mut events = vec![];
        self.vad.flush();
        self.drain(&mut events);
        events
    }

    /// Keep our own copy of the in-progress utterance: the Rust VAD API has no current_segment.
    fn track_speech(&mut self, window: &[f32]) {
        let detected = self.vad.detected();
        if detected && !self.in_speech {
            self.speech = self.preroll.iter().copied().collect();
        }
        if detected {
            self.speech.extend_from_slice(window);
            let max = (MAX_SPEECH_S * SAMPLE_RATE as f32) as usize;
            if self.speech.len() > max {
                self.speech.drain(..self.speech.len() - max);
            }
        }
        self.in_speech = detected;
        self.preroll.extend(window.iter().copied());
        let keep = (PREROLL_S * SAMPLE_RATE as f32) as usize;
        while self.preroll.len() > keep {
            self.preroll.pop_front();
        }
    }

    fn drain(&mut self, events: &mut Vec<Event>) {
        while let Some(seg) = self.vad.front() {
            let samples = seg.samples().to_vec();
            let start = seg.start() as f32 / SAMPLE_RATE as f32;
            self.vad.pop();
            self.speech.clear();
            self.partial_shown = false;
            let duration = samples.len() as f32 / SAMPLE_RATE as f32;
            let text = self.models.transcribe(&samples);
            if text.is_empty() {
                continue;
            }
            let speaker = self.speakers.assign(self.models.embed(&samples), duration);
            let base = if self.channel == Channel::System {
                SYSTEM_SPEAKER_BASE
            } else {
                0
            };
            events.push(Event::Final {
                id: self.next_id,
                channel: self.channel,
                start: (start * 100.0).round() / 100.0,
                end: ((start + duration) * 100.0).round() / 100.0,
                speaker: base + speaker,
                text,
            });
            self.next_id += 1;
        }
    }

    fn partial(&mut self) -> Option<Event> {
        // Experiments that only look at final utterances can skip this cost.
        if !self.partials || std::env::var_os("TRANSCRIPTOR_NO_PARTIALS").is_some() {
            return None;
        }
        if !self.in_speech {
            if self.partial_shown {
                self.partial_shown = false;
                return Some(Event::Partial {
                    channel: self.channel,
                    text: String::new(),
                });
            }
            return None;
        }
        // Throttle on audio time, not wall time, so it behaves the same live and in simulations.
        if self.samples_seen - self.last_partial < (self.partial_every * SAMPLE_RATE as f32) as usize {
            return None;
        }
        self.last_partial = self.samples_seen;
        if self.speech.len() < SAMPLE_RATE / 2 {
            return None;
        }
        self.partial_shown = true;
        let max = (PARTIAL_MAX_S * SAMPLE_RATE as f32) as usize;
        let tail = &self.speech[self.speech.len().saturating_sub(max)..];
        Some(Event::Partial {
            channel: self.channel,
            text: self.models.transcribe(tail),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn voice(axis: usize) -> Vec<f32> {
        let mut v = vec![0.0; 8];
        v[axis] = 1.0;
        v
    }

    #[test]
    fn known_voices_keep_their_number() {
        let mut c = SpeakerClusters { max_speakers: 5, threshold: 0.7, sums: vec![], ids: vec![], next: 0, last: 0, known: 0 };
        // Speakers 0 and 2 were heard before (1 had no long enough line); new voices start at 3.
        c.ids = vec![0, 2];
        c.sums = vec![voice(0), voice(2)];
        c.next = 3;
        assert_eq!(c.assign(Some(voice(2)), 3.0), 2);
        assert_eq!(c.assign(Some(voice(0)), 3.0), 0);
        assert_eq!(c.assign(Some(voice(5)), 3.0), 3);
        assert_eq!(c.assign(Some(voice(5)), 3.0), 3);
        // A short interjection that matches nobody stays with whoever spoke last.
        assert_eq!(c.assign(Some(voice(6)), 0.5), 3);
    }

    /// The meeting of 1 December 2026 (Reunió de les 16:29): the user's voice saved, someone
    /// else says "holi què tal" (1.9 s) first, then talks, then the user talks.
    #[test]
    fn a_known_voice_keeps_its_print_and_is_recognised() {
        let mut c = SpeakerClusters { max_speakers: 5, threshold: 0.7, sums: vec![], ids: vec![], next: 0, last: 0, known: 0 };
        let me = voice(0);
        let other = {
            let mut v = vec![0.0; 8];
            v[0] = 0.18;
            v[1] = (1.0f32 - 0.18 * 0.18).sqrt();
            v
        };
        // As known_speakers leaves it.
        c.ids = vec![0];
        c.sums = vec![me.clone()];
        c.next = 1;
        c.known = 1;
        c.last = 1;
        // A short line from someone else: a new speaker, not "Tu".
        let first = c.assign(Some(other.clone()), 1.9);
        assert_ne!(first, 0);
        // The same person talking on: still them.
        assert_eq!(c.assign(Some(other.clone()), 11.0), first);
        // And the user is still "Tu": their print wasn't blurred.
        assert_eq!(c.assign(Some(me.clone()), 15.0), 0);
        // Their print took in only what sounds like them: nothing of the other voice.
        assert_eq!(c.sums[0][1], 0.0);
        // A known voice in a meeting scores a little lower than its print: still recognised if
        // it's clearly the closest (0.67 against a 0.70 threshold, the others far below).
        let mut e = SpeakerClusters { max_speakers: 5, threshold: 0.7, sums: vec![voice(0), voice(1)], ids: vec![0, 1], next: 2, last: 1, known: 1 };
        let mut close = vec![0.0; 8];
        close[0] = 0.67;
        close[2] = (1.0f32 - 0.67 * 0.67).sqrt();
        assert_eq!(e.assign(Some(close.clone()), 15.0), 0);
        // But not when it's as close to someone else.
        let mut f = SpeakerClusters { max_speakers: 5, threshold: 0.7, sums: vec![voice(0), voice(2)], ids: vec![0, 1], next: 2, last: 1, known: 1 };
        let mut between = vec![0.0; 8];
        between[0] = 0.62;
        between[2] = 0.6;
        between[3] = (1.0f32 - 0.62 * 0.62 - 0.6 * 0.6).sqrt();
        assert_ne!(f.assign(Some(between), 15.0), 0);
        // An unsure interjection before anyone spoke doesn't go to the known voice either.
        let mut d = SpeakerClusters { max_speakers: 5, threshold: 0.7, sums: vec![me], ids: vec![0], next: 1, last: 1, known: 1 };
        assert_ne!(d.assign(Some(voice(3)), 0.5), 0);
    }

    #[test]
    fn a_new_meeting_numbers_from_zero() {
        let mut c = SpeakerClusters { max_speakers: 5, threshold: 0.7, sums: vec![], ids: vec![], next: 0, last: 0, known: 0 };
        assert_eq!(c.assign(Some(voice(1)), 0.5), 0);
        assert_eq!(c.assign(Some(voice(1)), 3.0), 0);
        assert_eq!(c.assign(Some(voice(4)), 3.0), 1);
    }
}
