use super::dtln::Models;
use super::finals::Finals;
use super::gain::Gain;
use super::voice::Voice;
use super::engine::{self, Draft, Engine, Resample, LONGEST_PHRASE};
use super::mix::{Lane, RATE};
use std::collections::VecDeque;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::time::Duration;

const FRAME_MS: usize = 30;
const LOOKBACK_SECONDS: f32 = 1.7;
const FORCED_LOOKBACK_SECONDS: f32 = 6.0;
const SILENCE: f32 = 1e-5;
const EDGE_FRAME_MS: usize = 20;
const EDGE_FLOOR_SHARE: usize = 20;
const EDGE_NOISE_FACTOR: f32 = 10.0;
const EDGE_MINIMUM: f32 = 1e-8;
const LEAD_SECONDS: f32 = 0.2;
const TAIL_SECONDS: f32 = 0.3;

#[derive(Debug, PartialEq)]
pub enum Update {
    Draft(String),
    Final(String),
}

pub struct Session {
    engine: Engine,
    tracks: Vec<Track>,
    fine: Option<Finals>,
    voice: Option<Voice>,
    echo: Option<Models>,
    root: PathBuf,
}

struct Track {
    draft: Draft,
    audio: Vec<f32>,
    lane: Lane,
    gain: Gain,
    heard: bool,
    pending: VecDeque<String>,
}

impl Session {
    pub fn open(root: &Path, threads: usize, english: bool) -> Result<Session, String> {
        let (engine, draft, fine) = engine::open(root, RATE as i32, threads, english)?;
        let fine = fine.map(Finals::start).transpose()?;
        Ok(Session { engine, tracks: vec![Track::new(draft)], fine, voice: None, echo: None, root: root.to_path_buf() })
    }

    pub fn set_terms(&mut self, terms: &[String]) {
        if let Some(fine) = &self.fine { fine.terms(terms); }
    }

    /// `lanes` — частоты устройств каждой дорожки: у «звука компьютера» их может быть несколько.
    pub fn start(&mut self, lanes: &[Vec<u32>]) -> Result<(), String> {
        let lanes: Option<Vec<Lane>> = lanes.iter().map(|rates| rates.iter().map(|&rate| self.resampler(rate)).collect::<Option<Vec<_>>>().map(Lane::new)).collect();
        let lanes = lanes.ok_or("resampler is unavailable")?;
        while self.tracks.len() < lanes.len() {
            let draft = self.tracks[0].draft.fork().ok_or("could not create an audio stream")?;
            self.tracks.push(Track::new(draft));
        }
        self.tracks.truncate(lanes.len().max(1));
        for (track, lane) in self.tracks.iter_mut().zip(lanes) { (track.lane, track.gain, track.heard) = (lane, Gain::new(), false); }
        self.voice = None;
        Ok(())
    }

    pub fn process_microphone(&mut self, microphone: usize, reference: Option<usize>) {
        let channels = self.tracks.len();
        let reference = reference.filter(|&reference| reference < channels && reference != microphone);
        if reference.is_some() && self.echo.is_none() { self.echo = engine::echo(&self.root); }
        self.voice = (microphone < channels).then(|| Voice::new(microphone, reference));
    }

    pub fn retune(&mut self, channel: usize, feed: usize, rate: u32) -> Result<(), String> {
        let resample = self.resampler(rate).ok_or("resampler is unavailable")?;
        if let Some(track) = self.tracks.get_mut(channel) { track.lane.retune(feed, resample); }
        Ok(())
    }

    fn resampler(&self, rate: u32) -> Option<Option<Resample>> {
        if rate == RATE { Some(None) } else { self.engine.resample(rate, RATE).map(Some) }
    }

    pub fn heard(&self, channel: usize) -> bool {
        self.tracks.get(channel).is_some_and(|track| track.heard)
    }

    pub fn push(&mut self, channel: usize, feed: usize, samples: &[f32]) {
        if let Some(track) = self.tracks.get_mut(channel) { track.lane.push(feed, samples); }
    }

    pub fn pull(&mut self, elapsed: Duration, out: &mut Vec<(usize, Update)>) {
        for (channel, text) in self.fine.as_mut().map(Finals::ready).unwrap_or_default() {
            self.tracks[channel].settle(text, channel, out);
        }
        let mut pulled: Vec<Vec<f32>> = self.tracks.iter_mut().map(|track| track.lane.pull(elapsed)).collect();
        if let Some(voice) = &mut self.voice {
            let played = voice.reference().map_or(&[][..], |reference| &pulled[reference]);
            pulled[voice.microphone] = voice.process(self.echo.as_mut(), &pulled[voice.microphone], played);
        }
        for (channel, (track, mut samples)) in self.tracks.iter_mut().zip(pulled).enumerate() {
            track.gain.level(&mut samples);
            track.feed(&samples, &mut self.fine, channel, out);
        }
    }

