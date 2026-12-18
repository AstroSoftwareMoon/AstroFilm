//! # astrofilm-core
//!
//! El corazón de AstroFilm: el modelo de proyecto (medios, pistas, clips,
//! efectos, fotogramas clave), las operaciones de edición no destructivas y el
//! historial de deshacer/rehacer. No depende de FFmpeg, ni de la interfaz, ni de
//! la red, así que todo lo que hay aquí se prueba con `cargo test` sin nada más.

pub mod edit;
pub mod history;
pub mod looks;
pub mod model;
pub mod param;
pub mod subtitles;
pub mod summary;
pub mod time;

pub use edit::EditError;
pub use history::History;
pub use model::*;
pub use param::{Easing, Keyframe, Param};
