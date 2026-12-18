//! Proyecto de demostración: genera medios sintéticos con FFmpeg (sin
//! derechos de autor) para probar AstroFilm sin tener nada a mano.

use anyhow::{Result, bail};
use astrofilm_core::Project;
use astrofilm_media::ffmpeg;
use std::path::{Path, PathBuf};

fn run(args: &[&str]) -> Result<()> {
    let st = ffmpeg::cmd().arg("-y").args(args).status()?;
    if !st.success() {
        bail!("FFmpeg falló generando la demo");
    }
    Ok(())
}

pub fn demo_dir() -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("astrofilm")
        .join("demo")
}

pub fn generate(dir: &Path) -> Result<()> {
    std::fs::create_dir_all(dir)?;
    let p = |n: &str| dir.join(n).to_string_lossy().into_owned();
    if !dir.join("nebulosa.mp4").exists() {
        run(&[
            "-f",
            "lavfi",
            "-i",
            "gradients=s=1280x720:r=30:d=8:speed=0.02:c0=0x2a0050:c1=0x7a00ff:c2=0xff0aa0:c3=0x08001a:n=4:type=radial",
            "-f",
            "lavfi",
            "-i",
            "anoisesrc=d=8:c=pink:a=0.02",
            "-c:v",
            "libx264",
            "-pix_fmt",
            "yuv420p",
            "-crf",
            "20",
            "-c:a",
            "aac",
            "-shortest",
            &p("nebulosa.mp4"),
        ])?;
    }
    if !dir.join("orbita.mp4").exists() {
        run(&[
            "-f",
            "lavfi",
            "-i",
            "mandelbrot=s=1280x720:r=30:start_scale=3:end_scale=0.6:end_pts=200:outer=normalized_iteration_count",
            "-t",
            "8",
            "-vf",
            "hue=h=280:s=1.3,eq=saturation=1.4",
            "-c:v",
            "libx264",
            "-pix_fmt",
            "yuv420p",
            "-crf",
            "20",
            &p("orbita.mp4"),
        ])?;
    }
    if !dir.join("ciudad.mp4").exists() {
        run(&[
            "-f",
            "lavfi",
            "-i",
            "life=s=320x180:r=30:mold=10:life_color=#ff0aa0:death_color=#12002a:mold_color=#7a00ff:ratio=0.2",
            "-t",
            "8",
            "-vf",
            "scale=1280:720:flags=neighbor",
            "-c:v",
            "libx264",
            "-pix_fmt",
            "yuv420p",
            "-crf",
            "20",
            &p("ciudad.mp4"),
        ])?;
    }
    if !dir.join("musica.wav").exists() {
        let expr = "0.9*sin(2*PI*(55+90*exp(-mod(t,0.5)*30))*t)*exp(-mod(t,0.5)*9) + 0.25*sin(2*PI*55*t)*(0.6+0.4*sin(2*PI*0.25*t)) + 0.08*(random(0)-0.5)*exp(-mod(t+0.25,0.5)*40)";
        run(&[
            "-f",
            "lavfi",
            "-i",
            &format!("aevalsrc='{expr}|{expr}':s=48000:d=24"),
            "-af",
            "volume=0.6",
            &p("musica.wav"),
        ])?;
    }
    if !dir.join("presentador.mp4").exists() {
        // Voz sintética con pausas (flite). Si este FFmpeg no tiene flite, tono con pausas.
        let voice = run(&[
            "-f",
            "lavfi",
            "-i",
            "flite=text='Welcome to Astro Film. The video editor written in Rust, with artificial intelligence.':voice=slt",
            "-af",
            "apad=pad_dur=1.2,aresample=48000",
            &p("voz.wav"),
        ]);
        if voice.is_err() {
            run(&[
                "-f",
                "lavfi",
                "-i",
                "sine=f=220:d=6",
                "-af",
                "volume=enable='between(t,2,3.5)':volume=0",
                &p("voz.wav"),
            ])?;
        }
        run(&[
            "-f",
            "lavfi",
            "-i",
            "testsrc2=s=1280x720:r=30:d=8",
            "-i",
            &p("voz.wav"),
            "-vf",
            "hue=h=260:s=0.8",
            "-c:v",
            "libx264",
            "-pix_fmt",
            "yuv420p",
            "-crf",
            "20",
            "-c:a",
            "aac",
            "-shortest",
            &p("presentador.mp4"),
        ])?;
    }
    Ok(())
}

/// Crea el proyecto de demostración con todo colocado.
pub fn project(dir: &Path) -> Result<Project> {
    generate(dir)?;
    let mut p = Project::new("Demo AstroFilm");
    p.settings.width = 1280;
    p.settings.height = 720;
    for f in [
        "presentador.mp4",
        "nebulosa.mp4",
        "orbita.mp4",
        "ciudad.mp4",
        "musica.wav",
    ] {
        let id = astrofilm_media::import(&mut p, &dir.join(f))?;
        p.append_asset(id, None)?;
    }
    Ok(p)
}
