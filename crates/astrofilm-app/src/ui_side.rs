//! Panel derecho (inspector y copiloto), paleta de comandos y ajustes.

use crate::app::*;
use crate::theme::*;
use crate::widgets::*;
use astrofilm_ai::ProviderKind;
use astrofilm_core::*;
use egui::{Align, Color32, CornerRadius, Layout, RichText, Stroke, Ui, vec2};

pub fn right_panel(app: &mut AstroApp, ui: &mut Ui) {
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        if chip(ui, "📋  Inspector", app.right == RightTab::Inspector).clicked() {
            app.right = RightTab::Inspector;
        }
        if chip(ui, "💬  Copiloto IA", app.right == RightTab::Copilot).clicked() {
            app.right = RightTab::Copilot;
        }
    });
    ui.add_space(6.0);
    match app.right {
        RightTab::Inspector => {
            let mut area = egui::ScrollArea::vertical().auto_shrink([false, false]);
            if let Some(off) = if app.screenshot.is_some() {
                app.inspector_scroll
            } else {
                app.inspector_scroll.take()
            } {
                area = area.vertical_scroll_offset(off);
            }
            area.show(ui, |ui| inspector(app, ui));
        }
        RightTab::Copilot => copilot(app, ui),
    }
}

/// Slider con rombo de fotograma clave. Devuelve si cambió.
fn param_row(
    ui: &mut Ui,
    label: &str,
    p: &mut Param,
    local: f64,
    range: std::ops::RangeInclusive<f32>,
    suffix: &str,
) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        let on_key = p.keys.iter().any(|k| (k.t - local).abs() < 1e-3);
        if keyframe_toggle(ui, p.is_animated(), on_key).clicked() {
            if on_key {
                p.remove_key_near(local, 1e-3);
                if p.keys.len() == 1 {
                    p.value = p.keys[0].value;
                    p.keys.clear();
                }
            } else {
                let v = p.at(local);
                p.set_key(local, v, Easing::EaseInOut);
            }
            changed = true;
        }
        ui.label(RichText::new(label).color(Color32::from_gray(200)));
        let mut v = p.at(local);
        if ui
            .add(egui::Slider::new(&mut v, range).suffix(suffix))
            .changed()
        {
            if p.is_animated() {
                p.set_key(local, v, Easing::EaseInOut);
            } else {
                p.value = v;
            }
            changed = true;
        }
    });
    changed
}

fn rgba_edit(ui: &mut Ui, c: &mut Rgba) -> bool {
    let mut col = egui::Rgba::from_rgba_unmultiplied(c.0[0], c.0[1], c.0[2], c.0[3]);
    let r = egui::widgets::color_picker::color_edit_button_rgba(
        ui,
        &mut col,
        egui::color_picker::Alpha::OnlyBlend,
    );
    if r.changed() {
        let a = col.a().max(1e-6);
        *c = Rgba([col.r() / a, col.g() / a, col.b() / a, col.a()]);
        return true;
    }
    false
}

