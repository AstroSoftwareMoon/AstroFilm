//! Las herramientas de edición que la IA puede usar. Son las mismas para
//! Claude, para los modelos compatibles con OpenAI/Ollama, para el copiloto
//! local y para el servidor MCP: una sola fuente de verdad.

use anyhow::{Context, Result, anyhow, bail};
use astrofilm_analysis::silence::SilenceOptions;
use astrofilm_core::summary::{timeline_json, transcript_text};
use astrofilm_core::*;
use astrofilm_media::{AudioCache, ops};
use serde_json::{Value, json};

#[derive(Debug, Clone)]
pub struct ToolSpec {
    pub name: &'static str,
    pub description: &'static str,
    pub schema: Value,
    /// ¿Modifica el proyecto?
    pub mutates: bool,
}

fn obj(props: Value, required: &[&str]) -> Value {
    json!({ "type": "object", "properties": props, "required": required, "additionalProperties": false })
}

/// Catálogo de herramientas.
pub fn specs() -> Vec<ToolSpec> {
    let t = |name, description, schema, mutates| ToolSpec {
        name,
        description,
        schema,
        mutates,
    };
    vec![
        t(
            "get_timeline",
            "Devuelve la línea de tiempo actual (pistas, clips con id, tiempos en segundos, medios, marcadores).",
            obj(json!({}), &[]),
            false,
        ),
        t(
            "get_transcript",
            "Devuelve la transcripción de lo que se dice, con tiempos de la línea de tiempo (si se transcribió).",
            obj(json!({}), &[]),
            false,
        ),
        t(
            "split",
            "Corta todas las pistas desbloqueadas en un instante.",
            obj(
                json!({"time": {"type": "number", "description": "segundos"}}),
                &["time"],
            ),
            true,
        ),
        t(
            "delete_range",
            "Borra un tramo de tiempo en todas las pistas. Con ripple=true lo posterior se adelanta para cerrar el hueco.",
            obj(
                json!({"start": {"type": "number"}, "end": {"type": "number"}, "ripple": {"type": "boolean"}}),
                &["start", "end", "ripple"],
            ),
            true,
        ),
        t(
            "delete_clip",
            "Borra un clip por id.",
            obj(
                json!({"clip_id": {"type": "integer"}, "ripple": {"type": "boolean"}}),
                &["clip_id", "ripple"],
            ),
            true,
        ),
        t(
            "move_clip",
            "Mueve un clip a otro instante (y opcionalmente a otra pista por id).",
            obj(
                json!({"clip_id": {"type": "integer"}, "start": {"type": "number"}, "track_id": {"type": "integer"}}),
                &["clip_id", "start"],
            ),
            true,
        ),
        t(
            "trim_clip",
            "Recorta un clip: nuevo inicio y/o nuevo final en la línea de tiempo.",
            obj(
                json!({"clip_id": {"type": "integer"}, "start": {"type": "number"}, "end": {"type": "number"}}),
                &["clip_id"],
            ),
            true,
        ),
        t(
            "set_speed",
            "Cambia la velocidad de un clip (0.25 = cámara lenta, 2 = el doble de rápido).",
            obj(
                json!({"clip_id": {"type": "integer"}, "speed": {"type": "number"}}),
                &["clip_id", "speed"],
            ),
            true,
        ),
        t(
            "add_title",
            "Añade un título o rótulo. style: 'astro' (degradado de la marca), 'clean', 'subtitle', 'lower_third'.",
            obj(
                json!({"text": {"type": "string"}, "start": {"type": "number"}, "duration": {"type": "number"},
                "style": {"type": "string", "enum": ["astro", "clean", "subtitle", "lower_third"]},
                "animation": {"type": "string", "enum": ["none", "fade", "typewriter", "slide_up", "pop"]}}),
                &["text", "start", "duration"],
            ),
            true,
        ),
        t(
            "add_marker",
            "Añade un marcador con nota.",
            obj(
                json!({"time": {"type": "number"}, "label": {"type": "string"}}),
                &["time", "label"],
            ),
            true,
        ),
        t(
            "apply_look",
            "Aplica un look de color a un clip o a todos (sin clip_id). Looks: astro, cine, calido, frio, bn, vintage, vivo, noche.",
            obj(
                json!({"look": {"type": "string"}, "clip_id": {"type": "integer"}}),
                &["look"],
            ),
            true,
        ),
        t(
            "color_adjust",
            "Ajusta el color de un clip o de todos: exposure (EV), contrast (1=igual), saturation (1=igual), temperature y tint (-1..1).",
            obj(
                json!({"clip_id": {"type": "integer"}, "exposure": {"type": "number"}, "contrast": {"type": "number"},
                "saturation": {"type": "number"}, "temperature": {"type": "number"}, "tint": {"type": "number"}}),
                &[],
            ),
            true,
        ),
        t(
            "add_transition",
            "Pone transiciones de entrada. Sin clip_id, entre todos los clips contiguos de la pista principal. kind: crossfade, dip_to_black, dip_to_white, wipe_left, wipe_up, slide_left, zoom, eclipse, blur.",
            obj(
                json!({"kind": {"type": "string"}, "duration": {"type": "number"}, "clip_id": {"type": "integer"}}),
                &["kind"],
            ),
            true,
        ),
        t(
            "add_effect",
            "Añade un efecto a un clip: blur, sharpen, vignette, grain, chromatic, pixelate, mirror, chroma_key.",
            obj(
                json!({"clip_id": {"type": "integer"}, "effect": {"type": "string"}, "amount": {"type": "number"}}),
                &["clip_id", "effect"],
            ),
            true,
        ),
        t(
            "set_volume",
            "Volumen de un clip en dB (0 = original, -6 = la mitad) y fundidos opcionales.",
            obj(
                json!({"clip_id": {"type": "integer"}, "db": {"type": "number"}, "fade_in": {"type": "number"}, "fade_out": {"type": "number"}}),
                &["clip_id", "db"],
            ),
            true,
        ),
        t(
            "remove_silences",
            "Quita automáticamente los silencios de la voz (y lo de encima) cerrando huecos.",
            obj(
                json!({"threshold_db": {"type": "number"}, "min_duration": {"type": "number"}, "padding": {"type": "number"}}),
                &[],
            ),
            true,
        ),
        t(
            "cut_to_beat",
            "Reajusta los cortes de la pista de vídeo principal para que caigan en los pulsos de la música. Sin beats_per_cut, cada plano conserva su duración aproximada; con él, cada plano dura exactamente esos pulsos.",
            obj(
                json!({"beats_per_cut": {"type": "integer", "minimum": 1}}),
                &[],
            ),
            true,
        ),
        t(
            "auto_reframe",
            "Analiza los vídeos para reencuadrar automáticamente a vertical/cuadrado siguiendo la acción, y añade el formato pedido.",
            obj(
                json!({"aspect": {"type": "string", "enum": ["9:16", "1:1", "4:5"]}}),
                &[],
            ),
            true,
        ),
        t(
            "normalize_loudness",
            "Ajusta la ganancia general para la sonoridad objetivo (LUFS). -14 para YouTube/Spotify, -16 podcasts, -23 TV.",
            obj(json!({"target_lufs": {"type": "number"}}), &[]),
            true,
        ),
        t(
            "auto_duck",
            "Baja la música automáticamente cuando hay voz.",
            obj(json!({"duck_db": {"type": "number"}}), &[]),
            true,
        ),
        t(
            "generate_captions",
            "Crea subtítulos animados (karaoke) a partir de la transcripción.",
            obj(json!({"max_chars": {"type": "integer"}}), &[]),
            true,
        ),
        t(
            "detect_scenes",
            "Detecta cambios de plano dentro de un clip y lo corta en ellos.",
            obj(json!({"clip_id": {"type": "integer"}}), &["clip_id"]),
            true,
        ),
        t(
            "match_color",
            "Iguala el color de un clip al de otro clip de referencia.",
            obj(
                json!({"clip_id": {"type": "integer"}, "reference_clip_id": {"type": "integer"}}),
                &["clip_id", "reference_clip_id"],
            ),
            true,
        ),
        t(
            "close_gaps",
            "Cierra los huecos de una pista (la principal si no se indica).",
            obj(json!({"track_id": {"type": "integer"}}), &[]),
            true,
        ),
        t(
            "save_version",
            "Guarda una versión con nombre del montaje actual (para probar alternativas).",
            obj(json!({"name": {"type": "string"}}), &["name"]),
            true,
        ),
    ]
}

