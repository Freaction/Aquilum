use super::{Session, Update};

#[test]
#[ignore = "downloads ~260 MB: AQUILUM_SPEECH_ROOT=<папка> AQUILUM_SPEECH_WAV=<16-bit mono wav>"]
fn installs_the_accurate_tier_and_transcribes_a_recording() {
    let root = std::path::PathBuf::from(std::env::var("AQUILUM_SPEECH_ROOT").unwrap());
    let wav = std::fs::read(std::env::var("AQUILUM_SPEECH_WAV").unwrap()).unwrap();
    let mut last = 0;
    let mut progress = |done: u64, total: u64| {
        if done * 10 / total.max(1) != last {
            last = done * 10 / total.max(1);
            eprintln!("{done} / {total}");
        }
    };
    super::super::install(&root, super::super::Tier::Accurate, &mut progress, &Default::default()).unwrap();
    assert_eq!(super::super::installed(&root), Some(super::super::Tier::Accurate));
    assert_eq!(super::super::disk_bytes(&root), super::super::Tier::Accurate.installed_bytes());
    assert_eq!(u32::from_le_bytes(wav[24..28].try_into().unwrap()), 16_000);
    let samples: Vec<f32> = wav[44..].chunks_exact(2).map(|pair| i16::from_le_bytes([pair[0], pair[1]]) as f32 / 32768.0).collect();
    let mut session = Session::open(&root, false).unwrap();
    session.set_terms(&["Aquilum".to_owned(), "Dropbox".to_owned(), "Markdown".to_owned(), "\u{43f}\u{440}\u{43e}\u{435}\u{43a}\u{442}\u{44b}".to_owned()]);
    session.start(&[vec![48_000]]).unwrap();
    let tripled: Vec<f32> = samples.iter().flat_map(|&sample| [sample; 3]).collect();
    let updates: Vec<Update> = paced(&mut session, &[&tripled], 4_800).into_iter().map(|(_, update)| update).collect();
    let finals: Vec<&String> = updates.iter().filter_map(|update| if let Update::Final(text) = update { Some(text) } else { None }).collect();
    eprintln!("drafts {}, finals {finals:#?}", updates.len() - finals.len());
    assert!(!finals.is_empty());
}

#[test]
#[ignore = "requires AQUILUM_SPEECH_ROOT with the accurate tier and AQUILUM_ENGLISH_WAV (16-bit mono wav)"]
fn english_accurate_tier_transcribes_a_recording() {
    let root = std::path::PathBuf::from(std::env::var("AQUILUM_SPEECH_ROOT").unwrap());
    let wav = std::fs::read(std::env::var("AQUILUM_ENGLISH_WAV").unwrap()).unwrap();
    let samples: Vec<f32> = wav[44..].chunks_exact(2).map(|pair| i16::from_le_bytes([pair[0], pair[1]]) as f32 / 32768.0).collect();
    let mut session = Session::open(&root, true).unwrap();
    session.start(&[vec![16_000]]).unwrap();
    let text = paced(&mut session, &[&samples], 1_600).into_iter().filter_map(|(_, update)| match update { Update::Final(text) => Some(text), _ => None }).collect::<Vec<_>>().join(" ");
    assert!(text.to_lowercase().contains("portrait") && text.contains(','), "{text}");

    session.start(&[vec![16_000], vec![16_000]]).unwrap();
    let silence = vec![0.0; samples.len()];
    let heard = paced(&mut session, &[&silence, &samples], 1_600);
    assert!(heard.iter().all(|(channel, _)| *channel == 1), "{heard:?}");
    assert!(heard.iter().any(|(_, update)| matches!(update, Update::Final(text) if text.to_lowercase().contains("portrait"))));
}

