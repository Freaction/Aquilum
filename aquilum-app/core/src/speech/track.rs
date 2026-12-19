use super::draft::Draft;
use super::finals::Finals;
use super::mix::{Lane, RATE};
use super::session::Update;
use std::collections::VecDeque;
use std::ops::Range;

const SECOND: usize = RATE as usize;
pub(super) const SILENCE: f32 = 1e-5;
const FRAME: usize = SECOND / 50;
const QUIETEST: usize = 5;
const NOISE_FACTOR: f32 = 10.0;
const LEAD: usize = SECOND / 2;
const IDLE: usize = SECOND * 2;
const LIMIT: usize = SECOND * 15;
const SHORT: usize = SECOND * 5;
const CALM: usize = SECOND * 3 / 10;
const REACH: usize = SECOND / 2;

pub(super) struct Track {
    draft: Draft,
    audio: Vec<f32>,
    from: usize,
    pub(super) lane: Lane,
    pub(super) heard: bool,
    held: Held,
    pending: VecDeque<String>,
}

#[derive(Default)]
struct Held {
    text: String,
    quiet: Option<(f32, usize, usize)>,
}

impl Held {
    fn close(&mut self, text: &str, cut: usize, power: f32, sure: bool) -> Option<(String, usize)> {
        if !text.is_empty() {
            if !self.text.is_empty() { self.text.push(' '); }
            self.text.push_str(text);
        }
        let mut spot = (power, cut, self.text.len());
        if !sure {
            if cut >= SHORT && self.quiet.is_none_or(|quiet| power <= quiet.0) { self.quiet = Some(spot); }
            if cut < LIMIT { return None; }
            spot = self.quiet.unwrap_or(spot);
        }
        self.quiet = None;
        let rest = self.text.split_off(spot.2);
        Some((std::mem::replace(&mut self.text, rest.trim_start().to_owned()), spot.1))
    }
}

impl Track {
    pub(super) fn new(draft: Draft) -> Track {
        Track { draft, audio: Vec::new(), from: 0, lane: Lane::new(Vec::new()), heard: false, held: Held::default(), pending: VecDeque::new() }
    }

    pub(super) fn fork(&self) -> Track {
        Track::new(self.draft.fork())
    }

    pub(super) fn start(&mut self, lane: Lane) {
        (self.lane, self.heard) = (lane, false);
    }

    pub(super) fn feed(&mut self, samples: &[f32], behind: bool, fine: &mut Option<Finals>, channel: usize, out: &mut Vec<(usize, Update)>) {
        let quiet = samples.iter().all(|sample| sample.abs() < SILENCE);
        self.heard |= !quiet;
        if samples.is_empty() || quiet && self.draft.idle() { return; }
        self.audio.extend_from_slice(samples);
        let (changed, phrases) = self.draft.accept(samples, behind);
        let (idle, last) = (self.draft.idle(), phrases.len().saturating_sub(1));
        for (index, (text, pause)) in phrases.into_iter().enumerate() { self.close(fine, &text, pause, idle && index == last, channel, out); }
        if changed { out.push((channel, Update::Draft(self.shown()))); }
        if idle { self.flush(fine, if self.held.text.is_empty() { IDLE } else { 0 }, channel, out); }
    }

    pub(super) fn finish(&mut self, fine: &mut Option<Finals>, channel: usize, out: &mut Vec<(usize, Update)>) {
        for (text, pause) in self.draft.finish() { self.close(fine, &text, pause, false, channel, out); }
        self.flush(fine, 0, channel, out);
        self.restart();
    }

    fn flush(&mut self, fine: &mut Option<Finals>, keep: usize, channel: usize, out: &mut Vec<(usize, Update)>) {
        self.cut(fine, "", self.audio.len().saturating_sub(keep), 0.0, true, channel, out);
    }

    pub(super) fn discard(&mut self) {
        self.pending.clear();
        self.restart();
    }

    fn restart(&mut self) {
        self.held = Held::default();
        self.audio.clear();
        self.from = 0;
        self.draft.restart();
    }

    fn close(&mut self, fine: &mut Option<Finals>, text: &str, pause: Range<usize>, sure: bool, channel: usize, out: &mut Vec<(usize, Update)>) {
        let local = |at: usize| at.saturating_sub(self.from).min(self.audio.len());
        let (cut, power) = quietest(&self.audio, &(local(pause.start)..local(pause.end)));
        self.cut(fine, text, cut, power, sure, channel, out);
    }

    fn cut(&mut self, fine: &mut Option<Finals>, text: &str, cut: usize, power: f32, sure: bool, channel: usize, out: &mut Vec<(usize, Update)>) {
        let Some((text, cut)) = self.held.close(text, cut, power, sure || fine.is_none()) else { return };
        if !text.is_empty() {
            let phrase = || self.audio[onset(&self.audio[..cut])..cut].to_vec();
            if fine.as_mut().is_some_and(|fine| fine.transcribe(channel, phrase(), text.clone())) {
                self.pending.push_back(text);
            } else {
                out.push((channel, Update::Final(text)));
            }
        }
        self.audio.drain(..cut);
        self.from += cut;
    }

    pub(super) fn settle(&mut self, text: String, channel: usize, out: &mut Vec<(usize, Update)>) {
        self.pending.pop_front();
        out.push((channel, Update::Final(text.trim().to_owned())));
        let shown = self.shown();
        if !shown.is_empty() { out.push((channel, Update::Draft(shown))); }
    }

    fn shown(&self) -> String {
        let open = self.draft.text();
        self.pending.iter().map(String::as_str).chain([self.held.text.as_str(), open.as_str()]).filter(|part| !part.is_empty()).collect::<Vec<_>>().join(" ")
    }
}

fn powers(audio: &[f32]) -> Vec<f32> {
    audio.chunks(FRAME).map(|frame| frame.iter().map(|sample| sample * sample).sum::<f32>() / frame.len() as f32).collect()
}

fn onset(audio: &[f32]) -> usize {
    let power = powers(audio);
    let mut sorted = power.clone();
    sorted.sort_by(f32::total_cmp);
    let floor = sorted.get(QUIETEST.min(sorted.len().saturating_sub(1))).copied().unwrap_or_default();
    let threshold = (floor * NOISE_FACTOR).max(SILENCE * SILENCE);
    power.iter().position(|&power| power > threshold).map_or(0, |first| (first * FRAME).saturating_sub(LEAD))
}

fn quietest(audio: &[f32], pause: &Range<usize>) -> (usize, f32) {
    let from = pause.start.saturating_sub(CALM / 2);
    let power = powers(&audio[from..(pause.end + REACH + CALM / 2).min(audio.len())]);
    let calm = power.windows(CALM / FRAME).map(|frames| frames.iter().sum::<f32>()).enumerate();
    let (cut, power) = calm.min_by(|a, b| a.1.total_cmp(&b.1)).map_or((pause.start + pause.len() / 2, f32::MAX), |(index, power)| (from + index * FRAME + CALM / 2, power));
    (cut.min(audio.len()), power)
}

#[cfg(test)]
#[path = "track_tests.rs"]
mod tests;
