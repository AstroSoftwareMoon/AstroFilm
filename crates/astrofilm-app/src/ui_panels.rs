//! Barra superior, barra lateral y paneles de la izquierda.

use crate::app::*;
use crate::theme::*;
use crate::widgets::*;
use astrofilm_core::*;
use egui::{
    Align, Align2, Color32, CornerRadius, Layout, RichText, Sense, Stroke, StrokeKind, Ui, vec2,
};

pub fn top_bar(app: &mut AstroApp, ui: &mut Ui) {
    let full = ui.available_rect_before_wrap();
    let rect =
        egui::Rect::from_min_size(full.min + vec2(10.0, 8.0), vec2(full.width() - 20.0, 52.0));
    paint_glass(ui.painter(), rect, 26);
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect.shrink2(vec2(14.0, 0.0)))
            .layout(Layout::left_to_right(Align::Center)),
    );
    let ui = &mut child;

    // Logo + nombre.
    let (lr, _) = ui.allocate_exact_size(vec2(34.0, 34.0), Sense::hover());
    paint_logo(ui.painter(), lr, 1.0);
    ui.label(
        RichText::new("AstroFilm")
            .font(bold(17.0))
            .color(Color32::WHITE),
    );
    ui.add_space(4.0);
    let name = format!("{}{}", app.project.name, if app.dirty { " ·" } else { "" });
    ui.label(RichText::new(name).font(regular(14.0)).color(SECONDARY));

    // Transporte en el centro.
    let center_w = 430.0;
    let space = (ui.available_width() - center_w) / 2.0 - 120.0;
    ui.add_space(space.max(8.0));
    if round_icon(ui, "⏮", 32.0, false, "Al principio (Inicio)").clicked() {
        app.set_playhead(0.0);
    }
    if round_icon(ui, "⏪", 32.0, false, "Fotograma anterior (←)").clicked() {
        let f = 1.0 / app.project.settings.fps;
        app.set_playhead(app.playhead - f);
    }
    let icon = if app.playing { "⏸" } else { "▶" };
    if round_icon(ui, icon, 38.0, true, "Reproducir / pausa (Espacio)").clicked() {
        app.toggle_play();
    }
    if round_icon(ui, "⏩", 32.0, false, "Fotograma siguiente (→)").clicked() {
        let f = 1.0 / app.project.settings.fps;
        app.set_playhead(app.playhead + f);
    }
    if round_icon(ui, "⏭", 32.0, false, "Al final (Fin)").clicked() {
        app.set_playhead(app.project.duration());
    }
    ui.add_space(8.0);
    // Cápsula de tiempo.
    let (tr, _) = ui.allocate_exact_size(vec2(190.0, 36.0), Sense::hover());
    ui.painter()
        .rect_filled(tr, CornerRadius::same(12), Color32::from_black_alpha(90));
    let tc = time::timecode(app.playhead, app.project.settings.fps);
    ui.painter().text(
        tr.left_center() + vec2(12.0, 0.0),
        Align2::LEFT_CENTER,
        tc,
        egui::FontId::monospace(15.0),
        Color32::WHITE,
    );
    ui.painter().text(
        tr.right_center() - vec2(12.0, 0.0),
        Align2::RIGHT_CENTER,
        time::short(app.project.duration()),
        regular(12.0),
        SECONDARY,
    );

    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        if gradient_button(ui, "⬆  Exportar").clicked() {
            app.section = Section::Export;
        }
        ui.add_space(4.0);
        if round_icon(ui, "⚙", 32.0, false, "Ajustes").clicked() {
            app.show_settings = true;
        }
        if round_icon(ui, "⌘", 32.0, false, "Paleta de comandos (Ctrl+K)").clicked() {
            app.show_palette = true;
        }
        ui.add_enabled_ui(app.history.can_redo(), |ui| {
            if round_icon(
                ui,
                "⟳",
                32.0,
                false,
                &format!("Rehacer {}", app.history.redo_label().unwrap_or("")),
            )
            .clicked()
            {
                app.redo();
            }
        });
        ui.add_enabled_ui(app.history.can_undo(), |ui| {
            if round_icon(
                ui,
                "⟲",
                32.0,
                false,
                &format!("Deshacer {}", app.history.undo_label().unwrap_or("")),
            )
            .clicked()
            {
                app.undo();
            }
        });
        if let Some((f, label)) = &app.job_progress {
            ui.add_space(6.0);
            ui.add(egui::Spinner::new().color(PINK));
            ui.label(
                RichText::new(short(label, 28))
                    .font(regular(12.5))
                    .color(LILAC),
            );
            let _ = f;
        }
    });
}

