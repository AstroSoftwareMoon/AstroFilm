//! El modelo de proyecto. Se guarda como JSON legible (`.astrofilm`), pensado
//! para poder versionarse con git y para que una IA lo entienda sin trucos.

use crate::param::Param;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub type Id = u64;

pub const FORMAT_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Rgba(pub [f32; 4]);

impl Rgba {
    pub const BLACK: Rgba = Rgba([0.0, 0.0, 0.0, 1.0]);
    pub const WHITE: Rgba = Rgba([1.0, 1.0, 1.0, 1.0]);
    /// Magenta de la marca Astro (#ff0aa0).
    pub const ASTRO_PINK: Rgba = Rgba([1.0, 0.039, 0.627, 1.0]);
    /// Morado de la marca Astro (#7a00ff).
    pub const ASTRO_VIOLET: Rgba = Rgba([0.478, 0.0, 1.0, 1.0]);

    pub fn hex(s: &str) -> Option<Rgba> {
        let s = s.trim_start_matches('#');
        let v = |i: usize| {
            u8::from_str_radix(s.get(i..i + 2)?, 16)
                .ok()
                .map(|b| b as f32 / 255.0)
        };
        match s.len() {
            6 => Some(Rgba([v(0)?, v(2)?, v(4)?, 1.0])),
            8 => Some(Rgba([v(0)?, v(2)?, v(4)?, v(6)?])),
            _ => None,
        }
    }

    pub fn to_hex(self) -> String {
        let c = |x: f32| (x.clamp(0.0, 1.0) * 255.0).round() as u8;
        format!(
            "#{:02x}{:02x}{:02x}",
            c(self.0[0]),
            c(self.0[1]),
            c(self.0[2])
        )
    }
}

// ---------------------------------------------------------------- ajustes

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProjectSettings {
    pub width: u32,
    pub height: u32,
    pub fps: f64,
    pub sample_rate: u32,
    pub background: Rgba,
    /// Ganancia general en dB (la ajusta la normalización de sonoridad).
    #[serde(default)]
    pub master_gain_db: f32,
}

impl Default for ProjectSettings {
    fn default() -> Self {
        Self {
            width: 1920,
            height: 1080,
            fps: 30.0,
            sample_rate: 48_000,
            background: Rgba::BLACK,
            master_gain_db: 0.0,
        }
    }
}

impl ProjectSettings {
    pub fn aspect(&self) -> f64 {
        self.width as f64 / self.height.max(1) as f64
    }
}

/// Un formato de salida extra de la misma línea de tiempo (idea propia:
/// "una edición, todos los formatos"). Con `reframe`, cada clip se reencuadra
/// siguiendo la zona de interés detectada.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FormatVariant {
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub reframe: bool,
}

impl FormatVariant {
    pub fn presets() -> Vec<FormatVariant> {
        vec![
            FormatVariant {
                name: "Horizontal 16:9".into(),
                width: 1920,
                height: 1080,
                reframe: false,
            },
            FormatVariant {
                name: "Vertical 9:16".into(),
                width: 1080,
                height: 1920,
                reframe: true,
            },
            FormatVariant {
                name: "Cuadrado 1:1".into(),
                width: 1080,
                height: 1080,
                reframe: true,
            },
            FormatVariant {
                name: "Retrato 4:5".into(),
                width: 1080,
                height: 1350,
                reframe: true,
            },
        ]
    }
}

