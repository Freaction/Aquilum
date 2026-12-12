use super::{Feed, Signal, Source};
use crate::dictation::devices::{AudioDevice, AudioDevices};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Device, ErrorKind, FromSample, SampleFormat, SizedSample, Stream, StreamConfig};
use std::sync::{Mutex, PoisonError};
use std::sync::mpsc::Sender;

pub(in crate::dictation) use cpal::DeviceId;

pub(in crate::dictation) struct Capture {
    _stream: Stream,
    pub(in crate::dictation) rate: u32,
    pub(in crate::dictation) device: DeviceId,
    pub(in crate::dictation) name: String,
}

pub(in crate::dictation) fn id(device: &Device) -> Option<DeviceId> {
    device.id().ok()
}

fn with_host<T>(work: impl FnOnce(&cpal::Host) -> T) -> T {
    static HOST: Mutex<Option<cpal::Host>> = Mutex::new(None);
    let mut slot = HOST.lock().unwrap_or_else(PoisonError::into_inner);
    let host = match slot.take() {
        Some(host) if !stale(&host) => slot.insert(host),
        _ => slot.insert(cpal::default_host()),
    };
    work(host)
}

fn stale(host: &cpal::Host) -> bool {
    cpal::available_hosts().first() != Some(&host.id()) || host.devices().is_err()
}

/// Что слушать сейчас: выбранное в настройках устройство, а пока его нет — микрофон по умолчанию или все выходы.
pub(in crate::dictation) fn devices(source: Source, chosen: &str) -> Vec<Device> {
    with_host(|host| {
        let device = chosen_device(host, chosen);
        match source {
            Source::Microphone => device.or_else(|| host.default_input_device()).into_iter().collect(),
            Source::System => device.map_or_else(|| playback(host), |device| vec![device]),
        }
    })
}

/// Выбранное в настройках устройство не подключено.
pub(in crate::dictation) fn missing(chosen: &str) -> bool {
    !chosen.is_empty() && with_host(|host| chosen_device(host, chosen).is_none())
}

fn chosen_device(host: &cpal::Host, chosen: &str) -> Option<Device> {
    chosen.parse().ok().and_then(|id| host.device_by_id(&id))
}

pub(in crate::dictation) fn open(device: &Device, source: Source, feed: Feed, samples: Sender<Signal>) -> Result<Capture, String> {
    let id = device.id().map_err(|error| error.to_string())?;
    let name = device.description().map(|description| description.name().to_owned()).unwrap_or_else(|_| id.to_string());
    let supported = match source {
        Source::Microphone => device.default_input_config(),
        Source::System => device.default_output_config().or_else(|_| device.default_input_config()),
    };
    let supported = supported.map_err(|error| error.to_string())?;
    let rate = supported.sample_rate();
    let channels = usize::from(supported.channels()).max(1);
    let format = supported.sample_format();
    let config: StreamConfig = supported.into();
    let stream = match format {
        SampleFormat::F32 => build::<f32>(device, config, channels, feed, samples),
        SampleFormat::I16 => build::<i16>(device, config, channels, feed, samples),
        SampleFormat::I32 => build::<i32>(device, config, channels, feed, samples),
        SampleFormat::U16 => build::<u16>(device, config, channels, feed, samples),
        other => Err(format!("unsupported sample format {other}")),
    }?;
    stream.play().map_err(|error| error.to_string())?;
    Ok(Capture { _stream: stream, rate, device: id, name })
}

#[cfg(target_os = "linux")]
fn playback(host: &cpal::Host) -> Vec<Device> {
    let monitor = || {
        let monitor = format!("{}.monitor", host.default_output_device()?.id().ok()?).parse().ok()?;
        host.device_by_id(&monitor)
    };
    monitor().into_iter().collect()
}

/// Все выходы сразу: звонок в браузере может идти в Bluetooth-наушники, а не в выход по умолчанию.
#[cfg(windows)]
fn playback(host: &cpal::Host) -> Vec<Device> {
    host.output_devices().map(Iterator::collect).unwrap_or_default()
}

#[cfg(not(any(windows, target_os = "linux")))]
fn playback(host: &cpal::Host) -> Vec<Device> {
    host.default_output_device().into_iter().collect()
}

