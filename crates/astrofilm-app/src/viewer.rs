//! El visor: vista previa con guías, selector de formato y pantalla de bienvenida.

use crate::app::*;
use crate::theme::*;
use crate::widgets::*;
use egui::{Align2, Color32, CornerRadius, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};

pub fn viewer(app: &mut AstroApp, ui: &mut Ui) {
    // Recibir el último fotograma.
    let mut latest = None;
    while let Ok(r) = app.preview.rx.try_recv() {
        latest = Some(r);
    }
    if let Some(r) = latest {
        app.preview_ms = r.ms;
        let img = egui::ColorImage::from_rgba_unmultiplied(
            [r.frame.width as usize, r.frame.height as usize],
            &r.frame.to_rgba8(),
        );
        match &mut app.preview_tex {
            Some(t) => t.set(img, egui::TextureOptions::LINEAR),
            None => {
                app.preview_tex = Some(ui.ctx().load_texture(
                    "vista-previa",
                    img,
                    egui::TextureOptions::LINEAR,
                ))
            }
        }
        let _ = (r.time, r.generation);
    }

    // Selector de formato (vista previa en vertical/cuadrado).
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        let formats = app.project.formats.clone();
        for (i, f) in formats.iter().enumerate() {
            let label = if i == 0 {
                format!(
                    "{}:{}",
                    aspect_num(app.project.settings.width, app.project.settings.height).0,
                    aspect_num(app.project.settings.width, app.project.settings.height).1
                )
            } else {
                f.name.split(' ').next_back().unwrap_or(&f.name).to_string()
            };
            if chip(ui, &label, app.preview_format == i)
                .on_hover_text(&f.name)
                .clicked()
            {
                app.preview_format = i;
                app.preview_last = None;
            }
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if chip(ui, "⊞ Guías", app.show_safe).clicked() {
                app.show_safe = !app.show_safe;
            }
            ui.label(
                egui::RichText::new(format!("{:.0} ms", app.preview_ms))
                    .font(regular(11.0))
                    .color(Color32::from_gray(100)),
            );
        });
    });
    ui.add_space(6.0);

    let avail = ui.available_rect_before_wrap();
    let (rect, resp) = ui.allocate_exact_size(avail.size(), Sense::click());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, CornerRadius::same(14), Color32::BLACK);

    if app.project.media.is_empty() && app.project.all_clips().count() == 0 {
        welcome(app, ui, rect);
        return;
    }

    let max_w = (rect.width() * ui.ctx().pixels_per_point()).min(1280.0) as u32;
    app.request_preview(max_w.max(160));

    if let Some(tex) = &app.preview_tex {
        let size = tex.resolution_vec2();
        let s = (rect.width() / size.x).min(rect.height() / size.y);
        let img = Rect::from_center_size(rect.center(), size * s);
        painter.image(
            tex.id(),
            img,
            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
            Color32::WHITE,
        );
        if app.show_safe {
            let st = Stroke::new(1.0, Color32::from_white_alpha(70));
            painter.rect_stroke(
                img.shrink2(img.size() * 0.05),
                CornerRadius::ZERO,
                st,
                StrokeKind::Inside,
            );
            painter.rect_stroke(
                img.shrink2(img.size() * 0.1),
                CornerRadius::ZERO,
                st,
                StrokeKind::Inside,
            );
            for k in 1..3 {
                let x = img.left() + img.width() * k as f32 / 3.0;
                let y = img.top() + img.height() * k as f32 / 3.0;
                painter.line_segment(
                    [pos2(x, img.top()), pos2(x, img.bottom())],
                    Stroke::new(1.0, Color32::from_white_alpha(30)),
                );
                painter.line_segment(
                    [pos2(img.left(), y), pos2(img.right(), y)],
                    Stroke::new(1.0, Color32::from_white_alpha(30)),
                );
            }
        }
    }
    if resp.double_clicked() {
        app.toggle_play();
    }
}

fn aspect_num(w: u32, h: u32) -> (u32, u32) {
    fn gcd(a: u32, b: u32) -> u32 {
        if b == 0 { a } else { gcd(b, a % b) }
    }
    let g = gcd(w, h).max(1);
    (w / g, h / g)
}

fn welcome(app: &mut AstroApp, ui: &mut Ui, rect: Rect) {
    let p = ui.painter_at(rect);
    // Halo de la marca.
    for i in 0..30 {
        let r = 260.0 - i as f32 * 7.0;
        p.circle_filled(
            rect.center() - vec2(0.0, 60.0),
            r,
            VIOLET.gamma_multiply(0.006 * i as f32),
        );
    }
    let logo = Rect::from_center_size(rect.center() - vec2(0.0, 92.0), vec2(118.0, 118.0));
    paint_logo(&p, logo, 1.0);
    p.text(
        rect.center() + vec2(0.0, -6.0),
        Align2::CENTER_CENTER,
        "AstroFilm",
        bold(40.0),
        Color32::WHITE,
    );
    p.text(
        rect.center() + vec2(0.0, 30.0),
        Align2::CENTER_CENTER,
        "Tus vídeos, más allá de la luna",
        regular(17.0),
        LILAC,
    );
    p.text(
        rect.center() + vec2(0.0, 56.0),
        Align2::CENTER_CENTER,
        "Arrastra aquí vídeos, música o imágenes para empezar",
        regular(13.5),
        SECONDARY,
    );
    let row = Rect::from_center_size(rect.center() + vec2(0.0, 104.0), vec2(470.0, 40.0));
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(row)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    if gradient_button(&mut child, "+  Importar medios").clicked() {
        app.import_dialog(ui.ctx());
    }
    child.add_space(8.0);
    if child.button("✨ Probar la demo").clicked() {
        app.load_demo(ui.ctx());
    }
    if child.button("📂 Abrir proyecto…").clicked() {
        app.open(ui.ctx(), None);
    }
    let recent = app.settings.recent.clone();
    if !recent.is_empty() {
        let mut y = rect.center().y + 150.0;
        p.text(
            pos2(rect.center().x, y),
            Align2::CENTER_CENTER,
            "RECIENTES",
            semibold(11.5),
            SECONDARY,
        );
        for r in recent.iter().take(4) {
            y += 22.0;
            let name = r
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let rr = Rect::from_center_size(pos2(rect.center().x, y), vec2(300.0, 20.0));
            let resp = ui.interact(rr, ui.scope_id().with(("recent", r)), Sense::click());
            p.text(
                rr.center(),
                Align2::CENTER_CENTER,
                name,
                regular(13.5),
                if resp.hovered() {
                    PINK
                } else {
                    Color32::from_gray(200)
                },
            );
            if resp.clicked() {
                app.open(ui.ctx(), Some(r.clone()));
            }
        }
    }
}
