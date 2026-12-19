use super::Echo;

fn bursts(seconds: usize, mut seed: u32) -> Vec<f32> {
    (0..seconds * 16_000).map(|at| {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let noise = (seed >> 8) as f32 / (1 << 24) as f32 - 0.5;
        if at % 8_000 < 5_000 { noise * 0.5 } else { 0.0 }
    }).collect()
}

fn decibels(before: &[f32], after: &[f32]) -> f32 {
    let power = |samples: &[f32]| samples.iter().map(|sample| sample * sample).sum::<f32>().max(1e-20);
    10.0 * (power(before) / power(after)).log10()
}

#[test]
fn what_the_speakers_play_is_removed_from_the_first_seconds_and_the_voice_stays() {
    let (rate, delay) = (16_000, 2_400);
    let played = bursts(6, 5);
    let voice = bursts(6, 9);
    let heard: Vec<f32> = (0..played.len()).map(|at| at.checked_sub(delay).map_or(0.0, |at| 0.3 * played[at]) + if at >= 4 * rate { voice[at] } else { 0.0 }).collect();
    let played: Vec<f32> = played.iter().enumerate().map(|(at, &sample)| if at < 4 * rate { sample } else { 0.0 }).collect();
    let mut echo = Echo::new(0, 1);
    let mut clean: Vec<f32> = heard.chunks(1_234).zip(played.chunks(1_234)).flat_map(|(heard, played)| echo.cancel(heard, played, &mut None)).collect();
    clean.extend(echo.rest(&mut None));
    assert_eq!(clean.len(), heard.len());
    let removed = decibels(&heard[rate..4 * rate], &clean[rate..4 * rate]);
    assert!(removed > 25.0, "echo down by {removed:.1} dB");
    let kept = -decibels(&heard[9 * rate / 2..6 * rate], &clean[9 * rate / 2..6 * rate]);
    assert!(kept > -1.0, "voice changed by {kept:.1} dB");
}

#[test]
fn a_late_speaker_lane_holds_the_microphone_back_without_losing_it() {
    let heard = bursts(1, 3);
    let mut echo = Echo::new(0, 1);
    assert!(echo.cancel(&heard, &[], &mut None).is_empty());
    let clean = echo.cancel(&[], &vec![0.0; heard.len()], &mut None);
    assert_eq!(clean.len(), heard.len() / 640 * 640);
    assert_eq!(echo.rest(&mut None).len(), heard.len() % 640);
}

pub(in crate::speech) fn replay(folder: &std::path::Path, root: &std::path::Path) -> (String, String) {
    use super::super::{Session, Update};
    let feeds: Vec<(bool, u32)> = std::fs::read_to_string(folder.join("feeds.tsv")).unwrap().lines().map(|line| {
        let fields: Vec<&str> = line.split('\t').collect();
        (fields[1] == "Microphone", fields[2].parse().unwrap())
    }).collect();
    let place = |feed: usize| (usize::from(!feeds[feed].0), feeds[..feed].iter().filter(|other| other.0 == feeds[feed].0).count());
    let sound: Vec<Vec<f32>> = (0..feeds.len()).map(|feed| std::fs::read(folder.join(format!("feed{feed}.f32"))).unwrap().chunks_exact(4).map(|bytes| f32::from_le_bytes(bytes.try_into().unwrap())).collect()).collect();
    let mut events: Vec<[u128; 4]> = std::fs::read_to_string(folder.join("events.tsv")).unwrap().lines().map(|line| {
        let fields: Vec<u128> = line.split('\t').map(|field| field.parse().unwrap()).collect();
        [fields[0], if fields[1] == 0 { fields[2] } else { fields[1] }, fields[2], fields[3]]
    }).collect();
    events.sort_by_key(|event| event[1]);
    let mut session = Session::open(root, false).unwrap();
    let rates = |microphone: bool| feeds.iter().filter(|feed| feed.0 == microphone).map(|feed| feed.1).collect::<Vec<u32>>();
    session.start(&[rates(true), rates(false)]).unwrap();
    session.cancel_echo(0, 1);
    let (start, mut taken, mut out) = (events[0][1], vec![0; feeds.len()], Vec::new());
    for (at, &[feed, callback, _, count]) in events.iter().enumerate() {
        let (feed, count) = (feed as usize, count as usize);
        let (lane, index) = place(feed);
        session.push(lane, index, &sound[feed][taken[feed]..taken[feed] + count]);
        taken[feed] += count;
        if events.get(at + 1).is_none_or(|next| next[1] > callback + 1_000_000) {
            session.pull(std::time::Duration::from_nanos((callback - start) as u64), &mut out);
        }
    }
    session.finish(&mut out);
    let text = |wanted: usize| out.iter().filter_map(|(lane, update)| match update { Update::Final(text) if *lane == wanted => Some(text.as_str()), _ => None }).collect::<Vec<_>>().join(" ");
    (text(0), text(1))
}

#[test]
#[ignore = "прогоняет запись из records_the_microphone_and_the_speakers_while_a_recording_plays: AQUILUM_ECHO_DIR=<папка> AQUILUM_SPEECH_ROOT=<папка>"]
fn a_room_recording_keeps_the_speakers_out_of_the_microphone() {
    let root = std::path::PathBuf::from(std::env::var("AQUILUM_SPEECH_ROOT").unwrap());
    let (microphone, speakers) = replay(std::path::Path::new(&std::env::var("AQUILUM_ECHO_DIR").unwrap()), &root);
    eprintln!("microphone: {microphone}\nspeakers: {speakers}");
    assert!(!speakers.is_empty());
    assert!(microphone.is_empty(), "{microphone}");
}
