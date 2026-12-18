//! Exportación: el compositor pinta cada fotograma y FFmpeg codifica.

use crate::decode::{AudioCache, MediaCache};
use crate::ffmpeg;
use anyhow::{Context, Result, bail};
use astrofilm_core::{FormatVariant, Project};
use astrofilm_render::{RenderOptions, render};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Stdio;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Preset {
    /// H.264 + AAC en MP4: lo que acepta todo el mundo.
    H264,
    /// H.265/HEVC: la mitad de tamaño con la misma calidad.
    H265,
    /// AV1 (SVT-AV1 o libaom si están).
    Av1,
    /// ProRes 422 HQ para seguir editando o entregar a postproducción.
    ProRes,
    /// VP9 + Opus en WebM.
    WebM,
    /// GIF animado con paleta optimizada.
    Gif,
    /// Solo audio WAV.
    Wav,
}

impl Preset {
    pub const ALL: [Preset; 7] = [
        Preset::H264,
        Preset::H265,
        Preset::Av1,
        Preset::ProRes,
        Preset::WebM,
        Preset::Gif,
        Preset::Wav,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Preset::H264 => "MP4 · H.264",
            Preset::H265 => "MP4 · H.265 (HEVC)",
            Preset::Av1 => "MP4 · AV1",
            Preset::ProRes => "MOV · ProRes 422 HQ",
            Preset::WebM => "WebM · VP9",
            Preset::Gif => "GIF animado",
            Preset::Wav => "Solo audio · WAV",
        }
    }

    pub fn extension(self) -> &'static str {
        match self {
            Preset::H264 | Preset::H265 | Preset::Av1 => "mp4",
            Preset::ProRes => "mov",
            Preset::WebM => "webm",
            Preset::Gif => "gif",
            Preset::Wav => "wav",
        }
    }

    pub fn parse(s: &str) -> Option<Preset> {
        Some(match s.to_lowercase().as_str() {
            "h264" | "mp4" | "x264" => Preset::H264,
            "h265" | "hevc" | "x265" => Preset::H265,
            "av1" => Preset::Av1,
            "prores" | "mov" => Preset::ProRes,
            "webm" | "vp9" => Preset::WebM,
            "gif" => Preset::Gif,
            "wav" | "audio" => Preset::Wav,
            _ => return None,
        })
    }

    fn video_args(self, quality: u8) -> Vec<String> {
        // quality 0..100 → CRF.
        let q = quality.min(100) as i32;
        let crf = |lo: i32, hi: i32| (hi - (hi - lo) * q / 100).to_string();
        let v: Vec<&str> = match self {
            Preset::H264 => vec![
                "-c:v", "libx264", "-preset", "medium", "-pix_fmt", "yuv420p", "-crf",
            ],
            Preset::H265 => vec![
                "-c:v", "libx265", "-preset", "medium", "-pix_fmt", "yuv420p", "-tag:v", "hvc1",
                "-crf",
            ],
            Preset::Av1 => {
                if ffmpeg::has_encoder("libsvtav1") {
                    vec![
                        "-c:v",
                        "libsvtav1",
                        "-preset",
                        "8",
                        "-pix_fmt",
                        "yuv420p",
                        "-crf",
                    ]
                } else {
                    vec![
                        "-c:v",
                        "libaom-av1",
                        "-cpu-used",
                        "6",
                        "-row-mt",
                        "1",
                        "-pix_fmt",
                        "yuv420p",
                        "-b:v",
                        "0",
                        "-crf",
                    ]
                }
            }
            Preset::ProRes => vec![
                "-c:v",
                "prores_ks",
                "-profile:v",
                "3",
                "-pix_fmt",
                "yuv422p10le",
            ],
            Preset::WebM => vec![
                "-c:v",
                "libvpx-vp9",
                "-row-mt",
                "1",
                "-b:v",
                "0",
                "-pix_fmt",
                "yuv420p",
                "-crf",
            ],
            Preset::Gif | Preset::Wav => vec![],
        };
        let mut v: Vec<String> = v.into_iter().map(String::from).collect();
        match self {
            Preset::H264 => v.push(crf(14, 30)),
            Preset::H265 => v.push(crf(16, 32)),
            Preset::Av1 => v.push(crf(20, 45)),
            Preset::WebM => v.push(crf(18, 42)),
            _ => {}
        }
        v
    }

    fn audio_args(self) -> Vec<&'static str> {
        match self {
            Preset::H264 | Preset::H265 | Preset::Av1 => vec!["-c:a", "aac", "-b:a", "192k"],
            Preset::ProRes => vec!["-c:a", "pcm_s16le"],
            Preset::WebM => vec!["-c:a", "libopus", "-b:a", "160k"],
            Preset::Wav => vec!["-c:a", "pcm_s16le"],
            Preset::Gif => vec![],
        }
    }
}

