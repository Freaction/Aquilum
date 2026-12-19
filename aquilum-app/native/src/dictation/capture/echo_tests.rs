use super::Source;
use cpal::traits::{DeviceTrait, StreamTrait};
use cpal::{FromSample, SizedSample, Stream};
use std::fmt::Write as _;
use std::sync::{Arc, Mutex};

type Heard = Arc<Mutex<Vec<(usize, u128, u128, Vec<f32>)>>>;

fn listen<T: SizedSample>(device: &cpal::Device, config: cpal::StreamConfig, feed: usize, heard: Heard) -> Stream
where
    f32: FromSample<T>,
{
    let channels = usize::from(config.channels).max(1);
    let data = move |data: &[T], info: &cpal::InputCallbackInfo| {
        let mono = data.chunks(channels).map(|frame| frame.iter().map(|&sample| f32::from_sample_(sample)).sum::<f32>() / frame.len() as f32).collect();
        let stamp = info.timestamp();
        heard.lock().unwrap().push((feed, stamp.callback.as_nanos(), stamp.capture.as_nanos(), mono));
    };
    device.build_input_stream(config, data, |error| eprintln!("{error}"), None).unwrap()
}

#[test]
#[ignore = "играет запись через колонки и пишет микрофон и звук колонок: AQUILUM_ECHO_DIR=<папка> AQUILUM_ECHO_PLAY=<wav> cargo nextest run -p aquilum-native --run-ignored only records_the_microphone"]
fn records_the_microphone_and_the_speakers_while_a_recording_plays() {
    let folder = std::path::PathBuf::from(std::env::var("AQUILUM_ECHO_DIR").unwrap());
    let played = std::env::var("AQUILUM_ECHO_PLAY").unwrap();
    std::fs::create_dir_all(&folder).unwrap();
    let heard: Heard = Arc::default();
    let (mut streams, mut feeds) = (Vec::new(), String::new());
    for source in [Source::Microphone, Source::System] {
        for device in super::devices(source, "") {
            let supported = if source == Source::Microphone { device.default_input_config() } else { device.default_output_config() }.unwrap();
            let name = device.description().map(|description| description.name().to_owned()).unwrap_or_default();
            writeln!(feeds, "{}\t{source:?}\t{}\t{name}", streams.len(), supported.sample_rate()).unwrap();
            let stream = match supported.sample_format() {
                cpal::SampleFormat::F32 => listen::<f32>(&device, supported.into(), streams.len(), heard.clone()),
                cpal::SampleFormat::I16 => listen::<i16>(&device, supported.into(), streams.len(), heard.clone()),
                other => panic!("{other}"),
            };
            stream.play().unwrap();
            streams.push(stream);
        }
    }
    let script = format!("$p = New-Object Media.SoundPlayer '{played}'; $p.PlaySync(); Start-Sleep -Milliseconds 1500");
    assert!(std::process::Command::new("powershell").args(["-NoProfile", "-Command", &script]).status().unwrap().success());
    drop(streams);
    let heard = std::mem::take(&mut *heard.lock().unwrap());
    let (mut events, mut sound) = (String::new(), vec![Vec::new(); feeds.lines().count()]);
    for (feed, callback, capture, samples) in heard {
        writeln!(events, "{feed}\t{callback}\t{capture}\t{}", samples.len()).unwrap();
        sound[feed].extend(samples.iter().flat_map(|sample| sample.to_le_bytes()));
    }
    std::fs::write(folder.join("feeds.tsv"), feeds).unwrap();
    std::fs::write(folder.join("events.tsv"), events).unwrap();
    for (feed, bytes) in sound.iter().enumerate() {
        std::fs::write(folder.join(format!("feed{feed}.f32")), bytes).unwrap();
    }
}
