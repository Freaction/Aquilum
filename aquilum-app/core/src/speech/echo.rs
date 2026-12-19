use super::dtln::{Dtln, Models, BLOCK, SHIFT};
use super::mix::RATE;
use sonora::config::EchoCanceller;
use sonora::{AudioProcessing, Config, StreamConfig};

const FRAME: usize = RATE as usize / 100;
const UNIT: usize = FRAME * 4;

pub(super) struct Echo {
    pub(super) microphone: usize,
    pub(super) speakers: usize,
    apm: AudioProcessing,
    dtln: Dtln,
    heard: Vec<f32>,
    played: Vec<f32>,
}

impl Echo {
    pub(super) fn new(microphone: usize, speakers: usize) -> Echo {
        let stream = StreamConfig::new(RATE, 1);
        let config = Config { echo_canceller: Some(EchoCanceller::default()), ..Config::default() };
        let apm = AudioProcessing::builder().config(config).capture_config(stream).render_config(stream).build();
        Echo { microphone, speakers, apm, dtln: Dtln::new(), heard: Vec::new(), played: Vec::new() }
    }

    pub(super) fn cancel(&mut self, heard: &[f32], played: &[f32], models: &mut Option<Models>) -> Vec<f32> {
        self.heard.extend_from_slice(heard);
        self.played.extend_from_slice(played);
        let whole = self.heard.len().min(self.played.len()) / UNIT * UNIT;
        let mut clean = self.heard[..whole].to_vec();
        if models.is_some() {
            refine(&mut self.dtln, &mut clean, &self.played[..whole], models);
        } else {
            let mut rendered = [0.0; FRAME];
            for (heard, (played, clean)) in self.heard.chunks_exact(FRAME).zip(self.played.chunks_exact(FRAME).zip(clean.chunks_exact_mut(FRAME))) {
                let _ = self.apm.process_render_f32(&[played], &mut [&mut rendered]);
                if self.apm.process_capture_f32(&[heard], &mut [clean]).is_err() { clean.copy_from_slice(heard); }
            }
        }
        self.heard.drain(..whole);
        self.played.drain(..whole);
        clean
    }

    pub(super) fn rest(mut self, models: &mut Option<Models>) -> Vec<f32> {
        let mut tail = if models.is_some() { vec![0.0; BLOCK - SHIFT] } else { Vec::new() };
        let silence = vec![0.0; tail.len()];
        refine(&mut self.dtln, &mut tail, &silence, models);
        tail.extend(self.heard);
        tail
    }
}

fn refine(dtln: &mut Dtln, clean: &mut [f32], played: &[f32], models: &mut Option<Models>) {
    let Some(loaded) = models.as_mut() else { return };
    let failed = clean.chunks_exact_mut(SHIFT).zip(played.chunks_exact(SHIFT)).any(|(chunk, played)| {
        let heard = chunk.to_vec();
        dtln.process(loaded, &heard, played, chunk).is_none()
    });
    if failed { *models = None; }
}

#[cfg(test)]
#[path = "echo_tests.rs"]
mod tests;
