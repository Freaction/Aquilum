use super::{onset, quietest, Held, LIMIT, SECOND, SHORT};

fn sound(parts: &[(f32, usize)]) -> Vec<f32> {
    parts.iter().flat_map(|&(level, tenths)| (0..SECOND * tenths / 10).map(move |at| level * (at as f32 * 0.07).sin())).collect()
}

#[test]
fn only_the_silence_before_speech_is_trimmed_and_with_a_margin() {
    assert_eq!(onset(&sound(&[(0.0001, 10), (0.3, 5), (0.0001, 20)])), SECOND / 2);
    assert_eq!(onset(&sound(&[(0.0001, 2), (0.3, 5)])), 0);
    assert_eq!(onset(&[0.0; 16_000]), 0);
}

#[test]
fn the_cut_lands_inside_the_pause_wherever_the_draft_placed_it() {
    let audio = sound(&[(0.3, 10), (0.0001, 4), (0.3, 10)]);
    for pause in [16_000..22_400, 9_600..12_800, 14_400..17_600, 19_200..19_200, 12_800..25_600, 16_000..16_000, 20_000..22_400, 11_200..11_200] {
        let cut = quietest(&audio, &pause).0;
        assert!((18_400..=20_000).contains(&cut), "{pause:?}: {cut}");
    }
    let noisy: Vec<f32> = sound(&[(0.3, 10), (0.03, 4), (0.3, 10)]);
    assert!((18_400..=20_000).contains(&quietest(&noisy, &(12_800..17_600)).0));
}

#[test]
fn the_longer_of_two_pauses_takes_the_cut_and_the_end_of_the_sound_is_a_pause_too() {
    let audio = sound(&[(0.3, 10), (0.0001, 2), (0.3, 4), (0.0001, 5), (0.3, 10)]);
    let cut = quietest(&audio, &(14_400..20_800)).0;
    assert!((25_600 + 2_400..=33_600 - 2_400).contains(&cut), "{cut}");
    let ending = sound(&[(0.3, 15), (0.0001, 5)]);
    let cut = quietest(&ending, &(20_800..32_000)).0;
    assert!((26_400..=29_920).contains(&cut), "{cut}");
}

#[test]
fn the_cut_stays_within_the_sound_when_there_is_no_pause_or_no_room_to_look() {
    let speech = sound(&[(0.3, 30)]);
    for pause in [0..0, 16_000..16_000, 16_000..20_000, 40_000..48_000, 48_000..48_000] {
        let cut = quietest(&speech, &pause).0;
        assert!(cut >= pause.start && cut <= (pause.end + SECOND).min(speech.len()), "{pause:?}: {cut}");
    }
    assert_eq!(quietest(&[0.0; 32_000], &(8_000..16_000)), (8_000, 0.0));
    assert_eq!(quietest(&[0.1; 1_000], &(0..1_000)), (500, f32::MAX));
    assert_eq!(quietest(&[0.1; 1_000], &(1_000..1_000)), (1_000, f32::MAX));
    assert_eq!(quietest(&[], &(0..0)), (0, f32::MAX));
}

#[test]
fn a_real_pause_is_quieter_than_a_short_dip_and_a_dip_is_quieter_than_speech() {
    let audio = sound(&[(0.3, 10), (0.0001, 5), (0.3, 10), (0.0001, 1), (0.3, 10), (0.03, 5), (0.3, 10)]);
    let power = |at: usize| quietest(&audio, &(at..at)).1;
    let (pause, dip, noisy, speech) = (power(18_000), power(40_000), power(60_000), power(44_800));
    assert!(pause < noisy && noisy < dip && dip < speech, "{pause} {noisy} {dip} {speech}");
}

#[test]
fn phrases_wait_for_a_real_pause_and_leave_together() {
    let mut held = Held::default();
    assert_eq!(held.close("Раз.", SECOND, 1.0, false), None);
    assert_eq!(held.close("Два.", SECOND * 6, 0.1, false), None);
    assert_eq!(held.close("", SECOND * 8, 0.1, false), None);
    assert_eq!(held.close("Три.", LIMIT - 1, 0.5, false), None);
    assert_eq!(held.text, "Раз. Два. Три.");
    assert_eq!(held.close("Четыре.", SECOND * 14, 0.9, true), Some(("Раз. Два. Три. Четыре.".to_owned(), SECOND * 14)));
    assert_eq!((held.text.as_str(), held.quiet), ("", None));
    assert_eq!(held.close("", 5, 0.0, true), Some((String::new(), 5)));
    assert_eq!(held.close("Один.", 0, 0.0, true), Some(("Один.".to_owned(), 0)));
}

#[test]
fn speech_without_a_pause_is_cut_at_its_quietest_boundary_once_it_is_too_long() {
    let cases: &[(&[(f32, f32)], usize, &str)] = &[
        (&[(4.0, 0.1), (8.0, 0.5), (12.0, 0.2), (16.0, 0.9)], 2, "quietest of the far ones"),
        (&[(4.9, 0.0), (8.0, 0.5), (16.0, 0.9)], 1, "too close to the start"),
        (&[(16.0, 0.9)], 0, "nothing else"),
        (&[(2.0, 0.1), (3.0, 0.1), (15.0, 0.9)], 2, "only the last is far enough"),
        (&[(8.0, 0.2), (12.0, 0.2), (16.0, 0.9)], 1, "the later of equals"),
        (&[(8.0, 0.2), (12.0, 0.3), (16.0, 0.1)], 2, "the last is the quietest"),
        (&[(5.0, 0.2), (15.0, 0.3)], 0, "exactly far enough"),
        (&[(6.0, 0.4), (9.0, 0.0), (14.9, 0.5), (15.0, 0.6)], 1, "exactly too long"),
        (&[(6.0, 0.0), (7.0, 0.0), (8.0, 0.0), (20.0, 0.0)], 3, "silence everywhere"),
        (&[(6.0, f32::MAX), (16.0, f32::MAX)], 1, "nowhere to look"),
    ];
    for (boundaries, chosen, name) in cases {
        let mut held = Held::default();
        let at = |seconds: f32| (seconds * SECOND as f32) as usize;
        let (last, earlier) = boundaries.split_last().unwrap();
        for (index, (seconds, power)) in earlier.iter().enumerate() {
            assert_eq!(held.close(&format!("Фраза {index}."), at(*seconds), *power, false), None, "{name}");
        }
        let text = |range: std::ops::Range<usize>| range.map(|index| format!("Фраза {index}.")).collect::<Vec<_>>().join(" ");
        let closed = held.close(&format!("Фраза {}.", earlier.len()), at(last.0), last.1, false);
        assert_eq!(closed, Some((text(0..chosen + 1), at(boundaries[*chosen].0))), "{name}");
        assert_eq!((held.text.as_str(), held.quiet), (text(chosen + 1..boundaries.len()).as_str(), None), "{name}");
    }
    assert!(SHORT < LIMIT);
}

#[test]
fn what_is_left_after_a_long_cut_leaves_with_the_next_pause() {
    let mut held = Held::default();
    held.close("Начало.", SECOND * 7, 0.1, false);
    held.close("Середина.", SECOND * 11, 0.4, false);
    assert_eq!(held.close("Конец.", SECOND * 16, 0.5, false), Some(("Начало.".to_owned(), SECOND * 7)));
    assert_eq!(held.close("Ещё.", SECOND * 12, 0.3, false), None);
    assert_eq!(held.close("", SECOND * 13, 0.0, true), Some(("Середина. Конец. Ещё.".to_owned(), SECOND * 13)));
}
