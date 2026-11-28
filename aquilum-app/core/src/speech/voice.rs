use super::align::Align;
use super::dtln::{Dtln, Models, SHIFT};
use super::gain::Gain;
use super::mix::RATE;
use std::collections::VecDeque;

const FRAME: usize = RATE as usize / 100;

pub(super) struct Voice {
    pub(super) microphone: usize,
    echo: Option<Echo>,
    gain: Gain,
    clean: Vec<f32>,
}

struct Echo {
    reference: usize,
    dtln: Dtln,
    align: Align,
    lines: [VecDeque<f32>; 2],
    delays: [usize; 2],
}

impl Voice {
    pub(super) fn new(microphone: usize, reference: Option<usize>) -> Voice {
        let echo = reference.map(|reference| Echo { reference, dtln: Dtln::new(), align: Align::new(), lines: Default::default(), delays: [0; 2] });
        Voice { microphone, echo, gain: Gain::new(), clean: Vec::new() }
    }

    pub(super) fn reference(&self) -> Option<usize> {
        self.echo.as_ref().map(|echo| echo.reference)
    }

    pub(super) fn process(&mut self, models: Option<&mut Models>, heard: &[f32], played: &[f32]) -> Vec<f32> {
        match (&mut self.echo, models) {
            (Some(echo), Some(models)) => echo.cancel(models, heard, played, &mut self.clean),
            _ => self.clean.extend_from_slice(heard),
        }
        let length = self.clean.len() / FRAME * FRAME;
        let mut out: Vec<f32> = self.clean.drain(..length).collect();
        out.chunks_exact_mut(FRAME).for_each(|frame| self.gain.apply(frame));
        out
    }

    pub(super) fn rest(&mut self) -> Vec<f32> {
        let mut rest = std::mem::take(&mut self.clean);
        if let Some(echo) = &mut self.echo { rest.extend(echo.lines[0].drain(..)); }
        rest
    }
}

impl Echo {
    fn cancel(&mut self, models: &mut Models, heard: &[f32], played: &[f32], clean: &mut Vec<f32>) {
        self.align.observe(heard, played);
        let wanted = self.align.delays();
        for ((line, delay), want) in self.lines.iter_mut().zip(&mut self.delays).zip(wanted) {
            if want > *delay {
                (*delay..want).for_each(|_| line.push_front(0.0));
            } else {
                line.drain(..(*delay - want).min(line.len()));
            }
            *delay = want;
        }
        self.lines[0].extend(heard);
        self.lines[1].extend(played);
        let (mut fresh, mut reference, mut out) = ([0.0; SHIFT], [0.0; SHIFT], [0.0; SHIFT]);
        while self.lines.iter().all(|line| line.len() >= SHIFT) {
            fresh.iter_mut().zip(self.lines[0].drain(..SHIFT)).for_each(|(slot, sample)| *slot = sample);
            reference.iter_mut().zip(self.lines[1].drain(..SHIFT)).for_each(|(slot, sample)| *slot = sample);
            if self.dtln.process(models, &fresh, &reference, &mut out).is_none() { out = fresh; }
            clean.extend_from_slice(&out);
        }
    }
}