// ---------------------------------------------------------------- medios

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MediaKind {
    Video,
    Audio,
    Image,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MediaAsset {
    pub id: Id,
    pub name: String,
    pub path: PathBuf,
    pub kind: MediaKind,
    /// Duración en segundos (las imágenes tienen duración infinita: se usa 3600).
    pub duration: f64,
    pub width: u32,
    pub height: u32,
    pub fps: f64,
    pub has_audio: bool,
    /// Proxy de baja resolución para editar con fluidez (opcional).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proxy: Option<PathBuf>,
    /// Pulsos detectados (segundos de la fuente), si se analizó como música.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub beats: Vec<f64>,
    /// Tempo estimado.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bpm: Option<f32>,
    /// Trayectoria de la zona de interés (t fuente, x 0..1, y 0..1) para reencuadrar.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub saliency: Vec<(f64, f32, f32)>,
    /// Transcripción palabra a palabra (t fuente).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub words: Vec<Word>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Word {
    pub start: f64,
    pub end: f64,
    pub text: String,
}

// ---------------------------------------------------------------- pistas y clips

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TrackKind {
    Video,
    Audio,
    /// Títulos y subtítulos, siempre encima.
    Text,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Track {
    pub id: Id,
    pub name: String,
    pub kind: TrackKind,
    #[serde(default)]
    pub muted: bool,
    #[serde(default)]
    pub locked: bool,
    #[serde(default)]
    pub hidden: bool,
    #[serde(default)]
    pub volume_db: f32,
    pub clips: Vec<Clip>,
}

impl Track {
    pub fn sort(&mut self) {
        self.clips.sort_by(|a, b| a.start.total_cmp(&b.start));
    }

    pub fn end(&self) -> f64 {
        self.clips.iter().map(|c| c.end()).fold(0.0, f64::max)
    }

    pub fn clip_at(&self, t: f64) -> Option<&Clip> {
        self.clips.iter().find(|c| c.contains(t))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum BlendMode {
    #[default]
    Normal,
    Add,
    Screen,
    Multiply,
    Overlay,
    Lighten,
    Darken,
}

impl BlendMode {
    pub const ALL: [BlendMode; 7] = [
        BlendMode::Normal,
        BlendMode::Add,
        BlendMode::Screen,
        BlendMode::Multiply,
        BlendMode::Overlay,
        BlendMode::Lighten,
        BlendMode::Darken,
    ];
    pub fn label(self) -> &'static str {
        match self {
            BlendMode::Normal => "Normal",
            BlendMode::Add => "Sumar",
            BlendMode::Screen => "Trama",
            BlendMode::Multiply => "Multiplicar",
            BlendMode::Overlay => "Superponer",
            BlendMode::Lighten => "Aclarar",
            BlendMode::Darken => "Oscurecer",
        }
    }
}

/// Posición, escala, rotación y recorte. Todo animable.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Transform {
    /// Desplazamiento en píxeles del lienzo desde el centro.
    pub x: Param,
    pub y: Param,
    /// 1.0 = encajar en el lienzo.
    pub scale: Param,
    /// Grados.
    pub rotation: Param,
    /// Recorte en fracción del tamaño de la fuente (0..0.5).
    #[serde(default)]
    pub crop_left: f32,
    #[serde(default)]
    pub crop_right: f32,
    #[serde(default)]
    pub crop_top: f32,
    #[serde(default)]
    pub crop_bottom: f32,
    /// Rellenar el lienzo (recortar sobrante) en lugar de encajar.
    #[serde(default)]
    pub fill: bool,
}

impl Default for Transform {
    fn default() -> Self {
        Self {
            x: Param::new(0.0),
            y: Param::new(0.0),
            scale: Param::new(1.0),
            rotation: Param::new(0.0),
            crop_left: 0.0,
            crop_right: 0.0,
            crop_top: 0.0,
            crop_bottom: 0.0,
            fill: false,
        }
    }
}

/// Corrección de color primaria (estilo rueda lift/gamma/gain).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Grade {
    /// Pasos de exposición (EV).
    pub exposure: f32,
    pub contrast: f32,
    pub saturation: f32,
    /// -1 frío .. 1 cálido.
    pub temperature: f32,
    /// -1 verde .. 1 magenta.
    pub tint: f32,
    pub lift: [f32; 3],
    pub gamma: [f32; 3],
    pub gain: [f32; 3],
    #[serde(default)]
    pub highlights: f32,
    #[serde(default)]
    pub shadows: f32,
    /// Saturación de colores apagados, protegiendo los ya saturados.
    #[serde(default)]
    pub vibrance: f32,
}

impl Default for Grade {
    fn default() -> Self {
        Self {
            exposure: 0.0,
            contrast: 1.0,
            saturation: 1.0,
            temperature: 0.0,
            tint: 0.0,
            lift: [0.0; 3],
            gamma: [1.0; 3],
            gain: [1.0; 3],
            highlights: 0.0,
            shadows: 0.0,
            vibrance: 0.0,
        }
    }
}

impl Grade {
    pub fn is_identity(&self) -> bool {
        *self == Grade::default()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Effect {
    /// Corrección de color.
    Grade(Grade),
    /// LUT 3D `.cube` con intensidad.
    Lut {
        path: PathBuf,
        strength: f32,
    },
    /// Desenfoque gaussiano aproximado (radio en píxeles del lienzo).
    Blur {
        radius: Param,
    },
    Sharpen {
        amount: f32,
    },
    /// Croma (pantalla verde/azul).
    ChromaKey {
        color: Rgba,
        tolerance: f32,
        softness: f32,
        spill: f32,
    },
    Vignette {
        amount: f32,
        softness: f32,
    },
    /// Igualar color: ganancia y desplazamiento por canal calculados a partir de un clip de referencia.
    ColorMatch {
        gain: [f32; 3],
        offset: [f32; 3],
    },
    Pixelate {
        size: f32,
    },
    /// Aberración cromática / glitch.
    Chromatic {
        amount: f32,
    },
    /// Grano de película.
    Grain {
        amount: f32,
    },
    Mirror {
        horizontal: bool,
        vertical: bool,
    },
}

impl Effect {
    pub fn label(&self) -> &'static str {
        match self {
            Effect::Grade(_) => "Color",
            Effect::Lut { .. } => "LUT",
            Effect::Blur { .. } => "Desenfoque",
            Effect::Sharpen { .. } => "Enfoque",
            Effect::ChromaKey { .. } => "Croma",
            Effect::Vignette { .. } => "Viñeta",
            Effect::ColorMatch { .. } => "Igualar color",
            Effect::Pixelate { .. } => "Pixelar",
            Effect::Chromatic { .. } => "Aberración",
            Effect::Grain { .. } => "Grano",
            Effect::Mirror { .. } => "Espejo",
        }
    }

    /// Catálogo para el panel de efectos.
    pub fn catalog() -> Vec<Effect> {
        vec![
            Effect::Grade(Grade::default()),
            Effect::Blur {
                radius: Param::new(8.0),
            },
            Effect::Sharpen { amount: 0.5 },
            Effect::ChromaKey {
                color: Rgba([0.0, 1.0, 0.0, 1.0]),
                tolerance: 0.25,
                softness: 0.1,
                spill: 0.5,
            },
            Effect::Vignette {
                amount: 0.5,
                softness: 0.5,
            },
            Effect::Pixelate { size: 16.0 },
            Effect::Chromatic { amount: 4.0 },
            Effect::Grain { amount: 0.08 },
            Effect::Mirror {
                horizontal: true,
                vertical: false,
            },
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TransitionKind {
    Crossfade,
    DipToBlack,
    DipToWhite,
    WipeLeft,
    WipeUp,
    SlideLeft,
    Zoom,
    /// Transición propia de la marca: una luna creciente que eclipsa el plano anterior.
    Eclipse,
    Blur,
}

impl TransitionKind {
    pub const ALL: [TransitionKind; 9] = [
        TransitionKind::Crossfade,
        TransitionKind::DipToBlack,
        TransitionKind::DipToWhite,
        TransitionKind::WipeLeft,
        TransitionKind::WipeUp,
        TransitionKind::SlideLeft,
        TransitionKind::Zoom,
        TransitionKind::Eclipse,
        TransitionKind::Blur,
    ];
    pub fn label(self) -> &'static str {
        match self {
            TransitionKind::Crossfade => "Fundido cruzado",
            TransitionKind::DipToBlack => "Fundido a negro",
            TransitionKind::DipToWhite => "Fundido a blanco",
            TransitionKind::WipeLeft => "Cortinilla",
            TransitionKind::WipeUp => "Cortinilla vertical",
            TransitionKind::SlideLeft => "Deslizar",
            TransitionKind::Zoom => "Zoom",
            TransitionKind::Eclipse => "Eclipse",
            TransitionKind::Blur => "Desenfoque",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        let s = s.to_lowercase();
        Some(match s.as_str() {
            "crossfade" | "fundido" | "fundido cruzado" | "dissolve" => TransitionKind::Crossfade,
            "dip_to_black" | "negro" | "fundido a negro" => TransitionKind::DipToBlack,
            "dip_to_white" | "blanco" | "fundido a blanco" => TransitionKind::DipToWhite,
            "wipe_left" | "wipe" | "cortinilla" => TransitionKind::WipeLeft,
            "wipe_up" => TransitionKind::WipeUp,
            "slide_left" | "slide" | "deslizar" => TransitionKind::SlideLeft,
            "zoom" => TransitionKind::Zoom,
            "eclipse" | "luna" => TransitionKind::Eclipse,
            "blur" | "desenfoque" => TransitionKind::Blur,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Transition {
    pub kind: TransitionKind,
    pub duration: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum TextAnim {
    #[default]
    None,
    Fade,
    /// Letra a letra.
    Typewriter,
    SlideUp,
    Pop,
    /// Resalta la palabra que suena (subtítulos tipo karaoke).
    Karaoke,
}

impl TextAnim {
    pub const ALL: [TextAnim; 6] = [
        TextAnim::None,
        TextAnim::Fade,
        TextAnim::Typewriter,
        TextAnim::SlideUp,
        TextAnim::Pop,
        TextAnim::Karaoke,
    ];
    pub fn label(self) -> &'static str {
        match self {
            TextAnim::None => "Ninguna",
            TextAnim::Fade => "Fundido",
            TextAnim::Typewriter => "Máquina de escribir",
            TextAnim::SlideUp => "Subir",
            TextAnim::Pop => "Pop",
            TextAnim::Karaoke => "Karaoke",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TextStyle {
    pub size: f32,
    pub color: Rgba,
    /// Si existe, degradado horizontal de `color` a `color2`.
    #[serde(default)]
    pub color2: Option<Rgba>,
    pub outline: f32,
    pub outline_color: Rgba,
    pub shadow: bool,
    /// Caja de fondo detrás del texto.
    #[serde(default)]
    pub background: Option<Rgba>,
    /// Posición vertical (0 arriba .. 1 abajo).
    pub y: f32,
    #[serde(default)]
    pub bold: bool,
    #[serde(default)]
    pub anim: TextAnim,
}

impl Default for TextStyle {
    fn default() -> Self {
        Self {
            size: 96.0,
            color: Rgba::WHITE,
            color2: None,
            outline: 0.0,
            outline_color: Rgba::BLACK,
            shadow: true,
            background: None,
            y: 0.5,
            bold: true,
            anim: TextAnim::Fade,
        }
    }
}

impl TextStyle {
    pub fn subtitle() -> Self {
        Self {
            size: 64.0,
            color: Rgba::WHITE,
            color2: None,
            outline: 4.0,
            outline_color: Rgba::BLACK,
            shadow: true,
            background: None,
            y: 0.82,
            bold: true,
            anim: TextAnim::Karaoke,
        }
    }

    /// El estilo de la marca: degradado morado → magenta.
    pub fn astro() -> Self {
        Self {
            color: Rgba::ASTRO_VIOLET,
            color2: Some(Rgba::ASTRO_PINK),
            size: 120.0,
            ..Self::default()
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ClipSource {
    Media {
        asset: Id,
    },
    Text {
        text: String,
        style: TextStyle,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        words: Vec<Word>,
    },
    Color {
        color: Rgba,
    },
    /// Capa de ajuste: aplica sus efectos a todo lo que hay debajo.
    Adjustment,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Clip {
    pub id: Id,
    pub name: String,
    pub source: ClipSource,
    /// Inicio en la línea de tiempo (s).
    pub start: f64,
    /// Punto de entrada en la fuente (s).
    pub in_point: f64,
    /// Duración en la línea de tiempo (s).
    pub duration: f64,
    #[serde(default = "one")]
    pub speed: f64,
    #[serde(default)]
    pub reversed: bool,
    #[serde(default)]
    pub transform: Transform,
    #[serde(default = "opaque")]
    pub opacity: Param,
    #[serde(default)]
    pub blend: BlendMode,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub effects: Vec<Effect>,
    #[serde(default = "zero_param")]
    pub volume_db: Param,
    #[serde(default)]
    pub fade_in: f64,
    #[serde(default)]
    pub fade_out: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transition_in: Option<Transition>,
    /// Silenciar el audio de un clip de vídeo.
    #[serde(default)]
    pub mute_audio: bool,
    /// Etiqueta de color en la línea de tiempo.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<Rgba>,
}

fn one() -> f64 {
    1.0
}
fn opaque() -> Param {
    Param::new(1.0)
}
fn zero_param() -> Param {
    Param::new(0.0)
}

impl Clip {
    pub fn new(
        id: Id,
        name: impl Into<String>,
        source: ClipSource,
        start: f64,
        in_point: f64,
        duration: f64,
    ) -> Self {
        Self {
            id,
            name: name.into(),
            source,
            start,
            in_point,
            duration,
            speed: 1.0,
            reversed: false,
            transform: Transform::default(),
            opacity: Param::new(1.0),
            blend: BlendMode::Normal,
            effects: Vec::new(),
            volume_db: Param::new(0.0),
            fade_in: 0.0,
            fade_out: 0.0,
            transition_in: None,
            mute_audio: false,
            label: None,
        }
    }

    pub fn end(&self) -> f64 {
        self.start + self.duration
    }

    pub fn contains(&self, t: f64) -> bool {
        t >= self.start && t < self.end()
    }

    /// Tiempo local del clip (0..duration).
    pub fn local(&self, t: f64) -> f64 {
        t - self.start
    }

    /// Tiempo en la fuente para un instante de la línea de tiempo.
    pub fn source_time(&self, t: f64) -> f64 {
        let local = (t - self.start).clamp(0.0, self.duration);
        if self.reversed {
            self.in_point + (self.duration - local) * self.speed
        } else {
            self.in_point + local * self.speed
        }
    }

    /// Instante de la línea de tiempo que corresponde a un tiempo de la fuente.
    pub fn timeline_time(&self, source_t: f64) -> f64 {
        let local = (source_t - self.in_point) / self.speed.max(1e-6);
        if self.reversed {
            self.start + self.duration - local
        } else {
            self.start + local
        }
    }

    /// Fin en la fuente.
    pub fn out_point(&self) -> f64 {
        self.in_point + self.duration * self.speed
    }

    pub fn asset(&self) -> Option<Id> {
        match self.source {
            ClipSource::Media { asset } => Some(asset),
            _ => None,
        }
    }

    pub fn text(&self) -> Option<&str> {
        match &self.source {
            ClipSource::Text { text, .. } => Some(text),
            _ => None,
        }
    }

    pub fn grade_mut(&mut self) -> &mut Grade {
        if !self.effects.iter().any(|e| matches!(e, Effect::Grade(_))) {
            self.effects.insert(0, Effect::Grade(Grade::default()));
        }
        self.effects
            .iter_mut()
            .find_map(|e| {
                if let Effect::Grade(g) = e {
                    Some(g)
                } else {
                    None
                }
            })
            .expect("grade inserted")
    }

    pub fn grade(&self) -> Option<&Grade> {
        self.effects.iter().find_map(|e| {
            if let Effect::Grade(g) = e {
                Some(g)
            } else {
                None
            }
        })
    }

    /// Opacidad multiplicada por los fundidos de entrada/salida.
    pub fn fade_factor(&self, t: f64) -> f32 {
        let l = self.local(t);
        let mut f = 1.0f64;
        if self.fade_in > 0.0 {
            f = f.min(l / self.fade_in);
        }
        if self.fade_out > 0.0 {
            f = f.min((self.duration - l) / self.fade_out);
        }
        f.clamp(0.0, 1.0) as f32
    }
}

// ---------------------------------------------------------------- marcadores y versiones

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum MarkerKind {
    #[default]
    Note,
    Beat,
    Chapter,
    /// Marcado por la IA (sugerencia de momento destacado).
    Ai,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Marker {
    pub id: Id,
    pub time: f64,
    pub label: String,
    #[serde(default)]
    pub kind: MarkerKind,
}

/// Una versión guardada del proyecto ("órbita"): idea propia para probar
/// montajes alternativos sin duplicar archivos.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Snapshot {
    pub name: String,
    pub created_unix: u64,
    pub tracks: Vec<Track>,
    pub markers: Vec<Marker>,
    pub settings: ProjectSettings,
}

// ---------------------------------------------------------------- proyecto

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Project {
    pub format_version: u32,
    pub name: String,
    pub settings: ProjectSettings,
    pub media: Vec<MediaAsset>,
    pub tracks: Vec<Track>,
    #[serde(default)]
    pub markers: Vec<Marker>,
    #[serde(default)]
    pub snapshots: Vec<Snapshot>,
    #[serde(default = "FormatVariant::presets")]
    pub formats: Vec<FormatVariant>,
    pub next_id: Id,
}

impl Default for Project {
    fn default() -> Self {
        Project::new("Proyecto sin título")
    }
}

impl Project {
    /// Proyecto vacío con la disposición típica: V1, V2, T1, A1, A2.
    pub fn new(name: impl Into<String>) -> Self {
        let mut p = Project {
            format_version: FORMAT_VERSION,
            name: name.into(),
            settings: ProjectSettings::default(),
            media: Vec::new(),
            tracks: Vec::new(),
            markers: Vec::new(),
            snapshots: Vec::new(),
            formats: FormatVariant::presets(),
            next_id: 1,
        };
        p.add_track(TrackKind::Text, "Títulos");
        p.add_track(TrackKind::Video, "V2");
        p.add_track(TrackKind::Video, "V1");
        p.add_track(TrackKind::Audio, "A1");
        p.add_track(TrackKind::Audio, "Música");
        p
    }

    pub fn alloc_id(&mut self) -> Id {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    pub fn add_track(&mut self, kind: TrackKind, name: &str) -> Id {
        let id = self.alloc_id();
        self.tracks.push(Track {
            id,
            name: name.into(),
            kind,
            muted: false,
            locked: false,
            hidden: false,
            volume_db: 0.0,
            clips: Vec::new(),
        });
        id
    }

    pub fn duration(&self) -> f64 {
        self.tracks.iter().map(Track::end).fold(0.0, f64::max)
    }

    pub fn asset(&self, id: Id) -> Option<&MediaAsset> {
        self.media.iter().find(|m| m.id == id)
    }

    pub fn asset_mut(&mut self, id: Id) -> Option<&mut MediaAsset> {
        self.media.iter_mut().find(|m| m.id == id)
    }

    pub fn track(&self, id: Id) -> Option<&Track> {
        self.tracks.iter().find(|t| t.id == id)
    }

    pub fn track_mut(&mut self, id: Id) -> Option<&mut Track> {
        self.tracks.iter_mut().find(|t| t.id == id)
    }

    pub fn track_index(&self, id: Id) -> Option<usize> {
        self.tracks.iter().position(|t| t.id == id)
    }

    /// Primera pista de un tipo empezando por abajo (V1 antes que V2).
    pub fn main_track(&self, kind: TrackKind) -> Option<Id> {
        match kind {
            TrackKind::Video => self
                .tracks
                .iter()
                .rev()
                .find(|t| t.kind == kind)
                .map(|t| t.id),
            _ => self.tracks.iter().find(|t| t.kind == kind).map(|t| t.id),
        }
    }

    pub fn clip(&self, id: Id) -> Option<(&Track, &Clip)> {
        self.tracks
            .iter()
            .find_map(|t| t.clips.iter().find(|c| c.id == id).map(|c| (t, c)))
    }

    pub fn clip_mut(&mut self, id: Id) -> Option<&mut Clip> {
        self.tracks
            .iter_mut()
            .find_map(|t| t.clips.iter_mut().find(|c| c.id == id))
    }

    pub fn track_of_clip(&self, id: Id) -> Option<Id> {
        self.clip(id).map(|(t, _)| t.id)
    }

    pub fn all_clips(&self) -> impl Iterator<Item = (&Track, &Clip)> {
        self.tracks
            .iter()
            .flat_map(|t| t.clips.iter().map(move |c| (t, c)))
    }

    pub fn add_marker(&mut self, time: f64, label: impl Into<String>, kind: MarkerKind) -> Id {
        let id = self.alloc_id();
        self.markers.push(Marker {
            id,
            time,
            label: label.into(),
            kind,
        });
        self.markers.sort_by(|a, b| a.time.total_cmp(&b.time));
        id
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("el proyecto siempre se serializa")
    }

    pub fn from_json(s: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(s)
    }

    pub fn save(&self, path: &std::path::Path) -> std::io::Result<()> {
        let tmp = path.with_extension("astrofilm.tmp");
        std::fs::write(&tmp, self.to_json())?;
        std::fs::rename(tmp, path)
    }

    pub fn load(path: &std::path::Path) -> std::io::Result<Self> {
        let s = std::fs::read_to_string(path)?;
        Project::from_json(&s).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
    }

    /// Guarda una versión con nombre del montaje actual.
    pub fn save_snapshot(&mut self, name: impl Into<String>) {
        let created_unix = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        self.snapshots.push(Snapshot {
            name: name.into(),
            created_unix,
            tracks: self.tracks.clone(),
            markers: self.markers.clone(),
            settings: self.settings.clone(),
        });
    }

    /// Vuelve a una versión guardada (la actual se guarda antes como "Antes de restaurar").
    pub fn restore_snapshot(&mut self, index: usize) -> bool {
        let Some(s) = self.snapshots.get(index).cloned() else {
            return false;
        };
        self.save_snapshot(format!("Antes de restaurar «{}»", s.name));
        self.tracks = s.tracks;
        self.markers = s.markers;
        self.settings = s.settings;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_json() {
        let mut p = Project::new("Prueba");
        let v1 = p.main_track(TrackKind::Video).unwrap();
        let id = p.alloc_id();
        let mut c = Clip::new(
            id,
            "c",
            ClipSource::Color {
                color: Rgba::ASTRO_PINK,
            },
            0.0,
            0.0,
            2.0,
        );
        c.effects.push(Effect::Vignette {
            amount: 0.3,
            softness: 0.4,
        });
        c.transition_in = Some(Transition {
            kind: TransitionKind::Eclipse,
            duration: 0.5,
        });
        p.track_mut(v1).unwrap().clips.push(c);
        let back = Project::from_json(&p.to_json()).unwrap();
        assert_eq!(p, back);
    }

    #[test]
    fn source_time_with_speed_and_reverse() {
        let mut c = Clip::new(1, "c", ClipSource::Adjustment, 10.0, 2.0, 4.0);
        c.speed = 2.0;
        assert_eq!(c.source_time(11.0), 4.0);
        assert_eq!(c.out_point(), 10.0);
        c.reversed = true;
        assert_eq!(c.source_time(10.0), 10.0);
        assert!((c.timeline_time(c.source_time(12.5)) - 12.5).abs() < 1e-9);
    }

    #[test]
    fn hex_colors() {
        let c = Rgba::hex("#ff0aa0").unwrap();
        assert_eq!(c.to_hex(), "#ff0aa0");
    }

    #[test]
    fn snapshots_restore() {
        let mut p = Project::new("x");
        p.save_snapshot("A");
        p.tracks.clear();
        assert!(p.restore_snapshot(0));
        assert_eq!(p.tracks.len(), 5);
        assert_eq!(p.snapshots.len(), 2);
    }
}