fn inspector(app: &mut AstroApp, ui: &mut Ui) {
    let Some(id) = app.selected_clip() else {
        project_settings(app, ui);
        return;
    };
    let before = app.project.clone();
    let playhead = app.playhead;
    let Some(c) = app.project.clip_mut(id) else {
        return;
    };
    let local = (playhead - c.start).clamp(0.0, c.duration);
    let mut changed = false;

    ui.horizontal(|ui| {
        changed |= ui
            .add(
                egui::TextEdit::singleline(&mut c.name)
                    .font(semibold(16.0))
                    .desired_width(ui.available_width() - 10.0),
            )
            .changed();
    });
    ui.label(
        RichText::new(format!(
            "{} → {}  ·  {}",
            time::short(c.start),
            time::short(c.end()),
            time::short(c.duration)
        ))
        .color(SECONDARY),
    );

    // Texto.
    if let ClipSource::Text { text, style, .. } = &mut c.source {
        section(ui, "TEXTO");
        changed |= ui
            .add(
                egui::TextEdit::multiline(text)
                    .desired_rows(2)
                    .desired_width(f32::INFINITY),
            )
            .changed();
        ui.horizontal(|ui| {
            ui.label("Color");
            changed |= rgba_edit(ui, &mut style.color);
            let mut grad = style.color2.is_some();
            if ui.checkbox(&mut grad, "Degradado").changed() {
                style.color2 = if grad { Some(Rgba::ASTRO_PINK) } else { None };
                changed = true;
            }
            if let Some(c2) = &mut style.color2 {
                changed |= rgba_edit(ui, c2);
            }
        });
        changed |= ui
            .add(egui::Slider::new(&mut style.size, 12.0..=300.0).text("Tamaño"))
            .changed();
        changed |= ui
            .add(egui::Slider::new(&mut style.y, 0.0..=1.0).text("Altura"))
            .changed();
        ui.horizontal(|ui| {
            changed |= ui
                .add(egui::Slider::new(&mut style.outline, 0.0..=12.0).text("Contorno"))
                .changed();
            changed |= rgba_edit(ui, &mut style.outline_color);
        });
        ui.horizontal(|ui| {
            changed |= ui.checkbox(&mut style.bold, "Negrita").changed();
            changed |= ui.checkbox(&mut style.shadow, "Sombra").changed();
            let mut bg = style.background.is_some();
            if ui.checkbox(&mut bg, "Fondo").changed() {
                style.background = if bg {
                    Some(Rgba([0.05, 0.02, 0.1, 0.7]))
                } else {
                    None
                };
                changed = true;
            }
        });
        egui::ComboBox::from_label("Animación")
            .selected_text(style.anim.label())
            .show_ui(ui, |ui| {
                for a in TextAnim::ALL {
                    changed |= ui.selectable_value(&mut style.anim, a, a.label()).changed();
                }
            });
    }

    if let ClipSource::Color { color } = &mut c.source {
        section(ui, "COLOR");
        changed |= rgba_edit(ui, color);
    }

    let is_visual = !matches!(c.source, ClipSource::Adjustment);
    if is_visual {
        section(ui, "TRANSFORMAR");
        changed |= param_row(ui, "X", &mut c.transform.x, local, -2000.0..=2000.0, " px");
        changed |= param_row(ui, "Y", &mut c.transform.y, local, -2000.0..=2000.0, " px");
        changed |= param_row(ui, "Escala", &mut c.transform.scale, local, 0.05..=5.0, "×");
        changed |= param_row(
            ui,
            "Giro",
            &mut c.transform.rotation,
            local,
            -180.0..=180.0,
            "°",
        );
        changed |= param_row(ui, "Opacidad", &mut c.opacity, local, 0.0..=1.0, "");
        ui.horizontal(|ui| {
            changed |= ui
                .checkbox(&mut c.transform.fill, "Rellenar el encuadre")
                .changed();
            egui::ComboBox::from_id_salt("blend")
                .selected_text(c.blend.label())
                .show_ui(ui, |ui| {
                    for b in BlendMode::ALL {
                        changed |= ui.selectable_value(&mut c.blend, b, b.label()).changed();
                    }
                });
        });
        ui.collapsing("Recorte", |ui| {
            changed |= ui
                .add(egui::Slider::new(&mut c.transform.crop_left, 0.0..=0.49).text("Izquierda"))
                .changed();
            changed |= ui
                .add(egui::Slider::new(&mut c.transform.crop_right, 0.0..=0.49).text("Derecha"))
                .changed();
            changed |= ui
                .add(egui::Slider::new(&mut c.transform.crop_top, 0.0..=0.49).text("Arriba"))
                .changed();
            changed |= ui
                .add(egui::Slider::new(&mut c.transform.crop_bottom, 0.0..=0.49).text("Abajo"))
                .changed();
        });
    }

    section(ui, "TIEMPO");
    ui.horizontal(|ui| {
        let mut sp = c.speed;
        if ui
            .add(
                egui::DragValue::new(&mut sp)
                    .speed(0.01)
                    .range(0.05..=20.0)
                    .suffix("×")
                    .prefix("Velocidad "),
            )
            .changed()
        {
            c.speed = sp;
            changed = true;
        }
        changed |= ui.checkbox(&mut c.reversed, "Inverso").changed();
    });
    ui.horizontal(|ui| {
        changed |= ui
            .add(
                egui::DragValue::new(&mut c.fade_in)
                    .speed(0.02)
                    .range(0.0..=10.0)
                    .prefix("Fundido entrada ")
                    .suffix(" s"),
            )
            .changed();
        changed |= ui
            .add(
                egui::DragValue::new(&mut c.fade_out)
                    .speed(0.02)
                    .range(0.0..=10.0)
                    .prefix("salida ")
                    .suffix(" s"),
            )
            .changed();
    });
    ui.horizontal(|ui| {
        let mut has = c.transition_in.is_some();
        if ui.checkbox(&mut has, "Transición").changed() {
            c.transition_in = if has {
                Some(Transition {
                    kind: TransitionKind::Eclipse,
                    duration: 0.6,
                })
            } else {
                None
            };
            changed = true;
        }
        if let Some(tr) = &mut c.transition_in {
            egui::ComboBox::from_id_salt("tr")
                .selected_text(tr.kind.label())
                .show_ui(ui, |ui| {
                    for k in TransitionKind::ALL {
                        changed |= ui.selectable_value(&mut tr.kind, k, k.label()).changed();
                    }
                });
            changed |= ui
                .add(
                    egui::DragValue::new(&mut tr.duration)
                        .speed(0.02)
                        .range(0.05..=5.0)
                        .suffix(" s"),
                )
                .changed();
        }
    });

    if c.asset().is_some() {
        section(ui, "AUDIO");
        changed |= param_row(ui, "Volumen", &mut c.volume_db, local, -60.0..=12.0, " dB");
        changed |= ui
            .checkbox(&mut c.mute_audio, "Silenciar el audio de este clip")
            .changed();
    }

    if is_visual {
        section(ui, "COLOR");
        let g = c.grade_mut();
        let gb = g.clone();
        ui.add(
            egui::Slider::new(&mut g.exposure, -3.0..=3.0)
                .text("Exposición")
                .suffix(" EV"),
        );
        ui.add(egui::Slider::new(&mut g.contrast, 0.3..=2.0).text("Contraste"));
        ui.add(egui::Slider::new(&mut g.saturation, 0.0..=2.0).text("Saturación"));
        ui.add(egui::Slider::new(&mut g.vibrance, -1.0..=1.0).text("Vivacidad"));
        ui.add(egui::Slider::new(&mut g.temperature, -1.0..=1.0).text("Temperatura"));
        ui.add(egui::Slider::new(&mut g.tint, -1.0..=1.0).text("Matiz"));
        ui.add(egui::Slider::new(&mut g.shadows, -1.0..=1.0).text("Sombras"));
        ui.add(egui::Slider::new(&mut g.highlights, -1.0..=1.0).text("Altas luces"));
        ui.horizontal(|ui| {
            color_wheel(ui, "Sombras (lift)", &mut g.lift, 0.0, 0.15);
            color_wheel(ui, "Medios (gamma)", &mut g.gamma, 1.0, 0.3);
            color_wheel(ui, "Luces (gain)", &mut g.gain, 1.0, 0.3);
        });
        if ui.small_button("Restablecer color").clicked() {
            *g = Grade::default();
        }
        changed |= *g != gb;
        if c.grade().is_some_and(|g| g.is_identity()) {
            c.effects
                .retain(|e| !matches!(e, Effect::Grade(g) if g.is_identity()));
        }
    }

    // Efectos.
    let others: Vec<usize> = c
        .effects
        .iter()
        .enumerate()
        .filter(|(_, e)| !matches!(e, Effect::Grade(_)))
        .map(|(i, _)| i)
        .collect();
    if !others.is_empty() {
        section(ui, "EFECTOS");
        let mut remove = None;
        for i in others {
            let e = &mut c.effects[i];
            egui::Frame::default()
                .fill(RAISED)
                .corner_radius(CornerRadius::same(10))
                .inner_margin(8.0)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(e.label()).font(semibold(13.5)));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.small_button("×").clicked() {
                                remove = Some(i);
                            }
                        });
                    });
                    match e {
                        Effect::Blur { radius } => {
                            changed |= param_row(ui, "Radio", radius, local, 0.0..=80.0, " px");
                        }
                        Effect::Sharpen { amount } => {
                            changed |= ui
                                .add(egui::Slider::new(amount, 0.0..=2.0).text("Cantidad"))
                                .changed()
                        }
                        Effect::ChromaKey {
                            color,
                            tolerance,
                            softness,
                            spill,
                        } => {
                            ui.horizontal(|ui| {
                                ui.label("Color clave");
                                changed |= rgba_edit(ui, color);
                            });
                            changed |= ui
                                .add(egui::Slider::new(tolerance, 0.0..=1.0).text("Tolerancia"))
                                .changed();
                            changed |= ui
                                .add(egui::Slider::new(softness, 0.0..=1.0).text("Suavidad"))
                                .changed();
                            changed |= ui
                                .add(egui::Slider::new(spill, 0.0..=1.0).text("Quitar reflejos"))
                                .changed();
                        }
                        Effect::Vignette { amount, softness } => {
                            changed |= ui
                                .add(egui::Slider::new(amount, 0.0..=1.0).text("Cantidad"))
                                .changed();
                            changed |= ui
                                .add(egui::Slider::new(softness, 0.0..=1.0).text("Suavidad"))
                                .changed();
                        }
                        Effect::Pixelate { size } => {
                            changed |= ui
                                .add(egui::Slider::new(size, 2.0..=80.0).text("Tamaño"))
                                .changed()
                        }
                        Effect::Chromatic { amount } => {
                            changed |= ui
                                .add(egui::Slider::new(amount, 0.0..=30.0).text("Desplazamiento"))
                                .changed()
                        }
                        Effect::Grain { amount } => {
                            changed |= ui
                                .add(egui::Slider::new(amount, 0.0..=0.5).text("Cantidad"))
                                .changed()
                        }
                        Effect::Mirror {
                            horizontal,
                            vertical,
                        } => {
                            changed |= ui.checkbox(horizontal, "Horizontal").changed();
                            changed |= ui.checkbox(vertical, "Vertical").changed();
                        }
                        Effect::Lut { path, strength } => {
                            ui.label(
                                RichText::new(path.display().to_string())
                                    .font(regular(11.0))
                                    .color(SECONDARY),
                            );
                            changed |= ui
                                .add(egui::Slider::new(strength, 0.0..=1.0).text("Intensidad"))
                                .changed();
                        }
                        Effect::ColorMatch { .. } => {
                            ui.label(RichText::new("Calculado automáticamente").color(SECONDARY));
                        }
                        Effect::Grade(_) => {}
                    }
                });
            ui.add_space(4.0);
        }
        if let Some(i) = remove {
            c.effects.remove(i);
            changed = true;
        }
    }
    if is_visual
        && ui.button("+ Cargar LUT .cube…").clicked()
        && let Some(f) = rfd::FileDialog::new()
            .add_filter("LUT", &["cube"])
            .pick_file()
    {
        c.effects.push(Effect::Lut {
            path: f,
            strength: 1.0,
        });
        changed = true;
    }

    if changed {
        // Cambios de velocidad: respetar la pista.
        let sp = app.project.clip(id).map(|(_, c)| c.speed).unwrap_or(1.0);
        let old_sp = before.clip(id).map(|(_, c)| c.speed).unwrap_or(1.0);
        if (sp - old_sp).abs() > 1e-9 {
            let mut p = before.clone();
            let _ = p.set_speed(id, sp);
            app.project = p;
        }
        // Agrupar cambios continuos (arrastrar un deslizador) en una entrada.
        let same =
            app.history.undo_label() == Some("Inspector") && ui.input(|i| i.pointer.any_down());
        if !same {
            app.history.push("Inspector", before);
        }
        app.dirty = true;
        app.sync();
    }
}

