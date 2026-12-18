//! Localizar y lanzar FFmpeg/FFprobe.

use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::OnceLock;

fn find(name: &str, env: &str) -> PathBuf {
    if let Ok(p) = std::env::var(env) {
        return PathBuf::from(p);
    }
    // Junto al ejecutable (versión portable).
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        for cand in [
            dir.join(name),
            dir.join(format!("{name}.exe")),
            dir.join("ffmpeg").join(name),
        ] {
            if cand.is_file() {
                return cand;
            }
        }
    }
    PathBuf::from(name)
}

pub fn ffmpeg() -> &'static PathBuf {
    static P: OnceLock<PathBuf> = OnceLock::new();
    P.get_or_init(|| find("ffmpeg", "ASTROFILM_FFMPEG"))
}

pub fn ffprobe() -> &'static PathBuf {
    static P: OnceLock<PathBuf> = OnceLock::new();
    P.get_or_init(|| find("ffprobe", "ASTROFILM_FFPROBE"))
}

/// Comando de FFmpeg silencioso y sin interacción.
pub fn cmd() -> Command {
    let mut c = Command::new(ffmpeg());
    c.args(["-hide_banner", "-loglevel", "error", "-nostdin"]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    c
}

/// ¿Está FFmpeg disponible? Devuelve su versión.
pub fn version() -> Option<String> {
    let out = Command::new(ffmpeg())
        .arg("-version")
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    let s = String::from_utf8_lossy(&out.stdout);
    s.lines()
        .next()
        .map(|l| l.split_whitespace().take(3).collect::<Vec<_>>().join(" "))
}

/// ¿Admite este FFmpeg el codificador `name`?
pub fn has_encoder(name: &str) -> bool {
    static LIST: OnceLock<String> = OnceLock::new();
    let l = LIST.get_or_init(|| {
        Command::new(ffmpeg())
            .args(["-hide_banner", "-encoders"])
            .stderr(Stdio::null())
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
            .unwrap_or_default()
    });
    l.lines()
        .any(|line| line.split_whitespace().nth(1) == Some(name))
}