#[test]
#[ignore = "requires AQUILUM_SPEECH_ROOT with the accurate tier, AQUILUM_SPEECH_WAV (played) and AQUILUM_NEAR_WAV (spoken), 16 kHz"]
fn the_microphone_does_not_repeat_what_the_speakers_play() {
    let read = |name: &str| samples(&std::fs::read(std::env::var(name).unwrap()).unwrap());
    let (played, spoken) = (read("AQUILUM_SPEECH_WAV"), read("AQUILUM_NEAR_WAV"));
    let rate = 16_000;
    let (delay, start) = (rate * 15 / 100, rate * 10);
    let length = played.len().max(start + spoken.len()) + rate * 2;
    let system: Vec<f32> = (0..length).map(|at| played.get(at).copied().unwrap_or(0.0)).collect();
    let microphone: Vec<f32> = (0..length).map(|at| {
        let echo = at.checked_sub(delay).and_then(|at| played.get(at)).map_or(0.0, |sample| 0.3 * sample);
        echo + at.checked_sub(start).and_then(|at| spoken.get(at)).copied().unwrap_or(0.0)
    }).collect();
    let mut session = Session::open(std::path::Path::new(&std::env::var("AQUILUM_SPEECH_ROOT").unwrap()), false).unwrap();
    session.set_terms(&["Dropbox".to_owned(), "Markdown".to_owned(), "Aquilum".to_owned()]);
    session.start(&[vec![16_000], vec![16_000]]).unwrap();
    session.cancel_echo(0, 1);
    let heard = paced(&mut session, &[&microphone, &system], 1_600);
    let text = |wanted: usize| heard.iter().filter_map(|(channel, update)| match update { Update::Final(text) if *channel == wanted => Some(text.as_str()), _ => None }).collect::<Vec<_>>().join(" ");
    let (mine, theirs) = (text(0), text(1));
    eprintln!("microphone: {mine}\nsystem: {theirs}");
    assert!(theirs.contains("Dropbox"), "{theirs}");
    assert!(!mine.contains("Dropbox") && !mine.contains("молоко"), "{mine}");
    assert!(mine.to_lowercase().contains("лукоморья"), "{mine}");
}

#[test]
#[ignore = "plays AQUILUM_SPEECH_WAV in real time through the accurate tier at AQUILUM_SPEECH_ROOT"]
fn drafts_keep_flowing_while_a_phrase_is_finished() {
    use std::time::{Duration, Instant};
    let speech = samples(&std::fs::read(std::env::var("AQUILUM_SPEECH_WAV").unwrap()).unwrap());
    let mut session = Session::open(std::path::Path::new(&std::env::var("AQUILUM_SPEECH_ROOT").unwrap()), false).unwrap();
    session.start(&[vec![16_000]]).unwrap();
    let (start, mut out, mut longest) = (Instant::now(), Vec::new(), Duration::ZERO);
    let show = |out: &mut Vec<(usize, Update)>| for (_, update) in out.drain(..) {
        if let Update::Final(text) = update { eprintln!("{:>6.2} с  {text}", start.elapsed().as_secs_f32()); }
    };
    let mut played = 0;
    while played < speech.len() {
        std::thread::sleep(Duration::from_millis(50));
        let due = ((start.elapsed().as_secs_f64() * 16_000.0) as usize).min(speech.len());
        session.push(0, 0, &speech[played..due]);
        played = due;
        let pulled = Instant::now();
        session.pull(start.elapsed(), &mut out);
        longest = longest.max(pulled.elapsed());
        show(&mut out);
    }
    session.finish(&mut out);
    show(&mut out);
    eprintln!("дольше всего черновик стоял {} мс", longest.as_millis());
    assert!(longest < Duration::from_millis(500));
}

#[test]
#[ignore = "requires AQUILUM_SPEECH_ROOT with the accurate tier and AQUILUM_SPEECH_WAV (16 kHz mono, 16-bit) with phrases longer than 5 s"]
fn a_recording_that_arrives_all_at_once_loses_no_words() {
    let recording = samples(&std::fs::read(std::env::var("AQUILUM_SPEECH_WAV").unwrap()).unwrap());
    let input = &recording[recording.len() / 3..];
    let mut session = Session::open(std::path::Path::new(&std::env::var("AQUILUM_SPEECH_ROOT").unwrap()), false).unwrap();
    let words = |out: Vec<(usize, Update)>| out.into_iter().map(|(_, update)| if let Update::Final(text) = update { text.split_whitespace().count() } else { 0 }).sum::<usize>();
    session.start(&[vec![16_000]]).unwrap();
    let heard = words(paced(&mut session, &[input], 1_600));
    session.start(&[vec![16_000]]).unwrap();
    let mut out = Vec::new();
    session.push(0, 0, input);
    while session.pull(std::time::Duration::ZERO, &mut out) {}
    session.finish(&mut out);
    assert_eq!(words(out), heard);
}

fn paced(session: &mut Session, channels: &[&[f32]], step: usize) -> Vec<(usize, Update)> {
    let mut out = Vec::new();
    let longest = channels.iter().map(|samples| samples.len()).max().unwrap_or(0);
    for (index, at) in (0..longest).step_by(step).enumerate() {
        for (channel, samples) in channels.iter().enumerate() {
            session.push(channel, 0, &samples[at.min(samples.len())..(at + step).min(samples.len())]);
        }
        session.pull(std::time::Duration::from_millis(index as u64 * 100 + 220), &mut out);
    }
    session.finish(&mut out);
    out
}

fn samples(wav: &[u8]) -> Vec<f32> {
    let data = wav.windows(4).position(|tag| tag == b"data").unwrap() + 8;
    wav[data..].chunks_exact(2).map(|pair| i16::from_le_bytes([pair[0], pair[1]]) as f32 / 32768.0).collect()
}