fn project_settings(app: &mut AstroApp, ui: &mut Ui) {
    let before = app.project.clone();
    let p = &mut app.project;
    ui.label(RichText::new("Sin selección: ajustes del proyecto").color(SECONDARY));
    section(ui, "PROYECTO");
    ui.add(egui::TextEdit::singleline(&mut p.name).font(semibold(16.0)));
    ui.horizontal(|ui| {
        egui::ComboBox::from_label("Resolución")
            .selected_text(format!("{}×{}", p.settings.width, p.settings.height))
            .show_ui(ui, |ui| {
                for (w, h, n) in [
                    (3840, 2160, "4K UHD"),
                    (2560, 1440, "1440p"),
                    (1920, 1080, "1080p"),
                    (1280, 720, "720p"),
                    (1080, 1920, "Vertical 1080×1920"),
                    (1080, 1080, "Cuadrado"),
                ] {
                    if ui
                        .selectable_label(
                            p.settings.width == w && p.settings.height == h,
                            format!("{n} · {w}×{h}"),
                        )
                        .clicked()
                    {
                        p.settings.width = w;
                        p.settings.height = h;
                        if let Some(f) = p.formats.first_mut() {
                            f.width = w;
                            f.height = h;
                        }
                    }
                }
            });
    });
    egui::ComboBox::from_label("Fotogramas por segundo")
        .selected_text(format!("{}", p.settings.fps))
        .show_ui(ui, |ui| {
            for f in [23.976, 24.0, 25.0, 29.97, 30.0, 50.0, 60.0] {
                ui.selectable_value(&mut p.settings.fps, f, format!("{f}"));
            }
        });
    ui.horizontal(|ui| {
        ui.label("Fondo");
        rgba_edit(ui, &mut p.settings.background);
    });
    section(ui, "RESUMEN");
    let clips = p.all_clips().count();
    ui.label(format!(
        "{} medios · {clips} clips · {}",
        p.media.len(),
        time::timecode(p.duration(), p.settings.fps)
    ));
    ui.label(format!(
        "{} marcadores · {} versiones guardadas",
        p.markers.len(),
        p.snapshots.len()
    ));
    section(ui, "ATAJOS");
    for (k, v) in [
        ("Espacio", "Reproducir / pausa"),
        ("S", "Cortar en el cabezal"),
        ("Supr / Mayús+Supr", "Borrar / borrar con rizo"),
        ("Ctrl+Z / Ctrl+Mayús+Z", "Deshacer / rehacer"),
        ("Ctrl+K", "Paleta de comandos e IA"),
        ("← →", "Fotograma a fotograma"),
        ("J  K  L", "Atrás 5 s · pausa · reproducir"),
        ("M", "Marcador"),
        ("Ctrl+D", "Duplicar"),
        ("Ctrl+S", "Guardar"),
    ] {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(k)
                    .font(egui::FontId::monospace(12.0))
                    .color(LILAC),
            );
            ui.label(RichText::new(v).color(Color32::from_gray(190)));
        });
    }
    if app.project != before {
        let same =
            app.history.undo_label() == Some("Proyecto") && ui.input(|i| i.pointer.any_down());
        if !same {
            app.history.push("Proyecto", before);
        }
        app.dirty = true;
        app.sync();
    }
}