pub fn sidebar(app: &mut AstroApp, ui: &mut Ui) {
    ui.add_space(6.0);
    // Buscador (filtra medios).
    let resp = ui.add(
        egui::TextEdit::singleline(&mut app.media_filter)
            .hint_text("🔍  Buscar medios")
            .desired_width(f32::INFINITY),
    );
    if resp.changed() {
        app.section = Section::Media;
    }
    ui.add_space(8.0);
    for (s, icon, label) in Section::ALL {
        if nav_item(ui, icon, label, app.section == s).clicked() {
            app.section = s;
        }
        if s == Section::Audio {
            ui.add_space(4.0);
            ui.separator();
            ui.add_space(4.0);
        }
    }
    ui.add_space(4.0);
    ui.separator();
    if nav_item(ui, "💬", "Copiloto IA", app.right == RightTab::Copilot).clicked() {
        app.right = if app.right == RightTab::Copilot {
            RightTab::Inspector
        } else {
            RightTab::Copilot
        };
    }
    if nav_item(ui, "+", "Importar…", false).clicked() {
        app.import_dialog(ui.ctx());
    }
    ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
        ui.add_space(8.0);
        if nav_item(ui, "⚙", "Ajustes", app.show_settings).clicked() {
            app.show_settings = true;
        }
        ui.separator();
        let ff = app
            .ffmpeg
            .clone()
            .unwrap_or_else(|| "FFmpeg no encontrado".into());
        ui.label(
            RichText::new(format!("Rust · {ff}"))
                .font(regular(11.0))
                .color(Color32::from_gray(110)),
        );
    });
}

pub fn left_panel(app: &mut AstroApp, ui: &mut Ui) {
    let title = Section::ALL
        .iter()
        .find(|s| s.0 == app.section)
        .map(|s| s.2)
        .unwrap_or("");
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        ui.heading(title);
    });
    ui.add_space(4.0);
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| match app.section {
            Section::Media => media_panel(app, ui),
            Section::Titles => titles_panel(app, ui),
            Section::Effects => effects_panel(app, ui),
            Section::Transitions => transitions_panel(app, ui),
            Section::Audio => audio_panel(app, ui),
            Section::Export => export_panel(app, ui),
            Section::Versions => versions_panel(app, ui),
        });
}

fn card(ui: &mut Ui, height: f32) -> (egui::Rect, egui::Response) {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(vec2(w, height), Sense::click_and_drag());
    let fill = if resp.hovered() { RAISED_HI } else { RAISED };
    ui.painter().rect_filled(rect, CornerRadius::same(12), fill);
    (rect, resp)
}

