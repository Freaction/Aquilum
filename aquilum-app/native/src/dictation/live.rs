use super::capture::{self, Capture, Signal, Source};
use crate::ui::widgets::SEGMENTS;
use aquilum_core::speech::Session;
use std::sync::mpsc::Sender;

const FLOOR_DB: f32 = -60.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Level {
    pub source: Source,
    pub value: u8,
    pub lost: bool,
}

pub(super) struct Live<'a> {
    pub(super) sources: &'a [Source],
    microphone: &'a str,
    signals: Sender<Signal>,
    captures: Vec<Option<Capture>>,
    peaks: Vec<f32>,
}

impl<'a> Live<'a> {
    pub(super) fn open(sources: &'a [Source], microphone: &'a str, signals: Sender<Signal>) -> Result<Live<'a>, String> {
        let captures = sources.iter().enumerate().map(|(lane, &source)| {
            capture::open(source, microphone, lane, signals.clone()).map(Some).map_err(|error| format!("{}: {error}", source.label()))
        }).collect::<Result<Vec<_>, _>>()?;
        Ok(Live { sources, microphone, signals, captures, peaks: vec![0.0; sources.len()] })
    }

    pub(super) fn rates(&self) -> Vec<u32> {
        self.captures.iter().map(|capture| capture.as_ref().map_or(16_000, |capture| capture.rate)).collect()
    }

    pub(super) fn take(&mut self, signal: Signal, session: &mut Session) -> bool {
        match signal {
            Signal::Sound(lane, samples) => {
                self.peaks[lane] = samples.iter().fold(self.peaks[lane], |peak, sample| peak.max(sample.abs()));
                session.push(lane, &samples);
                false
            }
            Signal::Broken(lane) => {
                self.captures[lane] = None;
                true
            }
        }
    }

    pub(super) fn follow(&mut self, session: &mut Session) {
        for (lane, &source) in self.sources.iter().enumerate() {
            let Some(wanted) = capture::wanted(source, self.microphone) else { continue };
            if self.captures[lane].as_ref().is_some_and(|capture| capture.device == wanted) {
                continue;
            }
            self.captures[lane] = None;
            match capture::open(source, self.microphone, lane, self.signals.clone()) {
                Ok(capture) if session.retune(lane, capture.rate).is_ok() => self.captures[lane] = Some(capture),
                Ok(_) => {}
                Err(error) => report!("{} не переоткрыт: {error}", source.label()),
            }
        }
    }

    pub(super) fn levels(&mut self) -> Vec<Level> {
        self.sources.iter().zip(&mut self.peaks).zip(&self.captures).map(|((&source, peak), capture)| Level {
            source,
            value: if capture.is_some() { step(std::mem::take(peak)) } else { 0 },
            lost: capture.is_none(),
        }).collect()
    }
}

fn step(peak: f32) -> u8 {
    let db = 20.0 * peak.max(1e-6).log10();
    ((db - FLOOR_DB) / -FLOOR_DB * f32::from(SEGMENTS)).round().clamp(0.0, f32::from(SEGMENTS)) as u8
}

#[cfg(test)]
mod tests {
    #[test]
    fn levels_span_sixty_decibels() {
        assert_eq!(super::step(0.0), 0);
        assert_eq!(super::step(0.001), 0);
        assert_eq!(super::step(0.03), 3);
        assert_eq!(super::step(1.0), super::SEGMENTS);
    }
}