#[test]
#[ignore = "requires AQUILUM_SPEECH_ROOT with the accurate tier and AQUILUM_SPEECH_WAV (16 kHz mono, 16-bit)"]
fn quiet_and_loud_inputs_are_heard_alike() {
    let speech = samples(&std::fs::read(std::env::var("AQUILUM_SPEECH_WAV").unwrap()).unwrap());
    let peak = speech.iter().fold(0.0_f32, |peak, sample| peak.max(sample.abs()));
    let mut session = Session::open(std::path::Path::new(&std::env::var("AQUILUM_SPEECH_ROOT").unwrap()), false).unwrap();
    let mut seed = 7_u32;
    for level in [0.001_f32, 0.01, 0.1, 1.0, 10.0] {
        let input: Vec<f32> = speech.iter().map(|sample| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let noise = ((seed >> 8) as f32 / (1 << 24) as f32 - 0.5) * 0.006;
            ((sample / peak + noise) * level).clamp(-1.0, 1.0)
        }).collect();
        session.start(&[vec![16_000]]).unwrap();
        let text = paced(&mut session, &[&input], 1_600).into_iter().filter_map(|(_, update)| match update { Update::Final(text) => Some(text), _ => None }).collect::<Vec<_>>().join(" ");
        assert!(&["Здравствуйте", "неделя", "тревожиться", "помогло"].iter().all(|word| text.contains(word)), "{level}: {text}");
    }
}

#[test]
#[ignore = "requires AQUILUM_SPEECH_ROOT with the accurate tier and AQUILUM_SPEECH_WAV (16 kHz mono, 16-bit)"]
fn no_phrase_loses_its_first_or_last_word() {
    let mut seed = 7_u32;
    let input: Vec<f32> = samples(&std::fs::read(std::env::var("AQUILUM_SPEECH_WAV").unwrap()).unwrap()).iter().map(|sample| {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        sample + ((seed >> 8) as f32 / (1 << 24) as f32 - 0.5) * 0.002
    }).collect();
    let mut session = Session::open(std::path::Path::new(&std::env::var("AQUILUM_SPEECH_ROOT").unwrap()), false).unwrap();
    session.start(&[vec![16_000]]).unwrap();
    let (mut out, late) = (Vec::new(), 80_000);
    session.push(0, 0, &input[..late]);
    for (index, part) in input[late..].chunks(1_600).enumerate() {
        session.push(0, 0, part);
        session.pull(std::time::Duration::from_millis(index as u64 * 100 + 5_220), &mut out);
    }
    session.finish(&mut out);
    let text = out.into_iter().filter_map(|(_, update)| match update { Update::Final(text) => Some(text), _ => None }).collect::<Vec<_>>().join(" ");
    for edge in ["И ещё", "по тексту", "А теперь", "про сроки", "Так, давайте", "на график", "Ну вот", "готово", "Я думаю", "успеем", "В целом", "хорошо", "Он сказал", "завтра", "Но это", "не всё"] {
        assert!(text.contains(edge), "нет «{edge}»: {text}");
    }
}

#[test]
#[ignore = "requires AQUILUM_SPEECH_ROOT with the accurate tier and AQUILUM_FAST_WAV (16 kHz mono, 16-bit): fast speech with short pauses"]
fn fast_speech_in_noise_keeps_every_phrase() {
    let mut seed = 7_u32;
    let input: Vec<f32> = samples(&std::fs::read(std::env::var("AQUILUM_FAST_WAV").unwrap()).unwrap()).iter().map(|sample| {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        sample + ((seed >> 8) as f32 / (1 << 24) as f32 - 0.5) * 0.006
    }).collect();
    let mut session = Session::open(std::path::Path::new(&std::env::var("AQUILUM_SPEECH_ROOT").unwrap()), false).unwrap();
    session.start(&[vec![16_000], vec![16_000]]).unwrap();
    session.cancel_echo(0, 1);
    let text = paced(&mut session, &[&input, &vec![0.0; input.len()]], 1_600).into_iter().filter_map(|(_, update)| match update { Update::Final(text) => Some(text), _ => None }).collect::<Vec<_>>().join(" ").to_lowercase();
    for kept in ["добрый день", "быстро говорю", "github", "google drive", "синхронизировалось", "подожди", "нормально работать", "говорю целыми предложениями", "фраза не потерялась", "дедлайн в пятницу", "вперемешку", "путь к файлу", "процессор на компьютере", "зависание", "причина потерь"] {
        assert!(text.contains(kept), "нет «{kept}»: {text}");
    }
}