fn media_panel(app: &mut AstroApp, ui: &mut Ui) {
    ui.horizontal(|ui| {
        if ui.button("+ Importar").clicked() {
            app.import_dialog(ui.ctx());
        }
        if app.project.media.is_empty()
            && ui
                .button("✨ Demo")
                .on_hover_text("Genera medios de ejemplo con FFmpeg")
                .clicked()
        {
            app.load_demo(ui.ctx());
        }
    });
    ui.add_space(6.0);
    if app.project.media.is_empty() {
        ui.label(RichText::new("Arrastra aquí vídeos, música o imágenes.").color(SECONDARY));
        return;
    }
    let filter = app.media_filter.to_lowercase();
    let media: Vec<MediaAsset> = app
        .project
        .media
        .iter()
        .filter(|m| filter.is_empty() || m.name.to_lowercase().contains(&filter))
        .cloned()
        .collect();
    for a in media {
        let (rect, resp) = card(ui, 64.0);
        let thumb = egui::Rect::from_min_size(rect.min + vec2(6.0, 6.0), vec2(92.0, 52.0));
        ui.painter().rect_filled(thumb, CornerRadius::same(8), DEEP);
        if let Some((texs, _)) = app.strips.get(&a.id).filter(|(t, _)| !t.is_empty()) {
            if let Some(t) = texs.get(texs.len() / 3) {
                ui.painter().image(
                    t.id(),
                    thumb,
                    egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                    Color32::WHITE,
                );
            }
        } else if a.kind == MediaKind::Audio {
            let wave = app.waves.get(&a.id);
            let p = ui.painter();
            if let Some((w, _)) = wave {
                let n = 40;
                for i in 0..n {
                    let v = w.get(i * w.len() / n).copied().unwrap_or(0.0);
                    let x = thumb.left() + 6.0 + i as f32 * (thumb.width() - 12.0) / n as f32;
                    let h = (v * thumb.height() * 0.8).max(1.0);
                    p.line_segment(
                        [
                            egui::pos2(x, thumb.center().y - h / 2.0),
                            egui::pos2(x, thumb.center().y + h / 2.0),
                        ],
                        Stroke::new(1.5, brand(i as f32 / n as f32)),
                    );
                }
            } else {
                p.text(
                    thumb.center(),
                    Align2::CENTER_CENTER,
                    "🎵",
                    regular(20.0),
                    LILAC,
                );
            }
        }
        let kind = match a.kind {
            MediaKind::Video => "Vídeo",
            MediaKind::Audio => "Audio",
            MediaKind::Image => "Imagen",
        };
        let info = if a.kind == MediaKind::Image {
            format!("{kind} · {}×{}", a.width, a.height)
        } else {
            format!("{kind} · {}", time::short(a.duration))
        };
        ui.painter().text(
            rect.min + vec2(108.0, 14.0),
            Align2::LEFT_TOP,
            short(&a.name, 22),
            semibold(13.5),
            Color32::WHITE,
        );
        ui.painter().text(
            rect.min + vec2(108.0, 34.0),
            Align2::LEFT_TOP,
            info,
            regular(12.0),
            SECONDARY,
        );
        if let Some(bpm) = a.bpm {
            ui.painter().text(
                rect.right_top() + vec2(-10.0, 10.0),
                Align2::RIGHT_TOP,
                format!("♪ {bpm:.0}"),
                regular(11.5),
                PINK,
            );
        }
        resp.dnd_set_drag_payload(a.id);
        let resp =
            resp.on_hover_text("Doble clic: añadir al final · Arrastra a la línea de tiempo");
        if resp.double_clicked() {
            let id = a.id;
            app.try_edit("Añadir clip", |p| {
                p.append_asset(id, None)
                    .map(|_| String::new())
                    .map_err(|e| e.to_string())
            });
        }
        resp.context_menu(|ui| {
            if ui.button("Añadir al final").clicked() {
                let id = a.id;
                app.try_edit("Añadir clip", |p| {
                    p.append_asset(id, None)
                        .map(|_| String::new())
                        .map_err(|e| e.to_string())
                });
                ui.close();
            }
            if ui.button("Insertar en el cabezal").clicked() {
                let (id, t) = (a.id, app.playhead);
                app.try_edit("Insertar clip", |p| {
                    let asset = p.asset(id).cloned().ok_or("medio no encontrado")?;
                    let tr = p.track_for_asset(&asset).ok_or("no hay pista")?;
                    p.place_asset(id, tr, t, true)
                        .map(|_| String::new())
                        .map_err(|e| e.to_string())
                });
                ui.close();
            }
            if a.kind == MediaKind::Audio && ui.button("Analizar ritmo").clicked() {
                let id = a.id;
                app.spawn_project_job("Analizando ritmo", move |p, audio, _| {
                    astrofilm_media::ops::analyze_beats(p, audio, id)
                        .map(|(bpm, n)| format!("{bpm:.0} BPM · {n} pulsos"))
                        .map_err(|e| e.to_string())
                });
                ui.close();
            }
            if a.kind == MediaKind::Video && ui.button("Crear proxy 540p").clicked() {
                let (id, path) = (a.id, a.path.clone());
                app.spawn_project_job("Creando proxy", move |p, _, _| {
                    let dir = path
                        .parent()
                        .unwrap_or(std::path::Path::new("."))
                        .join(".astrofilm-proxies");
                    let out = astrofilm_media::export::make_proxy(&path, &dir)
                        .map_err(|e| e.to_string())?;
                    p.asset_mut(id).unwrap().proxy = Some(out);
                    Ok("Proxy listo: actívalo en Ajustes".into())
                });
                ui.close();
            }
            if ui.button("Transcribir").clicked() {
                transcribe(app, a.id);
                ui.close();
            }
        });
        ui.add_space(4.0);
    }
}

pub fn transcribe(app: &mut AstroApp, asset: Id) {
    let cfg = app.settings.provider.clone();
    let lang = app.settings.language.clone();
    app.spawn_project_job("Transcribiendo", move |p, _, _| {
        let l = if lang.is_empty() {
            None
        } else {
            Some(lang.as_str())
        };
        astrofilm_ai::transcribe::transcribe_asset(&cfg, p, asset, l)
            .map(|n| format!("{n} palabras transcritas"))
            .map_err(|e| format!("{e:#}"))
    });
}

