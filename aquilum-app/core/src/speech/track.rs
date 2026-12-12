use super::draft::Draft;
use super::finals::Finals;
use super::gain::Gain;
use super::mix::{Lane, RATE};
use super::session::Update;
use std::collections::VecDeque;

const SECOND: usize = RATE as usize;
const SILENCE: f32 = 1e-5;
const FRAME: usize = SECOND / 50;
const QUIETEST: usize = 5;
const NOISE_FACTOR: f32 = 10.0;
const LEAD: usize = SECOND / 2;
const IDLE: usize = SECOND * 2;

pub(super) struct Track {
    draft: Draft,
    audio: Vec<f32>,
    from: usize,
    pub(super) lane: Lane,
    gain: Gain,
    pub(super) heard: bool,
    pending: VecDeque<String>,
}

impl Track {
    pub(super) fn new(draft: Draft) -> Track {
        Track { draft, audio: Vec::new(), from: 0, lane: Lane::new(Vec::new()), gain: Gain::new(), heard: false, pending: VecDeque::new() }
    }

    pub(super) fn fork(&self) -> Track {
        Track::new(self.draft.fork())
    }

    pub(super) fn start(&mut self, lane: Lane) {
        (self.lane, self.gain, self.heard) = (lane, Gain::new(), false);
    }

    pub(super) fn feed(&mut self, samples: &[f32], fine: &mut Option<Finals>, channel: usize, out: &mut Vec<(usize, Update)>) {
        let mut loud = samples.to_vec();
        self.gain.level(&mut loud);
        let quiet = loud.iter().all(|sample| sample.abs() < SILENCE);
        self.heard |= !quiet;
        if samples.is_empty() || quiet && self.draft.idle() { return; }
        self.audio.extend_from_slice(samples);
        let (changed, phrases) = self.draft.accept(&loud);
        for (text, cut) in phrases { self.close(fine, text, cut, channel, out); }
        if changed { out.push((channel, Update::Draft(self.shown()))); }
        if self.draft.idle() { self.close(fine, String::new(), (self.from + self.audio.len()).saturating_sub(IDLE), channel, out); }
    }

    pub(super) fn finish(&mut self, fine: &mut Option<Finals>, channel: usize, out: &mut Vec<(usize, Update)>) {
        for (text, cut) in self.draft.finish() { self.close(fine, text, cut, channel, out); }
        self.restart();
    }

    pub(super) fn discard(&mut self) {
        self.pending.clear();
        self.restart();
    }

    fn restart(&mut self) {
        self.audio.clear();
        self.from = 0;
        self.draft.restart();
    }

    fn close(&mut self, fine: &mut Option<Finals>, text: String, cut: usize, channel: usize, out: &mut Vec<(usize, Update)>) {
        let cut = cut.saturating_sub(self.from).min(self.audio.len());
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
        self.pending.iter().map(String::as_str).chain([open.as_str()]).filter(|part| !part.is_empty()).collect::<Vec<_>>().join(" ")
    }
}

/// Мощность кадров по 20 мс и порог речи: вдесятеро выше пятого по тишине кадра.
fn loudness(audio: &[f32]) -> (Vec<f32>, f32) {
    let power: Vec<f32> = audio.chunks(FRAME).map(|frame| frame.iter().map(|sample| sample * sample).sum::<f32>() / frame.len() as f32).collect();
    let mut sorted = power.clone();
    sorted.sort_by(f32::total_cmp);
    let floor = sorted.get(QUIETEST.min(sorted.len().saturating_sub(1))).copied().unwrap_or_default();
    (power, (floor * NOISE_FACTOR).max(SILENCE * SILENCE))
}

/// С какого места кусок нужен точной модели: за полсекунды до первой речи. Конец не обрезается —
/// разрез и так стоит в середине паузы, а последние слабые слоги бывают тише порога.
fn onset(audio: &[f32]) -> usize {
    let (power, threshold) = loudness(audio);
    power.iter().position(|&power| power > threshold).map_or(0, |first| (first * FRAME).saturating_sub(LEAD))
}

#[cfg(test)]
#[path = "track_tests.rs"]
mod tests;
