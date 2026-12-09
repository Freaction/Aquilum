use super::capture::{self, Capture, Chosen, Feed, Signal, Source};
use crate::i18n::{t, t_with};
use crate::ui::dictation::LOUDEST;
use aquilum_core::speech::Session;
use cpal::DeviceId;
use cpal::traits::DeviceTrait;
use std::sync::mpsc::Sender;
use std::time::Instant;

const FLOOR_DB: f32 = -60.0;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Level {
    pub source: Source,
    pub value: u8,
    pub lost: bool,
    pub devices: Vec<String>,
}

/// Подмена выбранного устройства: показать текст или убрать его, когда устройство вернулось.
#[derive(Debug, PartialEq)]
pub enum Notice {
    Show(String),
    Hide(String),
}

/// Открытые устройства по дорожкам. У «звука компьютера» на Windows — все выходы сразу.
pub(super) struct Live<'a> {
    pub(super) sources: &'a [Source],
    chosen: Chosen,
    signals: Sender<Signal>,
    lanes: Vec<Vec<Option<Capture>>>,
    peaks: Vec<f32>,
    refused: Vec<DeviceId>,
    told: String,
    /// Начало часов дорожек: звук идёт с этого момента, даже если модели ещё грузятся.
    pub(super) started: Instant,
}

impl<'a> Live<'a> {
    pub(super) fn open(sources: &'a [Source], chosen: Chosen, signals: Sender<Signal>) -> Result<Live<'a>, String> {
        let lanes = sources.iter().map(|_| Vec::new()).collect();
        let mut live = Live { sources, chosen, signals, lanes, peaks: vec![0.0; sources.len()], refused: Vec::new(), told: String::new(), started: Instant::now() };
        for (lane, &source) in sources.iter().enumerate() {
            let (_, failure) = live.sync(lane, source);
            if live.lanes[lane].is_empty() {
                return Err(format!("{}: {}", source.label(), failure.unwrap_or_else(|| t(if source == Source::System && cfg!(target_os = "linux") { "dictation.noMonitor" } else { "dictation.noDevice" }))));
            }
        }
        live.started = Instant::now();
        Ok(live)
    }

    pub(super) fn rates(&self) -> Vec<Vec<u32>> {
        self.lanes.iter().map(|feeds| feeds.iter().map(|capture| capture.as_ref().map_or(16_000, |capture| capture.rate)).collect()).collect()
    }

    pub(super) fn hear(&mut self, signal: &Signal) {
        if let Signal::Sound(feed, samples) = signal {
            self.peaks[feed.lane] = samples.iter().fold(self.peaks[feed.lane], |peak, sample| peak.max(sample.abs()));
        }
    }

    pub(super) fn feed(&mut self, signal: Signal, session: &mut Session) -> bool {
        match signal {
            Signal::Sound(feed, samples) => {
                session.push(feed.lane, feed.index, &samples);
                false
            }
            Signal::Broken(feed) => {
                if let Some(slot) = self.lanes[feed.lane].get_mut(feed.index) { *slot = None; }
                true
            }
        }
    }

    /// Раз в секунду и после сбоя: подхватывает подключённые устройства, отпускает пропавшие.
    pub(super) fn follow(&mut self, session: &mut Session) {
        let sources = self.sources;
        for (lane, &source) in sources.iter().enumerate() {
            for (index, rate) in self.sync(lane, source).0 {
                if let Err(error) = session.retune(lane, index, rate) {
                    report!("{}: {error}", source.label());
                    self.lanes[lane][index] = None;
                }
            }
        }
    }

    fn sync(&mut self, lane: usize, source: Source) -> (Vec<(usize, u32)>, Option<String>) {
        let devices = capture::devices(source, self.chosen.of(source));
        let ids: Vec<Option<DeviceId>> = devices.iter().map(|device| device.id().ok()).collect();
        let present = |id: &DeviceId| ids.iter().flatten().any(|known| known == id);
        let feeds = &mut self.lanes[lane];
        for slot in feeds.iter_mut() {
            if let Some(capture) = slot.take_if(|capture| !present(&capture.device)) {
                report!("диктовка: {} — отключено «{}»", source.label(), capture.name);
            }
        }
        self.refused.retain(present);
        let (mut opened, mut failure) = (Vec::new(), None);
        for (device, id) in devices.iter().zip(ids.iter()) {
            let Some(id) = id else { continue };
            if feeds.iter().flatten().any(|capture| capture.device == *id) {
                continue;
            }
            let index = feeds.iter().position(Option::is_none).unwrap_or(feeds.len());
            match capture::open(device, source, Feed { lane, index }, self.signals.clone()) {
                Ok(capture) => {
                    report!("диктовка: {} — слушаю «{}»", source.label(), capture.name);
                    opened.push((index, capture.rate));
                    if index == feeds.len() { feeds.push(None); }
                    feeds[index] = Some(capture);
                }
                Err(error) => {
                    if !self.refused.contains(id) {
                        report!("диктовка: {} — не открыто: {error}", source.label());
                        self.refused.push(id.clone());
                    }
                    failure = Some(error);
                }
            }
        }
        (opened, failure)
    }

    /// В настройках выбрали другой микрофон или выход — `follow` переключится на них.
    pub(super) fn choose(&mut self, chosen: Chosen) {
        self.chosen = chosen;
    }

    /// Выбранное в настройках устройство пропало и запись идёт с замены: сказать один раз, а когда оно вернётся — убрать.
    pub(super) fn notice(&mut self) -> Option<Notice> {
        let text = self.sources.iter().zip(&self.lanes).filter(|&(&source, _)| capture::missing(self.chosen.of(source))).map(|(&source, feeds)| match source {
            Source::Microphone => {
                let using = feeds.iter().flatten().next().map_or_else(|| t("dictation.noDevice"), |capture| capture.name.clone());
                t_with("dictation.microphoneFallback", &[("name", &using)])
            }
            Source::System => t("dictation.playbackFallback"),
        }).collect::<Vec<_>>().join(" ");
        let before = std::mem::replace(&mut self.told, text.clone());
        match (before == text, text.is_empty()) {
            (true, _) => None,
            (false, false) => Some(Notice::Show(text)),
            (false, true) => Some(Notice::Hide(before)),
        }
    }

    /// Диктовка кончилась: уведомление о подмене устройства больше не к месту.
    pub(super) fn forget(&mut self) -> Option<Notice> {
        let told = std::mem::take(&mut self.told);
        (!told.is_empty()).then_some(Notice::Hide(told))
    }

    pub(super) fn levels(&mut self) -> Vec<Level> {
        self.sources.iter().zip(&mut self.peaks).zip(&self.lanes).map(|((&source, peak), feeds)| {
            let devices: Vec<String> = feeds.iter().flatten().map(|capture| capture.name.clone()).collect();
            let lost = devices.is_empty();
            Level { source, value: if lost { 0 } else { step(std::mem::take(peak)) }, lost, devices }
        }).collect()
    }
}

fn step(peak: f32) -> u8 {
    let db = 20.0 * peak.max(1e-6).log10();
    ((db - FLOOR_DB) / -FLOOR_DB * f32::from(LOUDEST)).round().clamp(0.0, f32::from(LOUDEST)) as u8
}

#[cfg(test)]
mod tests {
    #[test]
    fn levels_span_sixty_decibels() {
        assert_eq!(super::step(0.0), 0);
        assert_eq!(super::step(0.001), 0);
        assert_eq!(super::step(0.03), super::LOUDEST / 2);
        assert_eq!(super::step(1.0), super::LOUDEST);
    }
}