fn titles_panel(app: &mut AstroApp, ui: &mut Ui) {
    ui.add(
        egui::TextEdit::multiline(&mut app.title_text)
            .desired_rows(2)
            .desired_width(f32::INFINITY),
    );
    ui.add_space(6.0);
    let presets: Vec<(&str, TextStyle)> = vec![
        (
            "Astro",
            TextStyle {
                anim: TextAnim::Pop,
                ..TextStyle::astro()
            },
        ),
        ("Limpio", TextStyle::default()),
        (
            "Rótulo inferior",
            TextStyle {
                size: 54.0,
                y: 0.8,
                background: Some(Rgba([0.05, 0.02, 0.1, 0.72])),
                anim: TextAnim::SlideUp,
                shadow: false,
                ..TextStyle::default()
            },
        ),
        (
            "Máquina de escribir",
            TextStyle {
                anim: TextAnim::Typewriter,
                size: 72.0,
                ..TextStyle::default()
            },
        ),
        ("Subtítulo", TextStyle::subtitle()),
        (
            "Neón",
            TextStyle {
                color: Rgba::ASTRO_PINK,
                outline: 3.0,
                outline_color: Rgba([0.48, 0.0, 1.0, 1.0]),
                anim: TextAnim::Fade,
                ..TextStyle::default()
            },
        ),
    ];
    for (name, style) in presets {
        let (rect, resp) = card(ui, 58.0);
        let preview = egui::Rect::from_min_size(rect.min + vec2(8.0, 8.0), vec2(110.0, 42.0));
        ui.painter()
            .rect_filled(preview, CornerRadius::same(8), DEEP);
        let col = |c: Rgba| {
            Color32::from_rgb(
                (c.0[0] * 255.0) as u8,
                (c.0[1] * 255.0) as u8,
                (c.0[2] * 255.0) as u8,
            )
        };
        if style.color2.is_some() {
            let g = ui
                .painter()
                .layout_no_wrap("Aa".into(), bold(24.0), Color32::WHITE);
            let pos = preview.center() - g.size() / 2.0;
            ui.painter()
                .galley_with_override_text_color(pos, g, lerp_color(VIOLET, PINK, 0.6));
        } else {
            if let Some(bg) = style.background {
                ui.painter().rect_filled(
                    preview.shrink2(vec2(18.0, 10.0)),
                    CornerRadius::same(4),
                    col(bg).gamma_multiply(bg.0[3]),
                );
            }
            ui.painter().text(
                preview.center(),
                Align2::CENTER_CENTER,
                "Aa",
                bold(22.0),
                col(style.color),
            );
        }
        ui.painter().text(
            rect.min + vec2(130.0, 14.0),
            Align2::LEFT_TOP,
            name,
            semibold(14.0),
            Color32::WHITE,
        );
        ui.painter().text(
            rect.min + vec2(130.0, 33.0),
            Align2::LEFT_TOP,
            style.anim.label(),
            regular(12.0),
            SECONDARY,
        );
        if resp.on_hover_text("Clic: añadir en el cabezal").clicked() {
            let (text, t) = (app.title_text.clone(), app.playhead);
            app.try_edit("Añadir título", move |p| {
                p.add_text(&text, t, 3.0, style, None)
                    .map(|_| String::new())
                    .map_err(|e| e.to_string())
            });
        }
        ui.add_space(4.0);
    }
    ui.add_space(6.0);
    section(ui, "SUBTÍTULOS");
    if ui
        .button("💬  Generar subtítulos desde la transcripción")
        .clicked()
    {
        app.try_edit("Subtítulos", |p| {
            astrofilm_ai::captions::generate(p, 32)
                .map(|n| format!("{n} subtítulos"))
                .map_err(|e| e.to_string())
        });
    }
    if ui.button("Importar SRT…").clicked()
        && let Some(f) = rfd::FileDialog::new()
            .add_filter("Subtítulos", &["srt"])
            .pick_file()
        && let Ok(src) = std::fs::read_to_string(&f)
    {
        let cues = subtitles::parse_srt(&src);
        app.try_edit("Importar SRT", move |p| {
            for (a, b, t) in &cues {
                p.add_text(t, *a, b - a, TextStyle::subtitle(), None)
                    .map_err(|e| e.to_string())?;
            }
            Ok(format!("{} subtítulos importados", cues.len()))
        });
    }
}

