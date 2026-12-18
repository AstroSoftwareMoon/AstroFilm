//! La línea de tiempo: pistas, clips con miniaturas y ondas, imán,
//! recortes por los bordes, marcadores, pulsos y cabezal.

use crate::app::*;
use crate::theme::*;
use crate::widgets::*;
use astrofilm_core::*;
use egui::{
    Align2, Color32, CornerRadius, CursorIcon, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, pos2,
    vec2,
};

const HEADER_W: f32 = 150.0;
const RULER_H: f32 = 30.0;

fn track_h(k: TrackKind) -> f32 {
    match k {
        TrackKind::Video => 66.0,
        TrackKind::Audio => 52.0,
        TrackKind::Text => 34.0,
    }
}

fn clip_color(p: &Project, c: &Clip) -> Color32 {
    if let Some(l) = c.label {
        return Color32::from_rgb(
            (l.0[0] * 255.0) as u8,
            (l.0[1] * 255.0) as u8,
            (l.0[2] * 255.0) as u8,
        )
        .gamma_multiply(0.75);
    }
    match &c.source {
        ClipSource::Media { asset } => match p.asset(*asset).map(|a| a.kind) {
            Some(MediaKind::Audio) => CLIP_AUDIO,
            _ => CLIP_VIDEO,
        },
        ClipSource::Text { .. } => CLIP_TEXT,
        _ => CLIP_OTHER,
    }
}

pub fn toolbar(app: &mut AstroApp, ui: &mut Ui) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        if round_icon(ui, "✂", 30.0, false, "Cortar en el cabezal (S)").clicked() {
            app.split_at_playhead();
        }
        if round_icon(ui, "🗑", 30.0, false, "Borrar (Supr) · con rizo: Mayús+Supr").clicked() {
            app.delete_selection(false);
        }
        if round_icon(ui, "🗐", 30.0, false, "Duplicar (Ctrl+D)").clicked() {
            app.duplicate_selection();
        }
        if round_icon(ui, "⚑", 30.0, false, "Marcador (M)").clicked() {
            app.add_marker();
        }
        ui.add_space(6.0);
        let snap = app.settings.snapping;
        if chip(ui, "↔ Imán", snap)
            .on_hover_text("Ajustar a cortes y marcadores")
            .clicked()
        {
            app.settings.snapping = !snap;
        }
        ui.add_space(8.0);
        ui.label(
            egui::RichText::new(format!(
                "{} clips · {} pistas",
                app.project.all_clips().count(),
                app.project.tracks.len()
            ))
            .font(regular(12.0))
            .color(SECONDARY),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui
                .button("Ajustar")
                .on_hover_text("Ver todo el proyecto")
                .clicked()
            {
                let w = ui.available_width().max(400.0) + 200.0;
                app.zoom = ((w - HEADER_W - 60.0) / app.project.duration().max(1.0) as f32)
                    .clamp(2.0, 800.0);
                app.scroll = 0.0;
            }
            ui.add(
                egui::Slider::new(&mut app.zoom, 2.0..=800.0)
                    .logarithmic(true)
                    .show_value(false),
            );
            ui.label(egui::RichText::new("🔍").color(SECONDARY));
            if ui.button("+ Pista").clicked() {
                app.edit("Nueva pista", |p| {
                    let n = p
                        .tracks
                        .iter()
                        .filter(|t| t.kind == TrackKind::Video)
                        .count()
                        + 1;
                    let id = p.add_track(TrackKind::Video, &format!("V{n}"));
                    // Encima de las demás pistas de vídeo.
                    let t = p.tracks.pop().unwrap();
                    let pos = p
                        .tracks
                        .iter()
                        .position(|t| t.kind == TrackKind::Video)
                        .unwrap_or(0);
                    p.tracks.insert(pos, t);
                    id
                });
            }
        });
    });
}

