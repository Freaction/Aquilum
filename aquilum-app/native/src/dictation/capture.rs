use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Device, DeviceId, ErrorKind, FromSample, SampleFormat, SizedSample, Stream, StreamConfig};
use std::sync::mpsc::Sender;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Microphone,
    System,
}

impl Source {
    pub const CHOICES: &'static [&'static str] = if crate::system::DESKTOP { &["microphone", "system", "both"] } else { &["microphone"] };

    pub fn key(saved: &str) -> &'static str {
        Self::CHOICES.iter().copied().find(|key| *key == saved).unwrap_or("microphone")
    }

    pub fn mode_label(key: &str) -> String {
        crate::i18n::t(&format!("settings.dictation.source.{key}"))
    }

    pub fn chosen(key: &str) -> Vec<Source> {
        match Self::key(key) {
            "system" => vec![Source::System],
            "both" => vec![Source::Microphone, Source::System],
            _ => vec![Source::Microphone],
        }
    }

    pub fn label(self) -> String {
        crate::i18n::t(match self {
            Source::Microphone => "settings.dictation.source.microphone",
            Source::System => "settings.dictation.source.system",
        })
    }
}

pub(super) struct Capture {
    _stream: Stream,
    pub(super) rate: u32,
    pub(super) device: DeviceId,
}

pub(super) enum Signal {
    Sound(usize, Vec<f32>),
    Broken(usize),
}

pub(super) fn wanted(source: Source, microphone: &str) -> Option<DeviceId> {
    device(&cpal::default_host(), source, microphone)?.id().ok()
}

fn device(host: &cpal::Host, source: Source, microphone: &str) -> Option<Device> {
    match source {
        Source::Microphone => microphone.parse().ok().and_then(|id| host.device_by_id(&id)).or_else(|| host.default_input_device()),
        Source::System => playback(host),
    }
}

pub(super) fn open(source: Source, microphone: &str, lane: usize, samples: Sender<Signal>) -> Result<Capture, String> {
    let device = device(&cpal::default_host(), source, microphone).ok_or("no audio device")?;
    let id = device.id().map_err(|error| error.to_string())?;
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
        SampleFormat::F32 => build::<f32>(&device, config, channels, lane, samples),
        SampleFormat::I16 => build::<i16>(&device, config, channels, lane, samples),
        SampleFormat::I32 => build::<i32>(&device, config, channels, lane, samples),
        SampleFormat::U16 => build::<u16>(&device, config, channels, lane, samples),
        other => Err(format!("unsupported sample format {other}")),
    }?;
    stream.play().map_err(|error| error.to_string())?;
    Ok(Capture { _stream: stream, rate, device: id })
}

#[cfg(target_os = "linux")]
fn playback(_: &cpal::Host) -> Option<Device> {
    let pulse = cpal::host_from_id(cpal::HostId::PulseAudio).ok()?;
    let monitor = format!("{}.monitor", pulse.default_output_device()?.id().ok()?).parse().ok()?;
    pulse.device_by_id(&monitor)
}

#[cfg(not(target_os = "linux"))]
fn playback(host: &cpal::Host) -> Option<Device> {
    host.default_output_device()
}

fn build<T: SizedSample>(device: &Device, config: StreamConfig, channels: usize, lane: usize, samples: Sender<Signal>) -> Result<Stream, String>
where
    f32: FromSample<T>,
{
    let broken = samples.clone();
    let data = move |data: &[T], _: &cpal::InputCallbackInfo| {
        let mono = data.chunks(channels).map(|frame| frame.iter().map(|&sample| f32::from_sample_(sample)).sum::<f32>() / frame.len() as f32);
        let _ = samples.send(Signal::Sound(lane, mono.collect()));
    };
    let error = move |error: cpal::Error| match error.kind() {
        ErrorKind::DeviceNotAvailable | ErrorKind::StreamInvalidated => {
            let _ = broken.send(Signal::Broken(lane));
        }
        _ => report!("запись звука: {error}"),
    };
    device.build_input_stream(config, data, error, None).map_err(|error| error.to_string())
}