pub const SUGGESTIONS: [&str; 8] = [
    "Quita los silencios",
    "Corta al ritmo de la música",
    "Versión vertical para TikTok",
    "Subtítulos karaoke",
    "Look cine",
    "Transiciones eclipse",
    "Normaliza a −14 LUFS",
    "Baja la música cuando hablo",
];

fn copilot(app: &mut AstroApp, ui: &mut Ui) {
    let cfg = &app.settings.provider;
    egui::Frame::default()
        .fill(RAISED)
        .corner_radius(CornerRadius::same(12))
        .inner_margin(10.0)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(26.0, 26.0), egui::Sense::hover());
                paint_logo(ui.painter(), r, 1.0);
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(format!("{} · {}", cfg.kind.short(), cfg.model()))
                            .font(semibold(13.5)),
                    );
                    let privacy = match cfg.kind {
                        ProviderKind::Local => "Sin conexión: nada sale de tu equipo".to_string(),
                        ProviderKind::Ollama => "En tu PC: nada sale de tu equipo".to_string(),
                        _ => format!(
                            "Solo se envía la estructura del montaje a {}",
                            cfg.base_url().replace("https://", "")
                        ),
                    };
                    ui.label(RichText::new(privacy).font(regular(11.5)).color(SECONDARY));
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .small_button("⚙")
                        .on_hover_text("Elegir modelo")
                        .clicked()
                    {
                        app.show_settings = true;
                    }
                });
            });
        });
    ui.add_space(6.0);
    let input_h = 150.0;
    let chat_h = (ui.available_height() - input_h).max(80.0);
    egui::ScrollArea::vertical()
        .max_height(chat_h)
        .stick_to_bottom(true)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for m in &app.chat {
                bubble(ui, m);
            }
            if app.chat.len() != app.chat_seen {
                app.chat_seen = app.chat.len();
                ui.scroll_to_cursor(Some(Align::BOTTOM));
            }
            if app.busy() {
                ui.horizontal(|ui| {
                    ui.add(egui::Spinner::new().color(PINK));
                    let label = app
                        .job_progress
                        .as_ref()
                        .map(|p| p.1.clone())
                        .unwrap_or_default();
                    ui.label(RichText::new(label).color(LILAC));
                });
            }
        });
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        for s in SUGGESTIONS.iter().take(4) {
            if chip(ui, s, false).clicked() && !app.busy() {
                app.ask_copilot(s.to_string());
            }
        }
    });
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        let resp = ui.add(
            egui::TextEdit::singleline(&mut app.chat_input)
                .hint_text("Pide un cambio…")
                .desired_width(ui.available_width() - 48.0)
                .margin(vec2(10.0, 8.0)),
        );
        let send = round_icon(ui, "⬆", 34.0, true, "Enviar (Intro)").clicked();
        if (send || (resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))))
            && !app.busy()
        {
            let p = std::mem::take(&mut app.chat_input);
            app.ask_copilot(p);
            resp.request_focus();
        }
    });
}

