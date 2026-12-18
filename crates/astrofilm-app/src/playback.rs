//! Reproducción de audio en tiempo real (cpal). El reloj del audio manda:
//! la imagen sigue al sonido, como en un editor profesional.

use astrofilm_core::Project;
use astrofilm_media::AudioCache;
use std::sync::{Arc, Mutex};

pub struct Shared {
    pub project: Arc<Project>,
    pub pos: f64,
    pub playing: bool,
    pub audio: Arc<AudioCache>,
    pub end: f64,
}

pub struct Playback {
    pub shared: Arc<Mutex<Shared>>,
    #[cfg(feature = "audio")]
    _stream: Option<cpal::Stream>,
    pub device: Option<String>,
}

impl Playback {
    pub fn new(project: Arc<Project>, audio: Arc<AudioCache>) -> Self {
        let shared = Arc::new(Mutex::new(Shared {
            project,
            pos: 0.0,
            playing: false,
            audio,
            end: 0.0,
        }));
        #[cfg(feature = "audio")]
        {
            match start(shared.clone()) {
                Ok((stream, name)) => {
                    return Self {
                        shared,
                        _stream: Some(stream),
                        device: Some(name),
                    };
                }
                Err(e) => log::warn!("sin salida de audio: {e}"),
            }
            Self {
                shared,
                _stream: None,
                device: None,
            }
        }
        #[cfg(not(feature = "audio"))]
        Self {
            shared,
            device: None,
        }
    }

    pub fn has_audio(&self) -> bool {
        self.device.is_some()
    }
}

#[cfg(feature = "audio")]
fn start(shared: Arc<Mutex<Shared>>) -> anyhow::Result<(cpal::Stream, String)> {
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    let host = cpal::default_host();
    let device = host
        .default_output_device()
        .ok_or_else(|| anyhow::anyhow!("no hay dispositivo de salida"))?;
    let name = device
        .id()
        .map(|d| d.to_string())
        .unwrap_or_else(|_| "salida predeterminada".into());
    let supported = device.default_output_config()?;
    let format = supported.sample_format();
    let config: cpal::StreamConfig = supported.into();
    let stream = match format {
        cpal::SampleFormat::F32 => build::<f32>(&device, config, shared)?,
        cpal::SampleFormat::I16 => build::<i16>(&device, config, shared)?,
        cpal::SampleFormat::U16 => build::<u16>(&device, config, shared)?,
        other => anyhow::bail!("formato de audio no admitido: {other}"),
    };
    stream.play()?;
    Ok((stream, name))
}

#[cfg(feature = "audio")]
fn build<T>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    shared: Arc<Mutex<Shared>>,
) -> anyhow::Result<cpal::Stream>
where
    T: cpal::SizedSample + cpal::FromSample<f32>,
{
    use cpal::traits::DeviceTrait;
    let rate = config.sample_rate;
    let channels = config.channels as usize;
    let stream = device.build_output_stream(
        config,
        move |out: &mut [T], _| {
            let frames = out.len() / channels.max(1);
            let mut mixed: Option<Vec<f32>> = None;
            if let Ok(mut s) = shared.try_lock()
                && s.playing
            {
                let buf = astrofilm_render::mix(
                    &s.project,
                    s.pos,
                    frames,
                    rate,
                    &astrofilm_media::decode::LoadedOnly(&s.audio),
                );
                s.pos += frames as f64 / rate as f64;
                if s.pos >= s.end {
                    s.playing = false;
                }
                mixed = Some(buf);
            }
            for (i, frame) in out.chunks_mut(channels.max(1)).enumerate() {
                let (l, r) = match &mixed {
                    Some(b) => (b[i * 2], b[i * 2 + 1]),
                    None => (0.0, 0.0),
                };
                for (c, sample) in frame.iter_mut().enumerate() {
                    let v = if c % 2 == 0 { l } else { r };
                    *sample = T::from_sample(v);
                }
            }
        },
        |e| log::warn!("audio: {e}"),
        None,
    )?;
    Ok(stream)
}