pub fn timeline(app: &mut AstroApp, ui: &mut Ui) {
    let area = ui.available_rect_before_wrap();
    let bg_resp = ui.allocate_rect(area, Sense::click_and_drag());
    let painter = ui.painter_at(area);
    let lanes = Rect::from_min_max(pos2(area.left() + HEADER_W, area.top()), area.max);
    painter.rect_filled(area, CornerRadius::same(12), DEEP);

    let zoom = app.zoom as f64;
    let scroll = app.scroll as f64;
    let x_of = |t: f64| lanes.left() + (t * zoom - scroll) as f32;
    let t_of = |x: f32| ((x - lanes.left()) as f64 + scroll) / zoom;

    // Zoom y desplazamiento con la rueda.
    if ui.rect_contains_pointer(area) {
        let (delta, ctrl, pointer) = ui.input(|i| {
            (
                i.smooth_scroll_delta,
                i.modifiers.command || i.modifiers.ctrl,
                i.pointer.hover_pos(),
            )
        });
        if ctrl && delta.y != 0.0 {
            let anchor_x = pointer.map(|p| p.x).unwrap_or(lanes.center().x);
            let t_anchor = t_of(anchor_x);
            app.zoom = (app.zoom * (1.0 + delta.y * 0.003)).clamp(2.0, 800.0);
            app.scroll =
                (t_anchor * app.zoom as f64 - (anchor_x - lanes.left()) as f64).max(0.0) as f32;
        } else if delta.x != 0.0 || delta.y != 0.0 {
            app.scroll = (app.scroll - delta.x - delta.y).max(0.0);
        }
    }
    // Seguir el cabezal al reproducir.
    if app.playing {
        let px = x_of(app.playhead);
        if px > lanes.right() - 40.0 || px < lanes.left() {
            app.scroll = ((app.playhead * zoom) as f32 - lanes.width() * 0.2).max(0.0);
        }
    }

    // ---- regla
    let ruler = Rect::from_min_max(
        pos2(lanes.left(), area.top()),
        pos2(area.right(), area.top() + RULER_H),
    );
    painter.rect_filled(
        Rect::from_min_max(area.min, pos2(area.right(), area.top() + RULER_H)),
        CornerRadius {
            nw: 12,
            ne: 12,
            sw: 0,
            se: 0,
        },
        SIDEBAR,
    );
    let step = nice_step(70.0 / app.zoom as f64);
    let t0 = (t_of(lanes.left()) / step).floor() * step;
    let mut t = t0.max(0.0);
    while x_of(t) < area.right() {
        let x = x_of(t);
        painter.line_segment(
            [pos2(x, ruler.bottom() - 8.0), pos2(x, ruler.bottom())],
            Stroke::new(1.0, Color32::from_gray(90)),
        );
        painter.text(
            pos2(x + 4.0, ruler.top() + 6.0),
            Align2::LEFT_TOP,
            time::short(t),
            regular(11.0),
            Color32::from_gray(140),
        );
        for k in 1..5 {
            let xs = x_of(t + step * k as f64 / 5.0);
            painter.line_segment(
                [pos2(xs, ruler.bottom() - 4.0), pos2(xs, ruler.bottom())],
                Stroke::new(1.0, Color32::from_gray(60)),
            );
        }
        t += step;
    }
    let ruler_resp = ui.interact(ruler, ui.scope_id().with("ruler"), Sense::click_and_drag());
    if (ruler_resp.clicked() || ruler_resp.dragged())
        && let Some(p) = ruler_resp.interact_pointer_pos()
    {
        app.set_playhead(t_of(p.x).max(0.0));
        app.preview_last = None;
    }
    if ruler_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::Text);
    }

    // ---- pistas
    let mut y = area.top() + RULER_H + 4.0;
    let mut rows: Vec<(Id, TrackKind, Rect)> = Vec::new();
    // Si no caben todas las pistas, se compactan.
    let need: f32 = app
        .project
        .tracks
        .iter()
        .map(|t| track_h(t.kind) + 4.0)
        .sum();
    let avail_h = area.bottom() - y - 4.0;
    let k = if need > avail_h {
        (avail_h / need).max(0.45)
    } else {
        1.0
    };
    for tr in &app.project.tracks {
        let h = track_h(tr.kind) * k;
        rows.push((
            tr.id,
            tr.kind,
            Rect::from_min_max(pos2(area.left(), y), pos2(area.right(), y + h)),
        ));
        y += h + 4.0 * k;
    }
    let tracks = app.project.tracks.clone();
    for (i, (tid, kind, row)) in rows.iter().enumerate() {
        let tr = &tracks[i];
        let lane = Rect::from_min_max(pos2(lanes.left(), row.top()), row.max);
        painter.rect_filled(
            lane,
            CornerRadius::ZERO,
            if i % 2 == 0 {
                Color32::from_rgb(0x16, 0x16, 0x18)
            } else {
                Color32::from_rgb(0x19, 0x19, 0x1b)
            },
        );
        // Cabecera.
        let head = Rect::from_min_max(
            row.min + vec2(6.0, 0.0),
            pos2(lanes.left() - 6.0, row.bottom()),
        );
        painter.rect_filled(head, CornerRadius::same(8), RAISED);
        let icon = match kind {
            TrackKind::Video => "🎞",
            TrackKind::Audio => "🎵",
            TrackKind::Text => "T",
        };
        painter.text(
            head.left_center() + vec2(14.0, 0.0),
            Align2::CENTER_CENTER,
            icon,
            regular(13.0),
            LILAC,
        );
        painter.text(
            head.left_center() + vec2(28.0, 0.0),
            Align2::LEFT_CENTER,
            short(&tr.name, 10),
            semibold(13.0),
            Color32::WHITE,
        );
        // Botones: silenciar / ocultar / bloquear.
        let btns: [(&str, &str, bool); 3] = [
            (
                if *kind == TrackKind::Audio || *kind == TrackKind::Video {
                    if tr.muted { "🔇" } else { "🔊" }
                } else {
                    ""
                },
                "mute",
                tr.muted,
            ),
            (
                if *kind != TrackKind::Audio {
                    if tr.hidden { "🙈" } else { "👁" }
                } else {
                    ""
                },
                "hide",
                tr.hidden,
            ),
            (if tr.locked { "🔒" } else { "🔓" }, "lock", tr.locked),
        ];
        let mut bx = head.right() - 14.0;
        for (ic, what, on) in btns.iter().rev() {
            if ic.is_empty() {
                continue;
            }
            let r = Rect::from_center_size(pos2(bx, head.center().y), vec2(20.0, 20.0));
            let resp = ui.interact(r, ui.scope_id().with((tid, *what)), Sense::click());
            painter.text(
                r.center(),
                Align2::CENTER_CENTER,
                *ic,
                regular(12.0),
                if *on {
                    PINK
                } else if resp.hovered() {
                    Color32::WHITE
                } else {
                    SECONDARY
                },
            );
            if resp.clicked() {
                let w = what.to_string();
                let id = *tid;
                app.edit("Pista", move |p| {
                    if let Some(t) = p.track_mut(id) {
                        match w.as_str() {
                            "mute" => t.muted = !t.muted,
                            "hide" => t.hidden = !t.hidden,
                            _ => t.locked = !t.locked,
                        }
                    }
                });
            }
            bx -= 22.0;
        }
    }

    // ---- clips
    let pointer = ui.input(|i| i.pointer.interact_pos());
    let mut clicked_clip = None;
    for (i, (tid, kind, row)) in rows.iter().enumerate() {
        let tr = tracks[i].clone();
        for c in &tr.clips {
            let x0 = x_of(c.start);
            let x1 = x_of(c.end());
            if x1 < lanes.left() || x0 > area.right() {
                continue;
            }
            let r = Rect::from_min_max(
                pos2(x0.max(lanes.left() - 4.0), row.top() + 2.0),
                pos2(x1.min(area.right() + 4.0), row.bottom() - 2.0),
            );
            if r.width() < 1.0 {
                continue;
            }
            let selected = app.selection.contains(&c.id);
            paint_clip(
                app,
                &painter,
                c,
                r,
                *kind,
                selected,
                x0,
                x1,
                lanes,
                &x_of,
                tr.muted || tr.hidden,
            );

            // Interacción: cuerpo y bordes.
            let edge = 7.0f32.min(r.width() / 4.0);
            let body = ui.interact(
                r,
                ui.scope_id().with(("clip", c.id)),
                Sense::click_and_drag(),
            );
            let left = ui.interact(
                Rect::from_min_max(r.min, pos2(r.left() + edge, r.bottom())),
                ui.scope_id().with(("clipL", c.id)),
                Sense::drag(),
            );
            let right = ui.interact(
                Rect::from_min_max(pos2(r.right() - edge, r.top()), r.max),
                ui.scope_id().with(("clipR", c.id)),
                Sense::drag(),
            );
            if left.hovered() || right.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
            } else if body.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::Grab);
            }
            if body.clicked() {
                clicked_clip = Some(c.id);
            }
            if body.double_clicked() {
                app.right = RightTab::Inspector;
            }
            let start_drag = |kind: DragKind, app: &mut AstroApp| {
                let grab = pointer.map(|p| t_of(p.x) - c.start).unwrap_or(0.0);
                app.drag = Some(Drag {
                    kind,
                    clip: c.id,
                    grab_offset: grab,
                    before: app.project.clone(),
                    moved: false,
                });
                if !app.selection.contains(&c.id) {
                    app.selection = vec![c.id];
                }
            };
            if !tr.locked {
                if left.drag_started() {
                    start_drag(DragKind::TrimStart, app);
                } else if right.drag_started() {
                    start_drag(DragKind::TrimEnd, app);
                } else if body.drag_started() {
                    start_drag(DragKind::Move, app);
                }
            }
            body.context_menu(|ui| clip_menu(app, ui, c.id));
            let _ = tid;
        }
    }

    // ---- arrastre en curso
    if let Some(d) = &app.drag
        && d.kind != DragKind::Playhead
    {
        if let Some(p) = pointer {
            let snap_tol = 8.0 / zoom;
            let mut t = t_of(p.x);
            let mut proj = d.before.clone();
            let clip = d.clip;
            let res = match d.kind {
                DragKind::Move => {
                    let len = proj.clip(clip).map(|(_, c)| c.duration).unwrap_or(0.0);
                    let mut start = (t - d.grab_offset).max(0.0);
                    if app.settings.snapping {
                        let s1 = proj.snap(start, snap_tol, Some(clip));
                        let s2 = proj.snap(start + len, snap_tol, Some(clip)) - len;
                        let ph = app.playhead;
                        start = if (s1 - start).abs() > 1e-9 {
                            s1
                        } else if (s2 - start).abs() > 1e-9 {
                            s2
                        } else if (ph - start).abs() < snap_tol {
                            ph
                        } else {
                            start
                        };
                    }
                    let target = rows
                        .iter()
                        .find(|(_, _, r)| p.y >= r.top() && p.y <= r.bottom())
                        .map(|(id, _, _)| *id);
                    proj.move_clip(clip, start, target)
                        .or_else(|_| proj.move_clip(clip, start, None))
                }
                DragKind::TrimStart => {
                    if app.settings.snapping {
                        t = proj.snap(t, snap_tol, Some(clip));
                    }
                    proj.trim_start(clip, t)
                }
                DragKind::TrimEnd => {
                    if app.settings.snapping {
                        t = proj.snap(t, snap_tol, Some(clip));
                    }
                    proj.trim_end(clip, t)
                }
                DragKind::Playhead => Ok(()),
            };
            if res.is_ok() && proj != app.project {
                app.project = proj;
                app.sync();
                if let Some(d) = &mut app.drag {
                    d.moved = true;
                }
            }
        }
        if !ui.input(|i| i.pointer.any_down()) {
            let d = app.drag.take().unwrap();
            if d.moved && d.before != app.project {
                let label = match d.kind {
                    DragKind::Move => "Mover",
                    DragKind::TrimStart | DragKind::TrimEnd => "Recortar",
                    DragKind::Playhead => "",
                };
                app.history.push(label, d.before);
                app.dirty = true;
            }
        }
    }

    if let Some(id) = clicked_clip {
        let shift = ui.input(|i| i.modifiers.shift || i.modifiers.command);
        if shift {
            if let Some(pos) = app.selection.iter().position(|x| *x == id) {
                app.selection.remove(pos);
            } else {
                app.selection.push(id);
            }
        } else {
            app.selection = vec![id];
        }
    } else if bg_resp.clicked() {
        app.selection.clear();
        if let Some(p) = bg_resp.interact_pointer_pos()
            && p.x > lanes.left()
        {
            app.set_playhead(t_of(p.x).max(0.0));
        }
    }

    // ---- soltar medios desde la biblioteca
    if let Some(asset) = bg_resp.dnd_release_payload::<Id>()
        && let Some(p) = pointer.or(ui.input(|i| i.pointer.hover_pos()))
    {
        let t = t_of(p.x).max(0.0);
        let target = rows
            .iter()
            .find(|(_, _, r)| p.y >= r.top() && p.y <= r.bottom())
            .map(|(id, _, _)| *id);
        let id = *asset;
        app.try_edit("Añadir clip", move |pr| {
            let a = pr.asset(id).cloned().ok_or("medio no encontrado")?;
            let tr = target
                .filter(|t| {
                    pr.track(*t).is_some_and(|t| match a.kind {
                        MediaKind::Audio => t.kind == TrackKind::Audio,
                        _ => t.kind == TrackKind::Video,
                    })
                })
                .or_else(|| pr.track_for_asset(&a))
                .ok_or("no hay pista adecuada")?;
            let t = pr.snap(t, 0.2, None);
            pr.place_asset(id, tr, t, false)
                .map(|_| String::new())
                .map_err(|e| e.to_string())
        });
    }
    if bg_resp.dnd_hover_payload::<Id>().is_some() {
        painter.rect_stroke(
            lanes.shrink(2.0),
            CornerRadius::same(10),
            Stroke::new(2.0, PINK),
            StrokeKind::Inside,
        );
    }

    // ---- marcadores y pulsos
    for m in &app.project.markers {
        let x = x_of(m.time);
        if x < lanes.left() || x > area.right() {
            continue;
        }
        match m.kind {
            MarkerKind::Beat => {
                painter.line_segment(
                    [pos2(x, ruler.bottom() - 10.0), pos2(x, area.bottom())],
                    Stroke::new(1.0, PINK.gamma_multiply(0.18)),
                );
                painter.circle_filled(pos2(x, ruler.bottom() - 4.0), 2.5, PINK);
            }
            _ => {
                let col = if m.kind == MarkerKind::Ai {
                    LILAC
                } else {
                    Color32::from_rgb(0xff, 0xc8, 0x3d)
                };
                let tri = vec![
                    pos2(x - 6.0, ruler.top() + 2.0),
                    pos2(x + 6.0, ruler.top() + 2.0),
                    pos2(x, ruler.top() + 12.0),
                ];
                painter.add(egui::Shape::convex_polygon(tri, col, Stroke::NONE));
                painter.line_segment(
                    [pos2(x, ruler.top() + 12.0), pos2(x, area.bottom())],
                    Stroke::new(1.0, col.gamma_multiply(0.35)),
                );
                let r = Rect::from_center_size(pos2(x, ruler.top() + 7.0), vec2(14.0, 14.0));
                ui.interact(r, ui.scope_id().with(("marker", m.id)), Sense::hover())
                    .on_hover_text(&m.label);
            }
        }
    }

    // ---- cabezal
    let px = x_of(app.playhead);
    if px >= lanes.left() - 1.0 && px <= area.right() {
        painter.line_segment(
            [pos2(px, ruler.top()), pos2(px, area.bottom())],
            Stroke::new(2.0, PINK),
        );
        let knob = Rect::from_center_size(pos2(px, ruler.top() + 9.0), vec2(14.0, 18.0));
        paint_gradient_rect(&painter, knob, 5.0, 1.0);
    }

    // Arrastrar archivos encima: borde de aviso.
    if ui.ctx().input(|i| !i.raw.hovered_files.is_empty()) {
        painter.rect_stroke(
            area.shrink(2.0),
            CornerRadius::same(12),
            Stroke::new(2.0, PINK),
            StrokeKind::Inside,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn paint_clip(
    app: &AstroApp,
    painter: &egui::Painter,
    c: &Clip,
    r: Rect,
    kind: TrackKind,
    selected: bool,
    x0: f32,
    x1: f32,
    lanes: Rect,
    x_of: &dyn Fn(f64) -> f32,
    dim: bool,
) {
    let base = clip_color(&app.project, c);
    let cr = CornerRadius::same(7);
    painter.rect_filled(r, cr, base.gamma_multiply(if dim { 0.45 } else { 0.9 }));
    // Banda superior más clara.
    let band = Rect::from_min_max(r.min, pos2(r.right(), r.top() + 16.0));
    painter.rect_filled(
        band,
        CornerRadius {
            nw: 7,
            ne: 7,
            sw: 0,
            se: 0,
        },
        lerp_color(base, Color32::WHITE, 0.12),
    );

    let inner = painter.with_clip_rect(r.intersect(lanes.expand2(vec2(0.0, 2.0))));
    // Miniaturas.
    if let (Some(asset), TrackKind::Video) = (c.asset(), kind)
        && let Some((texs, every)) = app.strips.get(&asset)
        && !texs.is_empty()
    {
        let th = r.height() - 18.0;
        let tw = th * 16.0 / 9.0;
        let mut x = x0;
        while x < x1 && x < r.right() + tw {
            if x + tw >= lanes.left() {
                let t = c.start + ((x - x0) / (x1 - x0).max(1.0)) as f64 * c.duration;
                let st = c.source_time(t);
                let idx = if texs.len() == 1 {
                    0
                } else {
                    ((st / every) as usize).min(texs.len() - 1)
                };
                let rect = Rect::from_min_size(pos2(x, r.top() + 16.0), vec2(tw, th));
                inner.image(
                    texs[idx].id(),
                    rect,
                    Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                    Color32::from_white_alpha(if dim { 90 } else { 225 }),
                );
            }
            x += tw;
        }
    }
    // Forma de onda.
    if let Some(asset) = c.asset()
        && let Some((w, per_s)) = app.waves.get(&asset)
        && !w.is_empty()
        && !c.mute_audio
    {
        let (top, h) = if kind == TrackKind::Audio {
            (r.top() + 16.0, r.height() - 18.0)
        } else {
            (r.bottom() - 16.0, 14.0)
        };
        let mid = top + h / 2.0;
        let col = if kind == TrackKind::Audio {
            Color32::from_rgb(0x7f, 0xf0, 0xdc)
        } else {
            Color32::from_white_alpha(170)
        };
        let mut x = r.left().max(lanes.left());
        let gain = time::db_to_gain(c.volume_db.value);
        while x < r.right() {
            let t = c.start + ((x - x0) / (x1 - x0).max(1.0)) as f64 * c.duration;
            let st = c.source_time(t);
            let i = (st * *per_s as f64) as usize;
            let v = w.get(i).copied().unwrap_or(0.0) * gain * c.fade_factor(t);
            let a = (v.min(1.0) * h / 2.0).max(0.5);
            inner.line_segment([pos2(x, mid - a), pos2(x, mid + a)], Stroke::new(1.5, col));
            x += 2.0;
        }
    }
    // Nombre.
    let label = match &c.source {
        ClipSource::Text { text, .. } => format!("T  {}", text.lines().next().unwrap_or("")),
        ClipSource::Color { .. } => "■ Color".into(),
        ClipSource::Adjustment => "■ Ajuste".into(),
        _ => c.name.clone(),
    };
    let mut label = label;
    if (c.speed - 1.0).abs() > 1e-3 {
        label.push_str(&format!("  {:.2}×", c.speed));
    }
    if !c.effects.is_empty() {
        label.push_str("  ✨");
    }
    inner.text(
        pos2(r.left().max(lanes.left()) + 8.0, r.top() + 2.0),
        Align2::LEFT_TOP,
        label,
        regular(11.5),
        Color32::WHITE,
    );
    // Fundidos.
    if c.fade_in > 0.0 {
        let xf = x_of(c.start + c.fade_in);
        inner.add(egui::Shape::convex_polygon(
            vec![r.left_top(), pos2(xf, r.top()), r.left_bottom()],
            Color32::from_black_alpha(90),
            Stroke::NONE,
        ));
    }
    if c.fade_out > 0.0 {
        let xf = x_of(c.end() - c.fade_out);
        inner.add(egui::Shape::convex_polygon(
            vec![pos2(xf, r.top()), r.right_top(), r.right_bottom()],
            Color32::from_black_alpha(90),
            Stroke::NONE,
        ));
    }
    // Transición de entrada.
    if let Some(tr) = c.transition_in {
        let xe = x_of(c.start + tr.duration);
        let tr_rect =
            Rect::from_min_max(pos2(x0 - (xe - x0), r.top() + 16.0), pos2(xe, r.bottom()));
        inner.rect_filled(
            tr_rect,
            CornerRadius::same(4),
            Color32::from_black_alpha(80),
        );
        inner.line_segment(
            [tr_rect.left_bottom(), tr_rect.right_top()],
            Stroke::new(1.0, Color32::from_white_alpha(120)),
        );
        let s = tr_rect.height().min(22.0);
        paint_logo(
            &inner,
            Rect::from_center_size(pos2(x0, tr_rect.center().y), vec2(s, s)),
            1.0,
        );
    }
    // Fotogramas clave visibles.
    let mut keys: Vec<f64> = Vec::new();
    for p in [
        &c.opacity,
        &c.transform.x,
        &c.transform.y,
        &c.transform.scale,
        &c.transform.rotation,
        &c.volume_db,
    ] {
        keys.extend(p.keys.iter().map(|k| k.t));
    }
    for k in keys {
        let x = x_of(c.start + k);
        let cy = r.bottom() - 6.0;
        inner.add(egui::Shape::convex_polygon(
            vec![
                pos2(x, cy - 4.0),
                pos2(x + 4.0, cy),
                pos2(x, cy + 4.0),
                pos2(x - 4.0, cy),
            ],
            Color32::WHITE,
            Stroke::NONE,
        ));
    }
    // Borde de selección.
    if selected {
        painter.rect_stroke(r, cr, Stroke::new(2.0, Color32::WHITE), StrokeKind::Inside);
    } else {
        painter.rect_stroke(
            r,
            cr,
            Stroke::new(1.0, Color32::from_black_alpha(120)),
            StrokeKind::Inside,
        );
    }
}

fn clip_menu(app: &mut AstroApp, ui: &mut Ui, id: Id) {
    if !app.selection.contains(&id) {
        app.selection = vec![id];
    }
    if ui.button("✂  Cortar en el cabezal").clicked() {
        app.split_at_playhead();
        ui.close();
    }
    if ui.button("🗐  Duplicar").clicked() {
        app.duplicate_selection();
        ui.close();
    }
    ui.menu_button("⏱  Velocidad", |ui| {
        for s in [0.25, 0.5, 0.75, 1.0, 1.5, 2.0, 4.0] {
            if ui.button(format!("{s}×")).clicked() {
                app.try_edit("Velocidad", move |p| {
                    p.set_speed(id, s)
                        .map(|_| String::new())
                        .map_err(|e| e.to_string())
                });
                ui.close();
            }
        }
    });
    ui.menu_button("◑  Transición de entrada", |ui| {
        for k in TransitionKind::ALL {
            if ui.button(k.label()).clicked() {
                app.try_edit("Transición", move |p| {
                    p.set_transition(id, k, 0.6)
                        .map(|_| String::new())
                        .map_err(|e| e.to_string())
                });
                ui.close();
            }
        }
    });
    ui.menu_button("🎨  Look", |ui| {
        for l in looks::LOOKS {
            if ui.button(l.name).clicked() {
                let g = (l.grade)();
                let _ = app.edit("Look", |p| p.apply_grade(Some(id), |gr| *gr = g.clone()));
                ui.close();
            }
        }
    });
    if ui.button("↔  Invertir").clicked() {
        app.edit("Invertir", |p| {
            p.clip_mut(id).map(|c| c.reversed = !c.reversed)
        });
        ui.close();
    }
    if ui.button("✂  Detectar escenas").clicked() {
        app.spawn_project_job("Detectando escenas", move |p, _, _| {
            astrofilm_media::ops::split_scenes(p, id)
                .map(|n| format!("{n} cambios de plano"))
                .map_err(|e| e.to_string())
        });
        ui.close();
    }
    ui.separator();
    if ui.button("🗑  Borrar").clicked() {
        app.delete_selection(false);
        ui.close();
    }
    if ui.button("⏮  Borrar y cerrar hueco").clicked() {
        app.delete_selection(true);
        ui.close();
    }
}

fn nice_step(min: f64) -> f64 {
    for s in [
        0.1, 0.25, 0.5, 1.0, 2.0, 5.0, 10.0, 15.0, 30.0, 60.0, 120.0, 300.0, 600.0,
    ] {
        if s >= min {
            return s;
        }
    }
    1200.0
}

#[allow(dead_code)]
fn _unused(_: Pos2) {}