fn bubble(ui: &mut Ui, m: &ChatItem) {
    let maxw = ui.available_width() * 0.88;
    match m.role {
        ChatRole::User => {
            ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                let galley =
                    ui.painter()
                        .layout(m.text.clone(), regular(14.0), Color32::WHITE, maxw - 24.0);
                let (r, _) =
                    ui.allocate_exact_size(galley.size() + vec2(24.0, 16.0), egui::Sense::hover());
                paint_gradient_rect(ui.painter(), r, 14.0, 0.95);
                ui.painter()
                    .galley(r.min + vec2(12.0, 8.0), galley, Color32::WHITE);
            });
        }
        ChatRole::Assistant | ChatRole::Info => {
            let galley = ui.painter().layout(
                m.text.clone(),
                regular(14.0),
                Color32::from_gray(235),
                maxw - 24.0,
            );
            let (r, _) =
                ui.allocate_exact_size(galley.size() + vec2(24.0, 16.0), egui::Sense::hover());
            ui.painter().rect_filled(r, CornerRadius::same(14), RAISED);
            ui.painter()
                .galley(r.min + vec2(12.0, 8.0), galley, Color32::from_gray(235));
        }
        ChatRole::Tool | ChatRole::ToolError => {
            let (icon, col) = if m.role == ChatRole::Tool {
                ("✓", OK)
            } else {
                ("×", DESTRUCTIVE)
            };
            let galley = ui.painter().layout(
                format!("{icon}  {}", m.text),
                regular(12.5),
                col,
                maxw - 20.0,
            );
            let (r, _) =
                ui.allocate_exact_size(galley.size() + vec2(20.0, 10.0), egui::Sense::hover());
            ui.painter().rect_stroke(
                r,
                CornerRadius::same(10),
                Stroke::new(1.0, col.gamma_multiply(0.5)),
                egui::StrokeKind::Inside,
            );
            ui.painter().galley(r.min + vec2(10.0, 5.0), galley, col);
        }
    }
    ui.add_space(6.0);
}

