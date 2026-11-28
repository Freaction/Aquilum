use ort::environment::Environment;
use ort::session::Session;
use ort::value::TensorRef;
use std::f32::consts::TAU;
use std::path::Path;
use std::sync::OnceLock;

pub(super) const SHIFT: usize = 128;
const BLOCK: usize = 512;
const BINS: usize = BLOCK / 2 + 1;
const STATE: [usize; 4] = [1, 2, 128, 2];
const STATE_LEN: usize = 2 * 128 * 2;

static RUNTIME: OnceLock<Option<Environment>> = OnceLock::new();

pub(super) struct Models {
    mask: Session,
    shape: Session,
}

impl Models {
    pub(super) fn load(runtime: &Path, dir: &Path) -> Option<Models> {
        let environment = RUNTIME.get_or_init(|| ort::init_from(runtime).ok()?.build().ok()).as_ref()?;
        let open = |name: &str| Session::builder(environment).ok()?.with_intra_threads(1).ok()?.commit_from_file(dir.join(name)).ok();
        Some(Models { mask: open("model_128_1.onnx")?, shape: open("model_128_2.onnx")? })
    }
}

pub(super) struct Dtln {
    heard: [f32; BLOCK],
    played: [f32; BLOCK],
    out: [f32; BLOCK],
    states: [[f32; STATE_LEN]; 2],
    fft: Fft,
}

impl Dtln {
    pub(super) fn new() -> Dtln {
        Dtln { heard: [0.0; BLOCK], played: [0.0; BLOCK], out: [0.0; BLOCK], states: [[0.0; STATE_LEN]; 2], fft: Fft::new() }
    }

    pub(super) fn process(&mut self, models: &mut Models, heard: &[f32], played: &[f32], clean: &mut [f32]) -> Option<()> {
        slide(&mut self.heard, heard);
        slide(&mut self.played, played);
        let (mut real, mut imaginary) = (self.heard, [0.0; BLOCK]);
        self.fft.run(&mut real, &mut imaginary, 1.0);
        let (mut reference, mut reference_imaginary) = (self.played, [0.0; BLOCK]);
        self.fft.run(&mut reference, &mut reference_imaginary, 1.0);
        let magnitude = |real: &[f32; BLOCK], imaginary: &[f32; BLOCK]| -> [f32; BINS] { std::array::from_fn(|bin| real[bin].hypot(imaginary[bin])) };
        let mask = run(&mut models.mask, [&magnitude(&real, &imaginary), &magnitude(&reference, &reference_imaginary)], [1, 1, BINS], &mut self.states[0])?;
        for (bin, &scale) in mask.iter().enumerate() {
            real[bin] *= scale;
            imaginary[bin] *= scale;
            if bin > 0 && BLOCK - bin > bin {
                real[BLOCK - bin] *= scale;
                imaginary[BLOCK - bin] *= scale;
            }
        }
        self.fft.run(&mut real, &mut imaginary, -1.0);
        real.iter_mut().for_each(|sample| *sample /= BLOCK as f32);
        let block = run(&mut models.shape, [&real, &self.played], [1, 1, BLOCK], &mut self.states[1])?;
        slide(&mut self.out, &[0.0; SHIFT]);
        self.out.iter_mut().zip(&block).for_each(|(out, sample)| *out += sample);
        clean.copy_from_slice(&self.out[..SHIFT]);
        Some(())
    }
}

fn slide(buffer: &mut [f32; BLOCK], fresh: &[f32]) {
    buffer.copy_within(SHIFT.., 0);
    buffer[BLOCK - SHIFT..].copy_from_slice(fresh);
}

struct Fft {
    order: Vec<usize>,
    turns: Vec<(f32, f32)>,
}

impl Fft {
    fn new() -> Fft {
        let bits = BLOCK.trailing_zeros();
        let order = (0..BLOCK).map(|index| index.reverse_bits() >> (usize::BITS - bits)).collect();
        let turns = (0..BLOCK / 2).map(|step| (TAU * step as f32 / BLOCK as f32).sin_cos()).map(|(sin, cos)| (cos, -sin)).collect();
        Fft { order, turns }
    }

    fn run(&self, real: &mut [f32; BLOCK], imaginary: &mut [f32; BLOCK], direction: f32) {
        for (index, &target) in self.order.iter().enumerate() {
            if index < target {
                real.swap(index, target);
                imaginary.swap(index, target);
            }
        }
        let mut size = 2;
        while size <= BLOCK {
            for start in (0..BLOCK).step_by(size) {
                for offset in 0..size / 2 {
                    let (cos, sin) = self.turns[offset * BLOCK / size];
                    let sin = sin * direction;
                    let (a, b) = (start + offset, start + offset + size / 2);
                    let (turned_real, turned_imaginary) = (real[b] * cos - imaginary[b] * sin, real[b] * sin + imaginary[b] * cos);
                    (real[b], imaginary[b]) = (real[a] - turned_real, imaginary[a] - turned_imaginary);
                    real[a] += turned_real;
                    imaginary[a] += turned_imaginary;
                }
            }
            size *= 2;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Fft, BLOCK};
    use std::f32::consts::TAU;

    #[test]
    fn the_fft_matches_a_plain_transform_and_inverts() {
        let signal: [f32; BLOCK] = std::array::from_fn(|at| (at as f32 * 0.37).sin() + 0.5 * (at as f32 * 1.91).cos() + 0.01 * at as f32);
        let (mut real, mut imaginary) = (signal, [0.0; BLOCK]);
        let fft = Fft::new();
        fft.run(&mut real, &mut imaginary, 1.0);
        for bin in [0, 1, 30, 155, 256, 400] {
            let (expected_real, expected_imaginary) = signal.iter().enumerate().fold((0.0_f64, 0.0_f64), |(re, im), (at, &sample)| {
                let angle = f64::from(TAU) * (bin * at) as f64 / BLOCK as f64;
                (re + f64::from(sample) * angle.cos(), im - f64::from(sample) * angle.sin())
            });
            assert!((f64::from(real[bin]) - expected_real).abs() < 1e-2 && (f64::from(imaginary[bin]) - expected_imaginary).abs() < 1e-2, "bin {bin}");
        }
        fft.run(&mut real, &mut imaginary, -1.0);
        for (back, original) in real.iter().zip(signal) {
            assert!((back / BLOCK as f32 - original).abs() < 1e-4);
        }
    }
}

fn run(session: &mut Session, [first, second]: [&[f32]; 2], shape: [usize; 3], state: &mut [f32; STATE_LEN]) -> Option<Vec<f32>> {
    let outputs = session.run(ort::inputs![
        TensorRef::from_array_view((shape, first)).ok()?,
        TensorRef::from_array_view((STATE, &state[..])).ok()?,
        TensorRef::from_array_view((shape, second)).ok()?,
    ]).ok()?;
    let (_, result) = outputs[0].try_extract_tensor::<f32>().ok()?;
    let (_, next) = outputs[1].try_extract_tensor::<f32>().ok()?;
    state.copy_from_slice(next);
    Some(result.to_vec())
}
