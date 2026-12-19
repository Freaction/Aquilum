use super::draft::Draft;
use super::dtln::Models;
use super::echo::Echo;
use super::engine::{Engine, Resample};
use super::finals::Finals;
use super::mix::{Lane, RATE, TURN};
use super::track::Track;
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
    echo: Option<Echo>,
    models: Option<Models>,
    root: PathBuf,
}

impl Session {
    pub fn open(root: &Path, english: bool) -> Result<Session, String> {
        let engine = Engine::load(root)?;
        let fine = engine.fine(root, RATE as i32).map(Finals::start).transpose()?;
        let draft = Draft::open(root, english).ok_or("draft model is missing")?;
        Ok(Session { engine, tracks: vec![Track::new(draft)], fine, echo: None, models: None, root: root.to_path_buf() })
    }

    pub fn set_terms(&mut self, terms: &[String]) {
        if let Some(fine) = &self.fine { fine.terms(terms); }
    }

    pub fn start(&mut self, lanes: &[Vec<u32>]) -> Result<(), String> {
        let lanes: Option<Vec<Lane>> = lanes.iter().map(|rates| rates.iter().map(|&rate| self.resampler(rate)).collect::<Option<Vec<_>>>().map(Lane::new)).collect();
        let lanes = lanes.ok_or("resampler is unavailable")?;
        while self.tracks.len() < lanes.len() {
            let track = self.tracks[0].fork();
            self.tracks.push(track);
        }
        self.tracks.truncate(lanes.len().max(1));
        for (track, lane) in self.tracks.iter_mut().zip(lanes) { track.start(lane); }
        self.echo = None;
        Ok(())
    }

    pub fn cancel_echo(&mut self, microphone: usize, speakers: usize) {
        let channels = self.tracks.len();
        self.echo = (microphone < channels && speakers < channels && microphone != speakers).then(|| Echo::new(microphone, speakers));
        if self.echo.is_some() && self.models.is_none() { self.models = super::engine::echo(&self.root); }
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

    pub fn pull(&mut self, elapsed: Duration, out: &mut Vec<(usize, Update)>) -> bool {
        for (channel, text) in self.fine.as_mut().map(Finals::ready).unwrap_or_default() {
            self.tracks[channel].settle(text, channel, out);
        }
        let alone = self.tracks.len() == 1;
        let mut pulled: Vec<Vec<f32>> = self.tracks.iter_mut().map(|track| track.lane.pull(elapsed, alone)).collect();
        let length = pulled[0].len();
        if let Some(echo) = &mut self.echo {
            pulled[echo.microphone] = echo.cancel(&pulled[echo.microphone], &pulled[echo.speakers], &mut self.models);
        }
        for from in (0..length).step_by(STEP) {
            for (channel, (track, samples)) in self.tracks.iter_mut().zip(&pulled).enumerate() {
                let part = &samples[from.min(samples.len())..(from + STEP).min(samples.len())];
                track.feed(part, length == TURN || from + STEP < length, &mut self.fine, channel, out);
            }
        }
        length == TURN
    }

    pub fn discard(&mut self) {
        self.echo = None;
        self.tracks.iter_mut().for_each(Track::discard);
        if let Some(fine) = &mut self.fine { fine.discard(); }
    }

    pub fn finish(&mut self, out: &mut Vec<(usize, Update)>) {
        let mut leftover = self.echo.take().map(|echo| (echo.microphone, echo.rest(&mut self.models)));
        for (channel, track) in self.tracks.iter_mut().enumerate() {
            let mut samples = leftover.take_if(|(microphone, _)| *microphone == channel).map(|(_, rest)| rest).unwrap_or_default();
            samples.extend(track.lane.rest());
            track.feed(&samples, true, &mut self.fine, channel, out);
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
