//! # astrofilm-render
//!
//! Motor de render de AstroFilm, en Rust puro y paralelo con `rayon`:
//! - Composición por capas con modos de fusión y alfa premultiplicado.
//! - Transformaciones animadas (posición, escala, rotación, recorte).
//! - Color (exposición, balance, lift/gamma/gain, contraste, saturación,
//!   vivacidad), LUT 3D `.cube`, croma, desenfoque, enfoque, viñeta, grano…
//! - Títulos con la tipografía Outfit, degradados y animaciones (karaoke).
//! - Transiciones, incluida «Eclipse», la propia de la marca.
//! - Mezcla de audio con volumen animado y limitador.

pub mod audio;
pub mod compositor;
pub mod effects;
pub mod frame;
pub mod text;

pub use audio::{AudioSource, NoAudio, Pcm, mix};
pub use compositor::{FrameSource, NoMedia, RenderOptions, render, transition};
pub use frame::Frame;