fn effects_panel(app: &mut AstroApp, ui: &mut Ui) {
    let sel = app.selected_clip();
    if sel.is_none() {
        ui.label(
            RichText::new("Selecciona un clip en la línea de tiempo para aplicarle efectos.")
                .color(SECONDARY),
        );
    }
    section(ui, "LOOKS DE COLOR");
    ui.horizontal_wrapped(|ui| {
        for look in looks::LOOKS {
            if chip(ui, look.name.split(' ').next().unwrap_or(look.name), false)
                .on_hover_text(look.name)
                .clicked()
            {
                let g = (look.grade)();
                let n = app.edit("Look", |p| p.apply_grade(sel, |gr| *gr = g.clone()));
                match n {
                    Ok(n) => app.toast(format!("«{}» en {n} clips", look.name)),
                    Err(e) => app.error(e.to_string()),
                }
            }
        }
    });
    ui.label(
        RichText::new("Sin clip seleccionado, el look se aplica a todo.")
            .font(regular(11.5))
            .color(SECONDARY),
    );
    section(ui, "EFECTOS");
    for e in Effect::catalog() {
        let (rect, resp) = card(ui, 40.0);
        ui.painter().text(
            rect.left_center() + vec2(14.0, 0.0),
            Align2::LEFT_CENTER,
            e.label(),
            semibold(14.0),
            Color32::WHITE,
        );
        ui.painter().text(
            rect.right_center() - vec2(14.0, 0.0),
            Align2::RIGHT_CENTER,
            "+",
            regular(16.0),
            PINK,
        );
        if resp.clicked() {
            match sel {
                Some(id) => {
                    let e2 = e.clone();
                    app.edit("Añadir efecto", |p| {
                        if let Some(c) = p.clip_mut(id) {
                            c.effects.push(e2);
                        }
                    });
                    app.right = RightTab::Inspector;
                }
                None => app.toast("Selecciona antes un clip"),
            }
        }
        ui.add_space(3.0);
    }
    section(ui, "CAPA DE AJUSTE");
    if ui
        .button("Añadir capa de ajuste en el cabezal")
        .on_hover_text("Sus efectos afectan a todo lo que hay debajo")
        .clicked()
    {
        let t = app.playhead;
        app.try_edit("Capa de ajuste", move |p| {
            let tr = p
                .tracks
                .iter()
                .find(|t| t.kind == TrackKind::Video)
                .map(|t| t.id)
                .ok_or("no hay pista de vídeo")?;
            let id = p.alloc_id();
            let mut c = Clip::new(id, "Ajuste", ClipSource::Adjustment, t, 0.0, 5.0);
            c.effects.push(Effect::Grade(Grade::default()));
            p.place_clip(c, tr, false)
                .map(|_| String::new())
                .map_err(|e| e.to_string())
        });
    }
    section(ui, "ANÁLISIS");
    if ui.button("🎨 Igualar color al clip anterior").clicked() {
        if let Some(id) = sel {
            let prev = app.project.clip(id).and_then(|(t, c)| {
                t.clips
                    .iter()
                    .filter(|o| o.end() <= c.start + 1e-6)
                    .next_back()
                    .map(|o| o.id)
            });
            match prev {
                Some(r) => app.spawn_project_job("Igualando color", move |p, _, _| {
                    astrofilm_media::ops::match_color(p, id, r)
                        .map(|_| "Color igualado".into())
                        .map_err(|e| e.to_string())
                }),
                None => app.toast("No hay clip anterior en la pista"),
            }
        } else {
            app.toast("Selecciona antes un clip");
        }
    }
    if ui.button("✂ Detectar escenas y cortar").clicked() {
        if let Some(id) = sel {
            app.spawn_project_job("Detectando escenas", move |p, _, _| {
                astrofilm_media::ops::split_scenes(p, id)
                    .map(|n| format!("{n} cambios de plano"))
                    .map_err(|e| e.to_string())
            });
        } else {
            app.toast("Selecciona antes un clip de vídeo");
        }
    }
}

