use super::dtln::Models;
use super::engine::{self, Engine, Resample};
use super::finals::Finals;
use super::mix::{Lane, RATE};
use super::track::Track;
use super::voice::Voice;
use std::path::{Path, PathBuf};
use std::time::Duration;

const STEP: usize = RATE as usize / 10;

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

impl Session {
    pub fn open(root: &Path, threads: usize, english: bool) -> Result<Session, String> {
        let engine = Engine::load(root)?;
        let fine = engine.fine(root, RATE as i32, threads).map(Finals::start).transpose()?;
        let draft = engine.draft(root, RATE as i32, english).ok_or("draft model is missing")?;
        if fine.as_ref().is_some_and(|fine| !fine.opened()) { return Err("could not open the accurate model".into()); }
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
            let track = self.tracks[0].fork().ok_or("could not create an audio stream")?;
            self.tracks.push(track);
        }
        self.tracks.truncate(lanes.len().max(1));
        for (track, lane) in self.tracks.iter_mut().zip(lanes) { track.start(lane); }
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
        let pulled: Vec<Vec<f32>> = self.tracks.iter_mut().map(|track| track.lane.pull(elapsed)).collect();
        // По 100 мс, как с устройства: звук, накопленный за загрузку моделей, проходит эхоподавление и черновик так же, как живой.
        for from in (0..pulled[0].len()).step_by(STEP) {
            let mut parts: Vec<Vec<f32>> = pulled.iter().map(|samples| samples[from.min(samples.len())..(from + STEP).min(samples.len())].to_vec()).collect();
            if let Some(voice) = &mut self.voice {
                let played = voice.reference().map_or(&[][..], |reference| &parts[reference]);
                parts[voice.microphone] = voice.process(self.echo.as_mut(), &parts[voice.microphone], played);
            }
            for (channel, (track, samples)) in self.tracks.iter_mut().zip(parts).enumerate() {
                track.feed(&samples, &mut self.fine, channel, out);
            }
        }
    }

    pub fn discard(&mut self) {
        self.voice = None;
        self.tracks.iter_mut().for_each(Track::discard);
        if let Some(fine) = &mut self.fine { fine.discard(); }
    }

    pub fn finish(&mut self, out: &mut Vec<(usize, Update)>) {
        let mut leftover = self.voice.take().map(|mut voice| (voice.microphone, voice.rest()));
        for (channel, track) in self.tracks.iter_mut().enumerate() {
            let mut samples = leftover.take_if(|(microphone, _)| *microphone == channel).map(|(_, rest)| rest).unwrap_or_default();
            samples.extend(track.lane.rest());
            track.feed(&samples, &mut self.fine, channel, out);
            track.finish(&mut self.fine, channel, out);
        }
        for (channel, text) in self.fine.as_mut().map(Finals::rest).unwrap_or_default() {
            self.tracks[channel].settle(text, channel, out);
        }
    }
}

#[cfg(test)]
#[path = "session_tests.rs"]
mod tests;