/// Contexto en el que se ejecutan las herramientas.
pub struct Toolbox<'a> {
    pub project: &'a mut Project,
    pub audio: &'a AudioCache,
    /// Instante del cabezal (para "aquí").
    pub playhead: f64,
    /// Registro de lo hecho, para mostrarlo.
    pub log: Vec<String>,
}

fn f(v: &Value, k: &str) -> Option<f64> {
    v.get(k).and_then(Value::as_f64)
}
fn id(v: &Value, k: &str) -> Option<Id> {
    v.get(k).and_then(|x| {
        x.as_u64()
            .or_else(|| x.as_f64().map(|f| f as u64))
            .or_else(|| x.as_str().and_then(|s| s.parse().ok()))
    })
}
fn s<'v>(v: &'v Value, k: &str) -> Option<&'v str> {
    v.get(k).and_then(Value::as_str)
}

impl<'a> Toolbox<'a> {
    pub fn new(project: &'a mut Project, audio: &'a AudioCache) -> Self {
        Self {
            project,
            audio,
            playhead: 0.0,
            log: Vec::new(),
        }
    }

    fn need_clip(&self, v: &Value) -> Result<Id> {
        let c = id(v, "clip_id").ok_or_else(|| anyhow!("falta clip_id"))?;
        self.project
            .clip(c)
            .ok_or_else(|| anyhow!("no existe el clip {c}; usa get_timeline para ver los ids"))?;
        Ok(c)
    }