// ---------------------------------------------------------------- paleta

pub struct Command {
    pub name: &'static str,
    pub keys: &'static str,
    pub run: fn(&mut AstroApp, &egui::Context),
}

pub fn commands() -> Vec<Command> {
    vec![
        Command {
            name: "Reproducir / pausa",
            keys: "Espacio",
            run: |a, _| a.toggle_play(),
        },
        Command {
            name: "Cortar en el cabezal",
            keys: "S",
            run: |a, _| a.split_at_playhead(),
        },
        Command {
            name: "Borrar selección",
            keys: "Supr",
            run: |a, _| a.delete_selection(false),
        },
        Command {
            name: "Borrar y cerrar hueco",
            keys: "Mayús+Supr",
            run: |a, _| a.delete_selection(true),
        },
        Command {
            name: "Duplicar",
            keys: "Ctrl+D",
            run: |a, _| a.duplicate_selection(),
        },
        Command {
            name: "Deshacer",
            keys: "Ctrl+Z",
            run: |a, _| a.undo(),
        },
        Command {
            name: "Rehacer",
            keys: "Ctrl+Mayús+Z",
            run: |a, _| a.redo(),
        },
        Command {
            name: "Guardar proyecto",
            keys: "Ctrl+S",
            run: |a, _| a.save(false),
        },
        Command {
            name: "Guardar como…",
            keys: "",
            run: |a, _| a.save(true),
        },
        Command {
            name: "Abrir proyecto…",
            keys: "Ctrl+O",
            run: |a, c| a.open(c, None),
        },
        Command {
            name: "Nuevo proyecto",
            keys: "",
            run: |a, c| a.new_project(c),
        },
        Command {
            name: "Importar medios…",
            keys: "Ctrl+I",
            run: |a, c| a.import_dialog(c),
        },
        Command {
            name: "Cargar proyecto de demostración",
            keys: "",
            run: |a, c| a.load_demo(c),
        },
        Command {
            name: "Añadir marcador",
            keys: "M",
            run: |a, _| a.add_marker(),
        },
        Command {
            name: "Exportar…",
            keys: "",
            run: |a, _| a.section = Section::Export,
        },
        Command {
            name: "Guardar versión del montaje",
            keys: "",
            run: |a, _| {
                let n = a.project.snapshots.len() + 1;
                a.edit("Guardar versión", |p| {
                    p.save_snapshot(format!("Versión {n}"))
                });
            },
        },
        Command {
            name: "Cerrar huecos de la pista principal",
            keys: "",
            run: |a, _| {
                a.try_edit("Cerrar huecos", |p| {
                    let t = p.main_track(TrackKind::Video).ok_or("no hay pista")?;
                    p.close_gaps(t)
                        .map(|n| format!("{n} huecos cerrados"))
                        .map_err(|e| e.to_string())
                })
            },
        },
        Command {
            name: "Ajustes",
            keys: "",
            run: |a, _| a.show_settings = true,
        },
        Command {
            name: "Abrir el copiloto IA",
            keys: "",
            run: |a, _| a.right = RightTab::Copilot,
        },
    ]
}

fn fuzzy(hay: &str, needle: &str) -> bool {
    let hay = hay.to_lowercase();
    let mut it = hay.chars();
    needle
        .to_lowercase()
        .chars()
        .filter(|c| !c.is_whitespace())
        .all(|c| it.any(|h| h == c))
}

