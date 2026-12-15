use super::mix::RATE;
use sonora::config::EchoCanceller;
use sonora::{AudioProcessing, Config, StreamConfig};

const FRAME: usize = RATE as usize / 100;

pub(super) struct Echo {
    pub(super) microphone: usize,
    pub(super) speakers: usize,
    apm: AudioProcessing,
    heard: Vec<f32>,
    played: Vec<f32>,
}

impl Echo {
    pub(super) fn new(microphone: usize, speakers: usize) -> Echo {
        let stream = StreamConfig::new(RATE, 1);
        let config = Config { echo_canceller: Some(EchoCanceller::default()), ..Config::default() };
        let apm = AudioProcessing::builder().config(config).capture_config(stream).render_config(stream).build();
        Echo { microphone, speakers, apm, heard: Vec::new(), played: Vec::new() }
    }

    pub(super) fn cancel(&mut self, heard: &[f32], played: &[f32]) -> Vec<f32> {
        self.heard.extend_from_slice(heard);
        self.played.extend_from_slice(played);
        let whole = self.heard.len().min(self.played.len()) / FRAME * FRAME;
        let mut clean = vec![0.0; whole];
        let mut rendered = [0.0; FRAME];
        for (heard, (played, clean)) in self.heard.chunks_exact(FRAME).zip(self.played.chunks_exact(FRAME).zip(clean.chunks_exact_mut(FRAME))) {
            let _ = self.apm.process_render_f32(&[played], &mut [&mut rendered]);
            if self.apm.process_capture_f32(&[heard], &mut [clean]).is_err() { clean.copy_from_slice(heard); }
        }
        self.heard.drain(..whole);
        self.played.drain(..whole);
        clean
    }

    pub(super) fn rest(self) -> Vec<f32> {
        self.heard
    }
}

#[cfg(test)]
#[path = "echo_tests.rs"]
mod tests;