fn build<T: SizedSample>(device: &Device, config: StreamConfig, channels: usize, feed: Feed, samples: Sender<Signal>) -> Result<Stream, String>
where
    f32: FromSample<T>,
{
    let broken = samples.clone();
    let data = move |data: &[T], _: &cpal::InputCallbackInfo| {
        let mono = data.chunks(channels).map(|frame| frame.iter().map(|&sample| f32::from_sample_(sample)).sum::<f32>() / frame.len() as f32);
        let _ = samples.send(Signal::Sound(feed, mono.collect()));
    };
    let error = move |error: cpal::Error| match error.kind() {
        ErrorKind::DeviceNotAvailable | ErrorKind::StreamInvalidated => {
            let _ = broken.send(Signal::Broken(feed));
        }
        ErrorKind::Xrun => {}
        _ => report!("запись звука: {error}"),
    };
    device.build_input_stream(config, data, error, None).map_err(|error| error.to_string())
}

fn described(devices: impl Iterator<Item = cpal::Device>) -> Vec<AudioDevice> {
    let found: Vec<(String, cpal::DeviceDescription)> = devices.filter_map(|device| Some((device.id().ok()?.to_string(), device.description().ok()?))).collect();
    let shared = |name: &str| found.iter().filter(|(_, description)| description.name() == name).count() > 1;
    let named = |(id, description): &(String, cpal::DeviceDescription)| {
        let name = description.name();
        let detail = description.extended().next().or(description.driver()).filter(|_| shared(name));
        AudioDevice { id: id.clone(), name: detail.map_or_else(|| name.to_owned(), |detail| format!("{name} — {detail}")) }
    };
    found.iter().map(named).collect()
}

pub(in crate::dictation) fn present() -> AudioDevices {
    with_host(|host| {
        let inputs = host.input_devices().map(described).unwrap_or_default();
        let outputs = if Source::PICKS_OUTPUT { host.output_devices().map(described).unwrap_or_default() } else { Vec::new() };
        AudioDevices { inputs, outputs }
    })
}

#[cfg(test)]
mod tests {
    use super::{Feed, Signal, Source};

    #[test]
    #[ignore = "слушает настоящие устройства вывода 3 с: cargo test -p aquilum-native every_output_is_heard -- --ignored --nocapture"]
    fn every_output_is_heard() {
        let (sender, signals) = std::sync::mpsc::channel();
        let devices = super::devices(Source::System, "");
        let captures: Vec<_> = devices.iter().enumerate().map(|(index, device)| super::open(device, Source::System, Feed { lane: 0, index }, sender.clone())).collect();
        std::thread::sleep(std::time::Duration::from_secs(3));
        let mut heard = vec![(0_usize, 0.0_f32); captures.len()];
        for signal in signals.try_iter() {
            if let Signal::Sound(feed, samples) = signal {
                heard[feed.index].0 += samples.len();
                heard[feed.index].1 = samples.iter().fold(heard[feed.index].1, |peak, sample| peak.max(sample.abs()));
            }
        }
        for (capture, (samples, peak)) in captures.iter().zip(heard) {
            match capture {
                Ok(capture) => eprintln!("{} — {} Гц, отсчётов {samples}, пик {peak:.3}", capture.name, capture.rate),
                Err(error) => eprintln!("не открыто: {error}"),
            }
        }
        assert!(!devices.is_empty() && captures.iter().all(Result::is_ok));
    }

    #[cfg(target_os = "linux")]
    #[test]
    #[ignore = "нужны сервер PulseAudio и pactl: cargo test -p aquilum-native one_pulseaudio_connection -- --ignored"]
    fn polling_devices_keeps_one_pulseaudio_connection() {
        for _ in 0..30 {
            super::devices(Source::Microphone, "");
            super::devices(Source::System, "");
            super::missing("pulseaudio:gone");
        }
        let clients = std::process::Command::new("pactl").args(["list", "clients"]).output().expect("pactl");
        let ours = format!("\"cpal-pulseaudio-{}\"", std::process::id());
        assert_eq!(String::from_utf8_lossy(&clients.stdout).matches(&ours).count(), 1);
    }
}