pub fn palette(app: &mut AstroApp, ctx: &egui::Context) {
    if !app.show_palette {
        return;
    }
    let mut close = false;
    let q = app.palette_query.clone();
    let mut items: Vec<(String, String, Option<fn(&mut AstroApp, &egui::Context)>)> = commands()
        .into_iter()
        .filter(|c| fuzzy(c.name, &q))
        .map(|c| (c.name.to_string(), c.keys.to_string(), Some(c.run)))
        .collect();
    for s in SUGGESTIONS {
        if q.is_empty() || fuzzy(s, &q) {
            items.push((format!("✨ {s}"), "IA".into(), None));
        }
    }
    if q.trim().len() > 3 {
        items.push((
            format!("💬 Preguntar al copiloto: «{q}»"),
            "IA".into(),
            None,
        ));
    }
    app.palette_index = app.palette_index.min(items.len().saturating_sub(1));
    egui::Window::new("paleta")
        .title_bar(false)
        .resizable(false)
        .fixed_size(vec2(560.0, 0.0))
        .anchor(egui::Align2::CENTER_TOP, vec2(0.0, 90.0))
        .frame(
            egui::Frame::window(&ctx.global_style())
                .fill(Color32::from_rgb(0x1f, 0x1f, 0x23))
                .inner_margin(12.0),
        )
        .show(ctx, |ui| {
            let resp = ui.add(
                egui::TextEdit::singleline(&mut app.palette_query)
                    .hint_text("Escribe un comando o pide algo a la IA…")
                    .font(regular(17.0))
                    .desired_width(f32::INFINITY)
                    .margin(vec2(10.0, 8.0)),
            );
            resp.request_focus();
            if resp.changed() {
                app.palette_index = 0;
            }
            ui.add_space(6.0);
            let mut run: Option<usize> = None;
            ui.input(|i| {
                if i.key_pressed(egui::Key::ArrowDown) {
                    app.palette_index = (app.palette_index + 1).min(items.len().saturating_sub(1));
                }
                if i.key_pressed(egui::Key::ArrowUp) {
                    app.palette_index = app.palette_index.saturating_sub(1);
                }
                if i.key_pressed(egui::Key::Enter) {
                    run = Some(app.palette_index);
                }
                if i.key_pressed(egui::Key::Escape) {
                    close = true;
                }
            });
            egui::ScrollArea::vertical()
                .max_height(360.0)
                .show(ui, |ui| {
                    for (i, (name, keys, _)) in items.iter().enumerate() {
                        let sel = i == app.palette_index;
                        let (r, resp) = ui.allocate_exact_size(
                            vec2(ui.available_width(), 32.0),
                            egui::Sense::click(),
                        );
                        if sel {
                            ui.painter().rect_filled(
                                r,
                                CornerRadius::same(8),
                                Color32::from_white_alpha(18),
                            );
                        }
                        ui.painter().text(
                            r.left_center() + vec2(10.0, 0.0),
                            egui::Align2::LEFT_CENTER,
                            name,
                            regular(14.5),
                            Color32::WHITE,
                        );
                        ui.painter().text(
                            r.right_center() - vec2(10.0, 0.0),
                            egui::Align2::RIGHT_CENTER,
                            keys,
                            regular(12.0),
                            if keys == "IA" { PINK } else { SECONDARY },
                        );
                        if resp.clicked() {
                            run = Some(i);
                        }
                        if resp.hovered() {
                            app.palette_index = i;
                        }
                    }
                });
            if let Some(i) = run {
                if let Some((name, _, f)) = items.get(i) {
                    match f {
                        Some(f) => f(app, ctx),
                        None => {
                            let prompt = if name.starts_with("💬") {
                                q.clone()
                            } else {
                                name.trim_start_matches("✨ ").to_string()
                            };
                            app.ask_copilot(prompt);
                        }
                    }
                }
                close = true;
            }
        });
    if close {
        app.show_palette = false;
        app.palette_query.clear();
    }
}

// ---------------------------------------------------------------- ajustes