fn transitions_panel(app: &mut AstroApp, ui: &mut Ui) {
    let sel = app.selected_clip();
    ui.label(
        RichText::new(if sel.is_some() {
            "Clic: transición de entrada para el clip seleccionado."
        } else {
            "Clic: entre todos los clips de la pista principal."
        })
        .color(SECONDARY),
    );
    ui.add_space(4.0);
    let w = (ui.available_width() - 8.0) / 2.0;
    egui::Grid::new("transiciones")
        .num_columns(2)
        .spacing(vec2(8.0, 8.0))
        .show(ui, |ui| {
            for (i, k) in TransitionKind::ALL.into_iter().enumerate() {
                let (rect, resp) = ui.allocate_exact_size(vec2(w, 78.0), Sense::click());
                let p = ui.painter();
                p.rect_filled(
                    rect,
                    CornerRadius::same(12),
                    if resp.hovered() { RAISED_HI } else { RAISED },
                );
                let icon =
                    egui::Rect::from_min_size(rect.min + vec2(10.0, 10.0), vec2(w - 20.0, 36.0));
                // Miniatura animada de la transición.
                let t = ((ui.input(|i| i.time) * 0.6 + i as f64 * 0.13) % 1.0) as f32;
                paint_transition_icon(p, icon, k, if resp.hovered() { t } else { 0.55 });
                p.text(
                    rect.center_bottom() - vec2(0.0, 14.0),
                    Align2::CENTER_CENTER,
                    k.label(),
                    regular(12.5),
                    Color32::WHITE,
                );
                if resp.hovered() {
                    ui.ctx().request_repaint();
                }
                if resp.clicked() {
                    let targets: Vec<Id> = match sel {
                        Some(id) => vec![id],
                        None => app
                            .project
                            .main_track(TrackKind::Video)
                            .and_then(|t| app.project.track(t))
                            .map(|t| t.clips.iter().map(|c| c.id).collect())
                            .unwrap_or_default(),
                    };
                    let single = sel.is_some();
                    app.try_edit("Transición", move |p| {
                        let mut n = 0;
                        for id in targets {
                            if single || p.previous_adjacent(id).is_some() {
                                p.set_transition(id, k, 0.6).map_err(|e| e.to_string())?;
                                n += 1;
                            }
                        }
                        Ok(format!("{n} transiciones «{}»", k.label()))
                    });
                }
                if i % 2 == 1 {
                    ui.end_row();
                }
            }
        });
}

fn paint_transition_icon(p: &egui::Painter, r: egui::Rect, k: TransitionKind, t: f32) {
    let a = Color32::from_rgb(0x3a, 0x1d, 0x6e);
    let b = Color32::from_rgb(0xb0, 0x08, 0x78);
    p.rect_filled(r, CornerRadius::same(6), a);
    let cr = CornerRadius::same(6);
    match k {
        TransitionKind::Crossfade | TransitionKind::Blur => {
            p.rect_filled(r, cr, b.gamma_multiply(t));
        }
        TransitionKind::DipToBlack | TransitionKind::DipToWhite => {
            let c = if k == TransitionKind::DipToBlack {
                Color32::BLACK
            } else {
                Color32::WHITE
            };
            let (base, amt) = if t < 0.5 {
                (a, t * 2.0)
            } else {
                (b, (1.0 - t) * 2.0)
            };
            p.rect_filled(r, cr, base);
            p.rect_filled(r, cr, c.gamma_multiply(amt));
        }
        TransitionKind::WipeLeft => {
            p.rect_filled(
                egui::Rect::from_min_max(r.min, egui::pos2(r.left() + r.width() * t, r.bottom())),
                cr,
                b,
            );
        }
        TransitionKind::WipeUp => {
            p.rect_filled(
                egui::Rect::from_min_max(egui::pos2(r.left(), r.bottom() - r.height() * t), r.max),
                cr,
                b,
            );
        }
        TransitionKind::SlideLeft => {
            p.rect_filled(
                egui::Rect::from_min_max(egui::pos2(r.right() - r.width() * t, r.top()), r.max),
                cr,
                b,
            );
        }
        TransitionKind::Zoom => {
            p.rect_filled(
                egui::Rect::from_center_size(r.center(), r.size() * t),
                cr,
                b,
            );
        }
        TransitionKind::Eclipse => {
            let s = r.height() * (0.3 + 1.6 * t);
            paint_logo(p, egui::Rect::from_center_size(r.center(), vec2(s, s)), 1.0);
        }
    }
    p.rect_stroke(
        r,
        cr,
        Stroke::new(1.0, Color32::from_white_alpha(25)),
        StrokeKind::Inside,
    );
}