    pub fn finish(&mut self, out: &mut Vec<(usize, Update)>) {
        let mut leftover = self.voice.take().map(|mut voice| (voice.microphone, voice.rest()));
        for (channel, track) in self.tracks.iter_mut().enumerate() {
            let mut samples = leftover.take_if(|(microphone, _)| *microphone == channel).map(|(_, rest)| rest).unwrap_or_default();
            samples.extend(track.lane.rest());
            track.gain.level(&mut samples);
            track.feed(&samples, &mut self.fine, channel, out);
            track.draft.finish();
            track.close(&mut self.fine, track.audio.len(), channel, out);
            track.draft.restart();
        }
        for (channel, text) in self.fine.as_mut().map(Finals::rest).unwrap_or_default() {
            self.tracks[channel].settle(text, channel, out);
        }
    }
}

impl Track {
    fn new(draft: Draft) -> Track {
        Track { draft, audio: Vec::new(), lane: Lane::new(Vec::new()), gain: Gain::new(), heard: false, pending: VecDeque::new() }
    }

    fn feed(&mut self, samples: &[f32], fine: &mut Option<Finals>, channel: usize, out: &mut Vec<(usize, Update)>) {
        let quiet = samples.iter().all(|sample| sample.abs() < SILENCE);
        self.heard |= !quiet;
        if samples.is_empty() || quiet && self.draft.text().is_empty() { return; }
        self.audio.extend_from_slice(samples);
        if self.draft.accept(samples) { out.push((channel, Update::Draft(self.shown()))); }
        if self.draft.endpoint() {
            let forced = self.audio.len() as f32 >= LONGEST_PHRASE * RATE as f32;
            let cut = quietest(&self.audio, RATE as usize, if forced { FORCED_LOOKBACK_SECONDS } else { LOOKBACK_SECONDS });
            self.close(fine, cut, channel, out);
            self.draft.reset();
        }
    }

    fn close(&mut self, fine: &mut Option<Finals>, cut: usize, channel: usize, out: &mut Vec<(usize, Update)>) {
        let heard = self.draft.text().trim();
        if !heard.is_empty() {
            let phrase = &self.audio[voiced(&self.audio[..cut], RATE as usize)];
            if fine.as_mut().is_some_and(|fine| fine.transcribe(channel, phrase.to_vec())) {
                self.pending.push_back(heard.to_owned());
            } else {
                out.push((channel, Update::Final(polish(heard))));
            }
        }
        self.audio.drain(..cut);
    }

    fn settle(&mut self, text: String, channel: usize, out: &mut Vec<(usize, Update)>) {
        self.pending.pop_front();
        out.push((channel, Update::Final(text.trim().to_owned())));
        let shown = self.shown();
        if !shown.is_empty() { out.push((channel, Update::Draft(shown))); }
    }

    fn shown(&self) -> String {
        self.pending.iter().map(String::as_str).chain([self.draft.text()]).filter(|text| !text.trim().is_empty()).collect::<Vec<_>>().join(" ")
    }
}

fn quietest(audio: &[f32], rate: usize, lookback: f32) -> usize {
    let frame = (rate * FRAME_MS / 1000).max(1);
    let end = audio.len();
    let start = end.saturating_sub((rate as f32 * lookback) as usize);
    let energy = |at: usize| audio[at..at + frame].iter().map(|sample| sample * sample).sum::<f32>();
    (start..end.saturating_sub(frame)).step_by(frame / 2 + 1).min_by(|a, b| energy(*a).total_cmp(&energy(*b))).map_or(end, |at| at + frame / 2)
}

fn voiced(audio: &[f32], rate: usize) -> Range<usize> {
    let frame = (rate * EDGE_FRAME_MS / 1000).max(1);
    let power: Vec<f32> = audio.chunks(frame).map(|chunk| chunk.iter().map(|sample| sample * sample).sum::<f32>() / chunk.len() as f32).collect();
    let mut sorted = power.clone();
    sorted.sort_by(f32::total_cmp);
    let floor = sorted.get(sorted.len() / EDGE_FLOOR_SHARE).copied().unwrap_or_default();
    let threshold = (floor * EDGE_NOISE_FACTOR).max(EDGE_MINIMUM);
    let (Some(first), Some(last)) = (power.iter().position(|&p| p > threshold), power.iter().rposition(|&p| p > threshold)) else {
        return 0..audio.len();
    };
    let lead = (rate as f32 * LEAD_SECONDS) as usize;
    let tail = (rate as f32 * TAIL_SECONDS) as usize;
    (first * frame).saturating_sub(lead)..((last + 1) * frame + tail).min(audio.len())
}

fn polish(heard: &str) -> String {
    let normalized = if heard.chars().any(char::is_alphabetic) && !heard.chars().any(char::is_lowercase) { heard.to_lowercase() } else { heard.to_owned() };
    let mut chars = normalized.chars();
    let mut text: String = chars.next().into_iter().flat_map(char::to_uppercase).chain(chars).collect();
    if text.chars().last().is_some_and(char::is_alphanumeric) {
        text.push('.');
    }
    text
}

#[cfg(test)]
#[path = "session_tests.rs"]
mod tests;
