use super::{onset, SECOND};

fn sound(parts: &[(f32, usize)]) -> Vec<f32> {
    parts.iter().flat_map(|&(level, tenths)| (0..SECOND * tenths / 10).map(move |at| level * (at as f32 * 0.07).sin())).collect()
}

#[test]
fn only_the_silence_before_speech_is_trimmed_and_with_a_margin() {
    assert_eq!(onset(&sound(&[(0.0001, 10), (0.3, 5), (0.0001, 20)])), SECOND / 2);
    assert_eq!(onset(&sound(&[(0.0001, 2), (0.3, 5)])), 0);
    assert_eq!(onset(&[0.0; 16_000]), 0);
}