    /// Ejecuta una herramienta y devuelve el texto para el modelo.
    pub fn call(&mut self, name: &str, input: &Value) -> Result<String> {
        let p = &mut *self.project;
        let out = match name {
            "get_timeline" => return Ok(timeline_json(p).to_string()),
            "get_transcript" => {
                let t = transcript_text(p);
                return Ok(if t.is_empty() {
                    "No hay transcripción. El usuario puede transcribir desde el panel Copiloto."
                        .into()
                } else {
                    t
                });
            }
            "split" => {
                let t = f(input, "time").unwrap_or(self.playhead);
                format!("{} cortes en {t:.2}s", p.split_all_at(t))
            }
            "delete_range" => {
                let (a, b) = (
                    f(input, "start").context("falta start")?,
                    f(input, "end").context("falta end")?,
                );
                let ripple = input.get("ripple").and_then(Value::as_bool).unwrap_or(true);
                p.delete_range(a.min(b), a.max(b), ripple)?;
                format!(
                    "borrado {a:.2}–{b:.2}s{}",
                    if ripple { " cerrando el hueco" } else { "" }
                )
            }
            "delete_clip" => {
                let c = self.need_clip(input)?;
                let ripple = input
                    .get("ripple")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                self.project.delete_clip(c, ripple)?;
                format!("clip {c} borrado")
            }
            "move_clip" => {
                let c = self.need_clip(input)?;
                let start = f(input, "start").context("falta start")?;
                self.project.move_clip(c, start, id(input, "track_id"))?;
                format!("clip {c} movido a {start:.2}s")
            }
            "trim_clip" => {
                let c = self.need_clip(input)?;
                if let Some(st) = f(input, "start") {
                    self.project.trim_start(c, st)?;
                }
                if let Some(e) = f(input, "end") {
                    self.project.trim_end(c, e)?;
                }
                let (_, cl) = self.project.clip(c).unwrap();
                format!("clip {c} ahora {:.2}–{:.2}s", cl.start, cl.end())
            }
            "set_speed" => {
                let c = self.need_clip(input)?;
                let sp = f(input, "speed").context("falta speed")?;
                self.project.set_speed(c, sp)?;
                format!("clip {c} a {sp}×")
            }
            "add_title" => {
                let text = s(input, "text").context("falta text")?;
                let start = f(input, "start").unwrap_or(self.playhead);
                let dur = f(input, "duration").unwrap_or(3.0);
                let mut style = match s(input, "style").unwrap_or("astro") {
                    "clean" => TextStyle::default(),
                    "subtitle" => TextStyle::subtitle(),
                    "lower_third" => TextStyle {
                        size: 54.0,
                        y: 0.8,
                        background: Some(Rgba([0.05, 0.02, 0.1, 0.72])),
                        anim: TextAnim::SlideUp,
                        shadow: false,
                        ..TextStyle::default()
                    },
                    _ => TextStyle::astro(),
                };
                if let Some(a) = s(input, "animation") {
                    style.anim = match a {
                        "none" => TextAnim::None,
                        "typewriter" => TextAnim::Typewriter,
                        "slide_up" => TextAnim::SlideUp,
                        "pop" => TextAnim::Pop,
                        _ => TextAnim::Fade,
                    };
                }
                let c = p.add_text(text, start, dur, style, None)?;
                format!("título «{text}» (clip {c}) en {start:.2}s")
            }
            "add_marker" => {
                let t = f(input, "time").unwrap_or(self.playhead);
                let l = s(input, "label").unwrap_or("Nota");
                p.add_marker(t, l, MarkerKind::Ai);
                format!("marcador «{l}» en {t:.2}s")
            }
            "apply_look" => {
                let name = s(input, "look").context("falta look")?;
                let look =
                    looks::find(name).ok_or_else(|| anyhow!("no conozco el look «{name}»"))?;
                let g = (look.grade)();
                let n = p.apply_grade(id(input, "clip_id"), |gr| *gr = g.clone())?;
                format!("look «{}» en {n} clips", look.name)
            }
            "color_adjust" => {
                let n = p.apply_grade(id(input, "clip_id"), |g| {
                    if let Some(v) = f(input, "exposure") {
                        g.exposure = v as f32;
                    }
                    if let Some(v) = f(input, "contrast") {
                        g.contrast = v as f32;
                    }
                    if let Some(v) = f(input, "saturation") {
                        g.saturation = v as f32;
                    }
                    if let Some(v) = f(input, "temperature") {
                        g.temperature = v as f32;
                    }
                    if let Some(v) = f(input, "tint") {
                        g.tint = v as f32;
                    }
                })?;
                format!("color ajustado en {n} clips")
            }
            "add_transition" => {
                let kname = s(input, "kind").unwrap_or("crossfade");
                let kind = TransitionKind::parse(kname)
                    .ok_or_else(|| anyhow!("transición desconocida «{kname}»"))?;
                let d = f(input, "duration").unwrap_or(0.6);
                let targets: Vec<Id> = match id(input, "clip_id") {
                    Some(c) => vec![c],
                    None => {
                        let v1 = p
                            .main_track(TrackKind::Video)
                            .context("no hay pista de vídeo")?;
                        let ids: Vec<Id> =
                            p.track(v1).unwrap().clips.iter().map(|c| c.id).collect();
                        ids.into_iter()
                            .filter(|c| p.previous_adjacent(*c).is_some())
                            .collect()
                    }
                };
                for c in &targets {
                    p.set_transition(*c, kind, d)?;
                }
                format!("{} transiciones «{}»", targets.len(), kind.label())
            }
            "add_effect" => {
                let c = self.need_clip(input)?;
                let amount = f(input, "amount").map(|x| x as f32);
                let e = match s(input, "effect").unwrap_or("") {
                    "blur" => Effect::Blur {
                        radius: Param::new(amount.unwrap_or(10.0)),
                    },
                    "sharpen" => Effect::Sharpen {
                        amount: amount.unwrap_or(0.6),
                    },
                    "vignette" => Effect::Vignette {
                        amount: amount.unwrap_or(0.5),
                        softness: 0.5,
                    },
                    "grain" => Effect::Grain {
                        amount: amount.unwrap_or(0.08),
                    },
                    "chromatic" => Effect::Chromatic {
                        amount: amount.unwrap_or(4.0),
                    },
                    "pixelate" => Effect::Pixelate {
                        size: amount.unwrap_or(16.0),
                    },
                    "mirror" => Effect::Mirror {
                        horizontal: true,
                        vertical: false,
                    },
                    "chroma_key" => Effect::ChromaKey {
                        color: Rgba([0.0, 1.0, 0.0, 1.0]),
                        tolerance: amount.unwrap_or(0.25),
                        softness: 0.1,
                        spill: 0.5,
                    },
                    other => bail!("efecto desconocido «{other}»"),
                };
                let label = e.label();
                self.project.clip_mut(c).unwrap().effects.push(e);
                format!("efecto «{label}» en el clip {c}")
            }
            "set_volume" => {
                let c = self.need_clip(input)?;
                let cl = self.project.clip_mut(c).unwrap();
                cl.volume_db = Param::new(f(input, "db").unwrap_or(0.0) as f32);
                if let Some(v) = f(input, "fade_in") {
                    cl.fade_in = v;
                }
                if let Some(v) = f(input, "fade_out") {
                    cl.fade_out = v;
                }
                format!("volumen del clip {c} ajustado")
            }
            "remove_silences" => {
                let mut o = SilenceOptions::default();
                if let Some(v) = f(input, "threshold_db") {
                    o.threshold_db = v as f32;
                }
                if let Some(v) = f(input, "min_duration") {
                    o.min_duration = v;
                }
                if let Some(v) = f(input, "padding") {
                    o.padding = v;
                }
                let (n, saved) = ops::remove_silences(p, self.audio, o)?;
                format!("{n} silencios quitados ({saved:.1}s menos)")
            }
            "cut_to_beat" => {
                let n = input
                    .get("beats_per_cut")
                    .and_then(Value::as_u64)
                    .map(|n| n as usize);
                let c = ops::cut_to_beat(p, self.audio, n)?;
                let bpm = ops::music_clip(p)
                    .and_then(|m| m.asset())
                    .and_then(|a| p.asset(a))
                    .and_then(|a| a.bpm)
                    .unwrap_or(0.0);
                match n {
                    Some(n) => {
                        format!("{c} planos ajustados al ritmo ({bpm:.0} BPM, cada {n} pulsos)")
                    }
                    None => format!("{c} cortes ajustados al pulso más cercano ({bpm:.0} BPM)"),
                }
            }
            "auto_reframe" => {
                let n = ops::auto_reframe(p)?;
                let aspect = s(input, "aspect").unwrap_or("9:16");
                let name = match aspect {
                    "1:1" => "Cuadrado 1:1",
                    "4:5" => "Retrato 4:5",
                    _ => "Vertical 9:16",
                };
                if let Some(fv) = p.formats.iter_mut().find(|fv| fv.name == name) {
                    fv.reframe = true;
                }
                format!("{n} vídeos analizados; el formato «{name}» seguirá la acción al exportar")
            }
            "normalize_loudness" => {
                let target = f(input, "target_lufs").unwrap_or(-14.0);
                let (before, gain) = ops::normalize_loudness(p, self.audio, target)?;
                format!("sonoridad {before:.1} LUFS → {target:.0} LUFS (ganancia {gain:+.1} dB)")
            }
            "auto_duck" => {
                let d = f(input, "duck_db").unwrap_or(-12.0) as f32;
                let k = ops::auto_duck(p, self.audio, d)?;
                format!("ducking aplicado ({k} fotogramas clave, {d} dB)")
            }
            "generate_captions" => {
                let max_chars =
                    input.get("max_chars").and_then(Value::as_u64).unwrap_or(32) as usize;
                let n = crate::captions::generate(p, max_chars)?;
                format!("{n} subtítulos creados")
            }
            "detect_scenes" => {
                let c = self.need_clip(input)?;
                let n = ops::split_scenes(self.project, c)?;
                format!("{n} cambios de plano detectados y cortados")
            }
            "match_color" => {
                let c = self.need_clip(input)?;
                let r = id(input, "reference_clip_id").context("falta reference_clip_id")?;
                ops::match_color(self.project, c, r)?;
                format!("color del clip {c} igualado al {r}")
            }
            "close_gaps" => {
                let t = id(input, "track_id")
                    .or_else(|| p.main_track(TrackKind::Video))
                    .context("no hay pista")?;
                let n = p.close_gaps(t)?;
                format!("{n} huecos cerrados")
            }
            "save_version" => {
                let n = s(input, "name").unwrap_or("Versión");
                p.save_snapshot(n);
                format!("versión «{n}» guardada")
            }
            other => bail!("herramienta desconocida «{other}»"),
        };
        self.log.push(out.clone());
        Ok(out)
    }
}