#[derive(Debug, Clone)]
pub struct ExportSettings {
    pub path: PathBuf,
    pub preset: Preset,
    /// Formato alternativo (vertical, cuadrado…) con reencuadre.
    pub variant: Option<FormatVariant>,
    /// Ancho máximo (por defecto, el del proyecto o del formato).
    pub max_width: Option<u32>,
    /// Calidad 0..100.
    pub quality: u8,
    /// Tramo `(inicio, fin)`; por defecto, todo.
    pub range: Option<(f64, f64)>,
}

impl ExportSettings {
    pub fn new(path: impl Into<PathBuf>, preset: Preset) -> Self {
        Self {
            path: path.into(),
            preset,
            variant: None,
            max_width: None,
            quality: 70,
            range: None,
        }
    }
}

/// Escribe un WAV PCM 16 bits estéreo.
pub fn write_wav(path: &Path, samples: &[f32], rate: u32) -> Result<()> {
    let mut f = std::io::BufWriter::new(std::fs::File::create(path)?);
    let data_len = (samples.len() * 2) as u32;
    f.write_all(b"RIFF")?;
    f.write_all(&(36 + data_len).to_le_bytes())?;
    f.write_all(b"WAVEfmt ")?;
    f.write_all(&16u32.to_le_bytes())?;
    f.write_all(&1u16.to_le_bytes())?;
    f.write_all(&2u16.to_le_bytes())?;
    f.write_all(&rate.to_le_bytes())?;
    f.write_all(&(rate * 4).to_le_bytes())?;
    f.write_all(&4u16.to_le_bytes())?;
    f.write_all(&16u16.to_le_bytes())?;
    f.write_all(b"data")?;
    f.write_all(&data_len.to_le_bytes())?;
    for s in samples {
        f.write_all(&((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes())?;
    }
    Ok(())
}

/// Progreso: (fotograma, total). Devolver `false` cancela.
pub type Progress<'a> = &'a mut dyn FnMut(u64, u64) -> bool;

pub fn export(
    p: &Project,
    s: &ExportSettings,
    frames: &MediaCache,
    audio: &AudioCache,
    progress: Progress,
) -> Result<()> {
    let (t0, t1) = s.range.unwrap_or((0.0, p.duration()));
    if t1 - t0 <= 0.0 {
        bail!("no hay nada que exportar: la línea de tiempo está vacía");
    }
    if let Some(dir) = s.path.parent()
        && !dir.as_os_str().is_empty()
    {
        std::fs::create_dir_all(dir)?;
    }
    let rate = p.settings.sample_rate;
    // 1) Audio mezclado a un WAV temporal.
    static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let wav = std::env::temp_dir().join(format!("astrofilm-{}-{n}.wav", std::process::id()));
    let mix = astrofilm_render::mix(
        p,
        t0,
        ((t1 - t0) * rate as f64).ceil() as usize,
        rate,
        audio,
    );
    write_wav(&wav, &mix, rate)?;
    if s.preset == Preset::Wav {
        let st = ffmpeg::cmd()
            .arg("-y")
            .arg("-i")
            .arg(&wav)
            .args(s.preset.audio_args())
            .arg(&s.path)
            .status()?;
        let _ = std::fs::remove_file(&wav);
        if !st.success() {
            bail!("FFmpeg falló al escribir el audio");
        }
        progress(1, 1);
        return Ok(());
    }

    // 2) Vídeo: fotograma a fotograma por una tubería.
    let mut opts = match &s.variant {
        Some(v) => RenderOptions::for_variant(p, v, s.max_width.unwrap_or(v.width)),
        None => RenderOptions::for_project(p, s.max_width.unwrap_or(p.settings.width)),
    };
    if s.preset == Preset::Gif {
        let w = opts.width.min(640);
        let h = (opts.height as f64 * w as f64 / opts.width as f64).round() as u32 & !1;
        opts.width = w;
        opts.height = h.max(2);
    }
    let fps = if s.preset == Preset::Gif {
        p.settings.fps.min(15.0)
    } else {
        p.settings.fps
    };
    let total = ((t1 - t0) * fps).round().max(1.0) as u64;

    let mut c = ffmpeg::cmd();
    c.arg("-y");
    c.args(["-f", "rawvideo", "-pix_fmt", "rgb24", "-s"])
        .arg(format!("{}x{}", opts.width, opts.height));
    c.arg("-r").arg(format!("{fps}"));
    c.args(["-i", "-"]);
    if s.preset == Preset::Gif {
        c.args([
            "-vf",
            "split[a][b];[a]palettegen=stats_mode=diff[p];[b][p]paletteuse=dither=sierra2_4a",
        ]);
    } else {
        c.arg("-i").arg(&wav);
        c.args(["-map", "0:v", "-map", "1:a"]);
        c.args(s.preset.video_args(s.quality));
        c.args(s.preset.audio_args());
        c.arg("-shortest");
        if s.preset.extension() == "mp4" || s.preset.extension() == "mov" {
            c.args(["-movflags", "+faststart"]);
        }
        c.args(["-metadata", "encoder=AstroFilm"]);
    }
    c.arg(&s.path);
    c.stdin(Stdio::piped())
        .stderr(Stdio::piped())
        .stdout(Stdio::null());
    let mut child = c.spawn().context("no se pudo lanzar FFmpeg")?;
    let mut stdin = child.stdin.take().unwrap();
    let bg = p.settings.background.0;
    let mut cancelled = false;
    for i in 0..total {
        let t = t0 + i as f64 / fps;
        let f = render(p, t, &opts, frames);
        let rgb = f.to_rgb8_over([bg[0], bg[1], bg[2]]);
        if stdin.write_all(&rgb).is_err() {
            break;
        }
        if !progress(i + 1, total) {
            cancelled = true;
            break;
        }
    }
    drop(stdin);
    let out = child.wait_with_output()?;
    let _ = std::fs::remove_file(&wav);
    if cancelled {
        let _ = std::fs::remove_file(&s.path);
        bail!("exportación cancelada");
    }
    if !out.status.success() {
        bail!(
            "FFmpeg falló: {}",
            String::from_utf8_lossy(&out.stderr)
                .lines()
                .last()
                .unwrap_or("error desconocido")
        );
    }
    Ok(())
}

/// Crea un proxy 540p ligero para editar con fluidez en equipos modestos.
pub fn make_proxy(src: &Path, dir: &Path) -> Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    let stem = src
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "proxy".into());
    let out = dir.join(format!("{stem}.proxy.mp4"));
    let st = ffmpeg::cmd()
        .arg("-y")
        .arg("-i")
        .arg(src)
        .args([
            "-vf",
            "scale=-2:540",
            "-c:v",
            "libx264",
            "-preset",
            "veryfast",
            "-crf",
            "24",
            "-g",
            "15",
            "-c:a",
            "aac",
            "-b:a",
            "128k",
        ])
        .arg(&out)
        .status()?;
    if !st.success() {
        bail!("no se pudo crear el proxy de «{}»", src.display());
    }
    Ok(out)
}