fn audio_panel(app: &mut AstroApp, ui: &mut Ui) {
    section(ui, "AUTOMÁTICO (LOCAL, SIN NUBE)");
    let actions: [(&str, &str, &str); 5] = [
        (
            "🔇  Quitar silencios",
            "remove_silences",
            "Corta las pausas de la voz y cierra los huecos",
        ),
        (
            "♪  Cortar al ritmo",
            "cut_to_beat",
            "Mueve los cortes a los pulsos de la música",
        ),
        (
            "🔊  Ducking automático",
            "auto_duck",
            "Baja la música cuando hay voz",
        ),
        (
            "📏  Normalizar a −14 LUFS",
            "normalize_loudness",
            "Sonoridad estándar de YouTube y Spotify (EBU R128)",
        ),
        (
            "💬  Subtítulos karaoke",
            "generate_captions",
            "A partir de la transcripción",
        ),
    ];
    for (label, tool, tip) in actions {
        let (rect, resp) = card(ui, 50.0);
        ui.painter().text(
            rect.left_top() + vec2(14.0, 9.0),
            Align2::LEFT_TOP,
            label,
            semibold(14.0),
            Color32::WHITE,
        );
        ui.painter().text(
            rect.left_top() + vec2(14.0, 29.0),
            Align2::LEFT_TOP,
            tip,
            regular(11.5),
            SECONDARY,
        );
        if resp.clicked() {
            let tool = tool.to_string();
            let playhead = app.playhead;
            app.spawn_project_job(
                label.trim_start_matches(|c: char| !c.is_alphabetic()),
                move |p, audio, _| {
                    let mut tb = astrofilm_ai::Toolbox::new(p, audio);
                    tb.playhead = playhead;
                    tb.call(&tool, &serde_json::json!({}))
                        .map_err(|e| e.to_string())
                },
            );
        }
        ui.add_space(4.0);
    }
    section(ui, "PISTAS");
    let tracks: Vec<(Id, String, TrackKind, bool, f32)> = app
        .project
        .tracks
        .iter()
        .filter(|t| t.kind != TrackKind::Text)
        .map(|t| (t.id, t.name.clone(), t.kind, t.muted, t.volume_db))
        .collect();
    for (id, name, _kind, muted, vol) in tracks {
        ui.horizontal(|ui| {
            let mut m = !muted;
            if toggle(ui, &mut m).changed() {
                app.edit("Silenciar pista", |p| p.track_mut(id).map(|t| t.muted = !m));
            }
            ui.label(RichText::new(&name).font(semibold(13.5)));
            let mut v = vol;
            if ui
                .add(
                    egui::Slider::new(&mut v, -40.0..=12.0)
                        .suffix(" dB")
                        .show_value(true),
                )
                .changed()
            {
                app.edit("Volumen de pista", |p| {
                    p.track_mut(id).map(|t| t.volume_db = v)
                });
            }
        });
    }
    let mut mg = app.project.settings.master_gain_db;
    ui.horizontal(|ui| {
        ui.label(RichText::new("General").font(semibold(13.5)));
        if ui
            .add(egui::Slider::new(&mut mg, -24.0..=12.0).suffix(" dB"))
            .changed()
        {
            app.edit("Ganancia general", |p| p.settings.master_gain_db = mg);
        }
    });
}