pub const SYSTEM_PROMPT: &str = "Eres el copiloto de edición de AstroFilm, un editor de vídeo. \
Editas llamando a las herramientas: nunca inventes ids, consulta get_timeline cuando los necesites. \
Los tiempos van en segundos de la línea de tiempo. Cada petición del usuario se deshace de una vez, así que actúa con decisión. \
Si algo no se puede hacer con las herramientas, dilo. Responde en el idioma del usuario, breve y concreto: qué has hecho y, si procede, una sugerencia.";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schemas_are_objects() {
        for s in specs() {
            assert_eq!(s.schema["type"], "object", "{}", s.name);
        }
    }

    #[test]
    fn titles_and_looks() {
        let mut p = Project::new("t");
        let audio = AudioCache::new(48_000);
        let mut tb = Toolbox::new(&mut p, &audio);
        tb.call(
            "add_title",
            &json!({"text": "Hola", "start": 1, "duration": 2}),
        )
        .unwrap();
        tb.call("add_marker", &json!({"time": 3, "label": "x"}))
            .unwrap();
        assert!(tb.call("apply_look", &json!({"look": "nope"})).is_err());
        assert!(
            tb.call("delete_clip", &json!({"clip_id": 999, "ripple": true}))
                .is_err()
        );
        let tl: Value =
            serde_json::from_str(&tb.call("get_timeline", &json!({})).unwrap()).unwrap();
        assert_eq!(tl["markers"][0]["label"], "x");
        assert_eq!(p.duration(), 3.0);
    }
}
