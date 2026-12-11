use super::engine::{Draft, LONGEST_PHRASE};
use super::finals::Finals;
use super::gain::Gain;
use super::mix::{Lane, RATE};
use super::session::Update;
use std::collections::VecDeque;
use std::ops::Range;

const SECOND: usize = RATE as usize;
const LONGEST: usize = (LONGEST_PHRASE * RATE as f32) as usize;
const LOOKBACK: usize = SECOND * 17 / 10;
const FORCED_LOOKBACK: usize = SECOND * 6;
const LONG_PAUSE: usize = SECOND / 2;
const PATIENCE: usize = SECOND * 5 / 2;
const SILENCE: f32 = 1e-5;
const FRAME: usize = SECOND / 50;
const QUIETEST: usize = 5;
const NOISE_FACTOR: f32 = 10.0;
const LEAD: usize = SECOND / 2;

/// Дорожка одного источника. `audio` — звук с прошлого разреза без усиления: точной модели громкость не важна,
/// а разгон усиления портит ей первые слова; усиленный звук слышит только черновик.
pub(super) struct Track {
    draft: Draft,
    audio: Vec<f32>,
    pub(super) lane: Lane,
    gain: Gain,
    pub(super) heard: bool,
    pending: VecDeque<String>,
    /// Слова черновика, чей звук остался в `audio` после разреза посреди речи.
    carry: String,
}

impl Track {
    pub(super) fn new(draft: Draft) -> Track {
        Track { draft, audio: Vec::new(), lane: Lane::new(Vec::new()), gain: Gain::new(), heard: false, pending: VecDeque::new(), carry: String::new() }
    }

    pub(super) fn fork(&self) -> Option<Track> {
        self.draft.fork().map(Track::new)
    }

    pub(super) fn start(&mut self, lane: Lane) {
        (self.lane, self.gain, self.heard) = (lane, Gain::new(), false);
    }

    pub(super) fn feed(&mut self, samples: &[f32], fine: &mut Option<Finals>, channel: usize, out: &mut Vec<(usize, Update)>) {
        let mut loud = samples.to_vec();
        self.gain.level(&mut loud);
        let quiet = loud.iter().all(|sample| sample.abs() < SILENCE);
        self.heard |= !quiet;
        if samples.is_empty() || quiet && self.draft.text().is_empty() && self.carry.is_empty() { return; }
        self.audio.extend_from_slice(samples);
        if self.draft.accept(&loud) { out.push((channel, Update::Draft(self.shown()))); }
        if self.audio.len() >= LONGEST || self.draft.endpoint() { self.part(fine, channel, out); }
    }

    /// Отдаёт точной модели звук до разреза; слова черновика после разреза остаются в `carry` вместе со своим звуком.
    fn part(&mut self, fine: &mut Option<Finals>, channel: usize, out: &mut Vec<(usize, Update)>) {
        let Some(at) = cut(&self.audio, self.draft.since()) else { return };
        let (head, tail) = self.draft.split(self.audio.len() - at);
        let (heard, tail) = (joined([self.carry.as_str(), head]), tail.trim().to_owned());
        self.close(fine, at, heard, channel, out);
        self.carry = tail;
        self.draft.reset();
        if !self.carry.is_empty() { out.push((channel, Update::Draft(self.shown()))); }
    }

    pub(super) fn finish(&mut self, fine: &mut Option<Finals>, channel: usize, out: &mut Vec<(usize, Update)>) {
        self.draft.finish();
        let heard = joined([self.carry.as_str(), self.draft.text()]);
        self.close(fine, self.audio.len(), heard, channel, out);
        self.carry.clear();
        self.draft.restart();
    }

    pub(super) fn discard(&mut self) {
        self.audio.clear();
        self.pending.clear();
        self.carry.clear();
        self.draft.restart();
    }

    fn close(&mut self, fine: &mut Option<Finals>, cut: usize, heard: String, channel: usize, out: &mut Vec<(usize, Update)>) {
        if !heard.is_empty() {
            let phrase = || self.audio[onset(&self.audio[..cut])..cut].to_vec();
            if fine.as_mut().is_some_and(|fine| fine.transcribe(channel, phrase())) {
                self.pending.push_back(heard);
            } else {
                out.push((channel, Update::Final(polish(&heard))));
            }
        }
        self.audio.drain(..cut);
    }

    pub(super) fn settle(&mut self, text: String, channel: usize, out: &mut Vec<(usize, Update)>) {
        self.pending.pop_front();
        out.push((channel, Update::Final(text.trim().to_owned())));
        let shown = self.shown();
        if !shown.is_empty() { out.push((channel, Update::Draft(shown))); }
    }

    fn shown(&self) -> String {
        joined(self.pending.iter().map(String::as_str).chain([self.carry.as_str(), self.draft.text()]))
    }
}

fn joined<'a>(parts: impl IntoIterator<Item = &'a str>) -> String {
    parts.into_iter().map(str::trim).filter(|part| !part.is_empty()).collect::<Vec<_>>().join(" ")
}

/// Где резать звук, накопленный с прошлого разреза; `since` — сколько его принято после последнего слова черновика.
/// Режется середина самой длинной паузы после этого слова. Пока слова свежие или их ещё нет, без настоящей паузы
/// не режется и не выбрасывается ничего: черновик мог не расслышать начало фразы. Звук длиннее предела режется
/// в самой длинной паузе последних секунд.
fn cut(audio: &[f32], since: Option<usize>) -> Option<usize> {
    let full = audio.len() >= LONGEST;
    let from = audio.len().saturating_sub(if full { FORCED_LOOKBACK } else { since.unwrap_or(LOOKBACK) });
    let pause = pause(&audio[from..]);
    (full || pause.len() >= LONG_PAUSE || since.is_some_and(|since| since >= PATIENCE)).then(|| from + (pause.start + pause.end) / 2)
}

/// Мощность кадров по 20 мс и порог речи: вдесятеро выше пятого по тишине кадра.
fn loudness(audio: &[f32]) -> (Vec<f32>, f32) {
    let power: Vec<f32> = audio.chunks(FRAME).map(|frame| frame.iter().map(|sample| sample * sample).sum::<f32>() / frame.len() as f32).collect();
    let mut sorted = power.clone();
    sorted.sort_by(f32::total_cmp);
    let floor = sorted.get(QUIETEST.min(sorted.len().saturating_sub(1))).copied().unwrap_or_default();
    (power, (floor * NOISE_FACTOR).max(SILENCE * SILENCE))
}

/// Самая длинная пауза в звуке, из равных — поздняя.
fn pause(audio: &[f32]) -> Range<usize> {
    let (power, threshold) = loudness(audio);
    let (mut longest, mut start) = (0..0, 0);
    for at in 0..=power.len() {
        if power.get(at).is_some_and(|&power| power <= threshold) { continue; }
        if at - start >= longest.len() { longest = start..at; }
        start = at + 1;
    }
    longest.start * FRAME..(longest.end * FRAME).min(audio.len())
}

/// С какого места кусок нужен точной модели: за полсекунды до первой речи. Конец не обрезается —
/// разрез и так стоит в середине паузы, а последние слабые слоги бывают тише порога.
fn onset(audio: &[f32]) -> usize {
    let (power, threshold) = loudness(audio);
    power.iter().position(|&power| power > threshold).map_or(0, |first| (first * FRAME).saturating_sub(LEAD))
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
#[path = "track_tests.rs"]
mod tests;