fn export_panel(app: &mut AstroApp, ui: &mut Ui) {
    section(ui, "FORMATO");
    egui::ComboBox::from_id_salt("preset")
        .width(ui.available_width() - 8.0)
        .selected_text(astrofilm_media::Preset::ALL[app.export_preset].label())
        .show_ui(ui, |ui| {
            for (i, p) in astrofilm_media::Preset::ALL.iter().enumerate() {
                ui.selectable_value(&mut app.export_preset, i, p.label());
            }
        });
    ui.add(egui::Slider::new(&mut app.export_quality, 10..=100).text("Calidad"));
    section(ui, "UNA EDICIÓN, TODAS LAS PANTALLAS");
    if app.export_formats.len() != app.project.formats.len() {
        app.export_formats.resize(app.project.formats.len(), false);
    }
    for (i, f) in app.project.formats.clone().iter().enumerate() {
        ui.horizontal(|ui| {
            toggle(ui, &mut app.export_formats[i]);
            let label = if i == 0 {
                format!(
                    "{}×{} (proyecto)",
                    app.project.settings.width, app.project.settings.height
                )
            } else {
                f.name.clone()
            };
            ui.label(RichText::new(label).font(semibold(13.5)));
            if f.reframe && i > 0 {
                ui.label(
                    RichText::new("· reencuadre IA")
                        .font(regular(11.5))
                        .color(PINK),
                );
            }
        });
    }
    if app.export_formats.iter().skip(1).any(|x| *x)
        && app
            .project
            .media
            .iter()
            .all(|m| m.saliency.is_empty() || m.kind != MediaKind::Video)
        && ui
            .button("🎯 Analizar la acción para reencuadrar")
            .clicked()
    {
        app.spawn_project_job("Analizando para reencuadrar", |p, _, _| {
            astrofilm_media::ops::auto_reframe(p)
                .map(|n| format!("{n} vídeos analizados"))
                .map_err(|e| e.to_string())
        });
    }
    section(ui, "ARCHIVO");
    ui.horizontal(|ui| {
        ui.label("Nombre");
        ui.add(egui::TextEdit::singleline(&mut app.export_name).desired_width(f32::INFINITY));
    });
    let dir = app
        .settings
        .export_dir
        .clone()
        .or_else(dirs::video_dir)
        .map(|d| d.display().to_string())
        .unwrap_or_else(|| ".".into());
    ui.horizontal(|ui| {
        ui.label(RichText::new(short(&dir, 34)).color(SECONDARY));
        if ui.small_button("Cambiar…").clicked()
            && let Some(d) = rfd::FileDialog::new().pick_folder()
        {
            app.settings.export_dir = Some(d);
            app.settings.save();
        }
    });
    ui.checkbox(&mut app.export_srt, "Exportar también subtítulos .srt");
    ui.add_space(8.0);
    ui.vertical_centered(|ui| {
        if gradient_button(ui, "⬆  Exportar").clicked() {
            app.start_export();
        }
    });
    if !app.exports.is_empty() {
        section(ui, "COLA");
        let mut cancel = None;
        for (i, j) in app.exports.iter().enumerate().rev() {
            ui.horizontal(|ui| {
                ui.label(RichText::new(&j.name).font(semibold(13.0)));
                match &j.done {
                    Some(Ok(())) => {
                        ui.label(RichText::new("✓ listo").color(OK));
                    }
                    Some(Err(e)) => {
                        ui.label(RichText::new(format!("× {}", short(e, 40))).color(DESTRUCTIVE));
                    }
                    None => {
                        if ui.small_button("×").on_hover_text("Cancelar").clicked() {
                            cancel = Some(i);
                        }
                    }
                }
            });
            ui.add(
                egui::ProgressBar::new(j.progress)
                    .desired_height(6.0)
                    .fill(PINK),
            );
            ui.label(
                RichText::new(j.path.display().to_string())
                    .font(regular(11.0))
                    .color(SECONDARY),
            );
        }
        if let Some(i) = cancel {
            app.exports[i]
                .cancel
                .store(true, std::sync::atomic::Ordering::Relaxed);
        }
    }
}

fn versions_panel(app: &mut AstroApp, ui: &mut Ui) {
    ui.label(RichText::new("Guarda montajes alternativos sin duplicar archivos: prueba ideas y vuelve atrás cuando quieras.").color(SECONDARY));
    ui.add_space(4.0);
    if ui.button("+ Guardar versión actual").clicked() {
        let n = app.project.snapshots.len() + 1;
        app.edit("Guardar versión", |p| {
            p.save_snapshot(format!("Versión {n}"))
        });
    }
    ui.add_space(6.0);
    let mut restore = None;
    for (i, s) in app.project.snapshots.iter().enumerate().rev() {
        let (rect, resp) = card(ui, 50.0);
        let clips: usize = s.tracks.iter().map(|t| t.clips.len()).sum();
        let dur = s.tracks.iter().map(|t| t.end()).fold(0.0, f64::max);
        ui.painter().text(
            rect.left_top() + vec2(14.0, 9.0),
            Align2::LEFT_TOP,
            &s.name,
            semibold(14.0),
            Color32::WHITE,
        );
        ui.painter().text(
            rect.left_top() + vec2(14.0, 29.0),
            Align2::LEFT_TOP,
            format!("{clips} clips · {}", time::short(dur)),
            regular(11.5),
            SECONDARY,
        );
        ui.painter().text(
            rect.right_center() - vec2(14.0, 0.0),
            Align2::RIGHT_CENTER,
            "Restaurar",
            regular(12.0),
            PINK,
        );
        if resp.clicked() {
            restore = Some(i);
        }
        ui.add_space(4.0);
    }
    if let Some(i) = restore {
        app.edit("Restaurar versión", |p| p.restore_snapshot(i));
        app.toast("Versión restaurada (la anterior quedó guardada)");
    }
    section(ui, "HISTORIAL");
    for l in app.history.labels().take(14) {
        ui.label(
            RichText::new(format!("· {l}"))
                .font(regular(12.5))
                .color(Color32::from_gray(180)),
        );
    }
}
