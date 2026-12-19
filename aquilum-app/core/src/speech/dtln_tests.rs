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