pub fn settings_window(app: &mut AstroApp, ctx: &egui::Context) {
    if !app.show_settings {
        return;
    }
    let mut open = true;
    egui::Window::new("Ajustes")
        .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .open(&mut open)
        .resizable(false)
        .default_width(520.0)
        .collapsible(false)
        .show(ctx, |ui| {
            let s = &mut app.settings;
            section(ui, "INTELIGENCIA ARTIFICIAL");
            egui::ComboBox::from_label("Proveedor")
                .selected_text(s.provider.kind.label())
                .show_ui(ui, |ui| {
                    for k in ProviderKind::ALL {
                        ui.selectable_value(&mut s.provider.kind, k, k.label());
                    }
                });
            if s.provider.kind != ProviderKind::Local {
                ui.horizontal(|ui| {
                    ui.label("Modelo");
                    let hint = s.provider.model();
                    ui.add(egui::TextEdit::singleline(&mut s.provider.model).hint_text(hint));
                    if s.provider.kind == ProviderKind::Ollama && ui.button("Detectar").clicked() {
                        match astrofilm_ai::openai::ollama_models(&s.provider.base_url()) {
                            Ok(m) => app.ollama_models = m,
                            Err(e) => app.toasts.push(Toast {
                                text: format!("Ollama no responde: {e}"),
                                error: true,
                                until: std::time::Instant::now()
                                    + std::time::Duration::from_secs(5),
                            }),
                        }
                    }
                });
                if s.provider.kind == ProviderKind::Ollama && !app.ollama_models.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        for m in &app.ollama_models {
                            if chip(ui, m, s.provider.model == *m).clicked() {
                                s.provider.model = m.clone();
                            }
                        }
                    });
                }
                ui.horizontal(|ui| {
                    ui.label("URL");
                    let hint = s.provider.base_url();
                    ui.add(egui::TextEdit::singleline(&mut s.provider.base_url).hint_text(hint));
                });
                if s.provider.kind != ProviderKind::Ollama {
                    ui.horizontal(|ui| {
                        ui.label("Variable con la clave");
                        let hint = s.provider.key_env();
                        ui.add(
                            egui::TextEdit::singleline(&mut s.provider.api_key_env).hint_text(hint),
                        );
                    });
                    ui.horizontal(|ui| {
                        ui.label("Clave solo para esta sesión");
                        ui.add(
                            egui::TextEdit::singleline(&mut app.session_key)
                                .password(true)
                                .hint_text("no se guarda en disco"),
                        );
                    });
                    let has = s.provider.api_key().is_some() || !app.session_key.is_empty();
                    let note = if s.provider.kind == ProviderKind::Claude && !has {
                        "Sin clave: se usará `ant auth login` si lo tienes configurado."
                    } else if has {
                        "✓ Clave disponible"
                    } else {
                        "Falta la clave"
                    };
                    ui.label(RichText::new(note).font(regular(12.0)).color(if has {
                        OK
                    } else {
                        SECONDARY
                    }));
                }
            }
            section(ui, "TRANSCRIPCIÓN (WHISPER)");
            ui.horizontal(|ui| {
                ui.label("Servidor");
                ui.add(egui::TextEdit::singleline(&mut s.provider.transcribe_url));
            });
            ui.horizontal(|ui| {
                ui.label("Modelo");
                ui.add(
                    egui::TextEdit::singleline(&mut s.provider.transcribe_model)
                        .desired_width(140.0),
                );
                ui.label("Idioma");
                ui.add(
                    egui::TextEdit::singleline(&mut s.language)
                        .hint_text("auto")
                        .desired_width(60.0),
                );
            });
            ui.label(
                RichText::new(
                    "Compatible con whisper.cpp, faster-whisper-server, Speaches, Groq u OpenAI.",
                )
                .font(regular(11.5))
                .color(SECONDARY),
            );
            section(ui, "EDICIÓN");
            ui.horizontal(|ui| {
                toggle(ui, &mut s.snapping);
                ui.label("Imán en la línea de tiempo");
            });
            ui.horizontal(|ui| {
                if toggle(ui, &mut s.use_proxies).changed() {
                    app.frames
                        .use_proxies
                        .store(s.use_proxies, std::sync::atomic::Ordering::Relaxed);
                    app.frames.reset();
                }
                ui.label("Usar proxies 540p para editar (más fluido)");
            });
            ui.horizontal(|ui| {
                toggle(ui, &mut s.autosave);
                ui.label("Autoguardado cada 30 s");
            });
            section(ui, "DÓNDE SE CONECTA ASTROFILM");
            let mut hosts = s.provider.endpoints();
            if !s.provider.transcribe_url.is_empty() {
                hosts.push(format!(
                    "{} (solo al transcribir)",
                    s.provider.transcribe_url
                ));
            }
            if hosts.is_empty() {
                ui.label(
                    RichText::new("A ningún sitio. Sin cuenta, sin telemetría, sin analíticas.")
                        .color(OK),
                );
            } else {
                for h in hosts {
                    ui.label(RichText::new(format!("· {h}")).color(Color32::from_gray(200)));
                }
                ui.label(
                    RichText::new("Nada más: sin cuenta, sin telemetría, sin analíticas.")
                        .font(regular(12.0))
                        .color(SECONDARY),
                );
            }
            ui.add_space(8.0);
            if ui.button("Guardar ajustes").clicked() {
                s.save();
                app.toasts.push(Toast {
                    text: "Ajustes guardados".into(),
                    error: false,
                    until: std::time::Instant::now() + std::time::Duration::from_secs(3),
                });
            }
        });
    if !open {
        app.settings.save();
        app.show_settings = false;
    }
}
