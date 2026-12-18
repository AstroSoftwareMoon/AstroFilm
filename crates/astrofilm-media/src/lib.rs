//! # astrofilm-media
//!
//! Todo lo que toca archivos de vídeo y audio, sobre FFmpeg como proceso
//! externo (sin enlazar bibliotecas C: compila igual en Windows, macOS y Linux):
//!
//! - `probe`: propiedades de un archivo.
//! - `decode`: flujos de fotogramas, caché LRU con límite de memoria y audio.
//! - `ops`: silencios, ritmo, reencuadre, escenas, color, sonoridad, ducking.
//! - `export`: H.264, H.265, AV1, ProRes, WebM, GIF y WAV; proxies.

pub mod decode;
pub mod export;
pub mod ffmpeg;
pub mod ops;
pub mod probe;

pub use decode::{AudioCache, MediaCache};
pub use export::{ExportSettings, Preset, export};
pub use probe::probe;

use astrofilm_core::{Id, Project};
use std::path::Path;

/// Importa un archivo al proyecto (sin ponerlo en la línea de tiempo).
pub fn import(p: &mut Project, path: &Path) -> anyhow::Result<Id> {
    let a = probe(path)?;
    Ok(p.add_asset(a))
}
