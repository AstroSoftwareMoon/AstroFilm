//! Widgets propios: el logo de la luna, botones con el degradado de la
//! marca, cápsulas de cristal, chips, ruedas de color y rombos de fotograma clave.

use crate::theme::*;
use egui::epaint::{Mesh, Vertex, WHITE_UV};
use egui::{
    Align2, Color32, CornerRadius, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind, Ui,
    Vec2, pos2, vec2,
};

/// Malla con degradado diagonal de la marca (morado abajo-izquierda → magenta arriba-derecha).
fn brand_vertex(p: Pos2, bounds: Rect, alpha: f32) -> Vertex {
    let t = ((p.x - bounds.left()) / bounds.width().max(1.0) * 0.6
        + (bounds.bottom() - p.y) / bounds.height().max(1.0) * 0.4)
        .clamp(0.0, 1.0);
    let c = brand(t);
    Vertex {
        pos: p,
        uv: WHITE_UV,
        color: c.gamma_multiply(alpha),
    }
}

/// Puntos de la luna creciente de AstroFilm en un cuadrado `rect`.
pub fn crescent_points(rect: Rect, steps: usize) -> (Vec<Pos2>, Vec<Pos2>) {
    let c = rect.center();
    let r = rect.width().min(rect.height()) * 0.46;
    // Círculo que "muerde" la luna.
    let c2 = c + vec2(r * 0.42, -r * 0.30);
    let r2 = r * 0.80;
    // Intersecciones de las dos circunferencias.
    let d = (c2 - c).length();
    let a = (r * r - r2 * r2 + d * d) / (2.0 * d);
    let h = (r * r - a * a).max(0.0).sqrt();
    let dir = (c2 - c) / d;
    let mid = c + dir * a;
    let perp = vec2(-dir.y, dir.x);
    let p1 = mid + perp * h;
    let p2 = mid - perp * h;
    let ang = |p: Pos2, o: Pos2| (p.y - o.y).atan2(p.x - o.x);
    // Arco exterior largo de p1 a p2 (lado opuesto al mordisco).
    let (o1, o2) = (ang(p1, c), ang(p2, c));
    let mut sweep = o2 - o1;
    let bite = ang(c2, c);
    // Elegimos el sentido que NO pasa por el mordisco.
    let mid_ang = o1 + sweep / 2.0;
    let passes_bite = (mid_ang - bite).cos() > 0.0;
    if passes_bite {
        sweep = if sweep > 0.0 {
            sweep - std::f32::consts::TAU
        } else {
            sweep + std::f32::consts::TAU
        };
    }
    let outer: Vec<Pos2> = (0..=steps)
        .map(|i| {
            let t = o1 + sweep * i as f32 / steps as f32;
            c + vec2(t.cos(), t.sin()) * r
        })
        .collect();
    // Arco interior del mordisco, de p1 a p2 por el lado de dentro de la luna.
    let (i1, i2) = (ang(p1, c2), ang(p2, c2));
    let mut isweep = i2 - i1;
    let mid_i = i1 + isweep / 2.0;
    let toward_c = ang(c, c2);
    if (mid_i - toward_c).cos() < 0.0 {
        isweep = if isweep > 0.0 {
            isweep - std::f32::consts::TAU
        } else {
            isweep + std::f32::consts::TAU
        };
    }
    let inner: Vec<Pos2> = (0..=steps)
        .map(|i| {
            let t = i1 + isweep * i as f32 / steps as f32;
            c2 + vec2(t.cos(), t.sin()) * r2
        })
        .collect();
    (outer, inner)
}

/// Pinta el logo: luna creciente con degradado y el triángulo de "play".
pub fn paint_logo(painter: &egui::Painter, rect: Rect, alpha: f32) {
    let (outer, inner) = crescent_points(rect, 48);
    let mut mesh = Mesh::default();
    for (a, b) in outer.iter().zip(inner.iter()) {
        mesh.vertices.push(brand_vertex(*a, rect, alpha));
        mesh.vertices.push(brand_vertex(*b, rect, alpha));
    }
    for i in 0..outer.len() as u32 - 1 {
        let k = i * 2;
        mesh.add_triangle(k, k + 1, k + 2);
        mesh.add_triangle(k + 1, k + 3, k + 2);
    }
    painter.add(Shape::mesh(mesh));
    // Triángulo de reproducción dentro de la curva.
    let s = rect.width().min(rect.height());
    let c = rect.center() + vec2(s * 0.10, -s * 0.06);
    let h = s * 0.24;
    let tri = vec![
        c + vec2(-h * 0.42, -h * 0.5),
        c + vec2(h * 0.58, 0.0),
        c + vec2(-h * 0.42, h * 0.5),
    ];
    let mut m = Mesh::default();
    for p in &tri {
        m.vertices.push(Vertex {
            pos: *p,
            uv: WHITE_UV,
            color: lerp_color(PURPLE, PINK, 0.7).gamma_multiply(alpha),
        });
    }
    m.add_triangle(0, 1, 2);
    painter.add(Shape::mesh(m));
}

/// Rectángulo redondeado relleno con el degradado horizontal de la marca.
pub fn paint_gradient_rect(painter: &egui::Painter, rect: Rect, radius: f32, alpha: f32) {
    // Aproximación: franjas verticales recortadas por la forma redondeada.
    let steps = 24;
    let mut mesh = Mesh::default();
    let r = radius.min(rect.height() / 2.0).min(rect.width() / 2.0);
    let y_at = |x: f32| -> (f32, f32) {
        let dx = if x < rect.left() + r {
            rect.left() + r - x
        } else if x > rect.right() - r {
            x - (rect.right() - r)
        } else {
            0.0
        };
        let dy = r - (r * r - dx * dx).max(0.0).sqrt();
        (rect.top() + dy, rect.bottom() - dy)
    };
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let x = rect.left() + rect.width() * t;
        let (y0, y1) = y_at(x);
        let c = brand(t).gamma_multiply(alpha);
        mesh.vertices.push(Vertex {
            pos: pos2(x, y0),
            uv: WHITE_UV,
            color: c,
        });
        mesh.vertices.push(Vertex {
            pos: pos2(x, y1),
            uv: WHITE_UV,
            color: c,
        });
    }
    for i in 0..steps as u32 {
        let k = i * 2;
        mesh.add_triangle(k, k + 1, k + 2);
        mesh.add_triangle(k + 1, k + 3, k + 2);
    }
    painter.add(Shape::mesh(mesh));
}

/// Botón principal con el degradado de la marca.
pub fn gradient_button(ui: &mut Ui, text: &str) -> Response {
    let font = semibold(14.5);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_string(), font, Color32::WHITE);
    let size = vec2(galley.size().x + 32.0, 34.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    if ui.is_rect_visible(rect) {
        let a = if resp.hovered() { 1.0 } else { 0.92 };
        if resp.hovered() {
            ui.painter().rect_filled(
                rect.expand(3.0),
                CornerRadius::same(20),
                PINK.gamma_multiply(0.18),
            );
        }
        paint_gradient_rect(ui.painter(), rect, 17.0, a);
        ui.painter()
            .galley(rect.center() - galley.size() / 2.0, galley, Color32::WHITE);
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Botón redondo con icono (transporte).
pub fn round_icon(ui: &mut Ui, icon: &str, size: f32, primary: bool, tip: &str) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        if primary {
            p.circle_filled(
                rect.center(),
                size / 2.0,
                if resp.hovered() {
                    Color32::WHITE
                } else {
                    Color32::from_gray(240)
                },
            );
            p.text(
                rect.center() + vec2(1.0, 0.0),
                Align2::CENTER_CENTER,
                icon,
                regular(size * 0.45),
                Color32::BLACK,
            );
        } else {
            if resp.hovered() {
                p.circle_filled(rect.center(), size / 2.0, Color32::from_white_alpha(18));
            }
            p.text(
                rect.center(),
                Align2::CENTER_CENTER,
                icon,
                regular(size * 0.52),
                if resp.hovered() {
                    Color32::WHITE
                } else {
                    Color32::from_gray(200)
                },
            );
        }
    }
    resp.on_hover_text(tip)
        .on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Cápsula de "cristal líquido" (como la barra de AstroTune).
pub fn paint_glass(painter: &egui::Painter, rect: Rect, radius: u8) {
    painter.rect_filled(
        rect.translate(vec2(0.0, 3.0)),
        CornerRadius::same(radius),
        Color32::from_black_alpha(70),
    );
    painter.rect_filled(
        rect,
        CornerRadius::same(radius),
        Color32::from_rgba_unmultiplied(0x2a, 0x2a, 0x2e, 235),
    );
    // Brillo superior.
    let top = Rect::from_min_max(rect.min, pos2(rect.max.x, rect.center().y));
    painter.rect_filled(
        top.shrink2(vec2(2.0, 1.0)),
        CornerRadius {
            nw: radius,
            ne: radius,
            sw: 0,
            se: 0,
        },
        Color32::from_white_alpha(6),
    );
    painter.rect_stroke(
        rect,
        CornerRadius::same(radius),
        Stroke::new(1.0, Color32::from_white_alpha(34)),
        StrokeKind::Inside,
    );
}

/// Chip seleccionable (sugerencias, filtros).
pub fn chip(ui: &mut Ui, text: &str, selected: bool) -> Response {
    let font = regular(13.0);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_string(), font, Color32::WHITE);
    let size = vec2(galley.size().x + 22.0, 28.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        if selected {
            paint_gradient_rect(p, rect, 14.0, 0.9);
        } else {
            p.rect_filled(
                rect,
                CornerRadius::same(14),
                if resp.hovered() { RAISED_HI } else { RAISED },
            );
            p.rect_stroke(
                rect,
                CornerRadius::same(14),
                Stroke::new(1.0, Color32::from_white_alpha(16)),
                StrokeKind::Inside,
            );
        }
        let col = if selected || resp.hovered() {
            Color32::WHITE
        } else {
            Color32::from_gray(215)
        };
        p.galley_with_override_text_color(rect.center() - galley.size() / 2.0, galley, col);
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Entrada de la barra lateral (icono + texto), como en AstroTune.
pub fn nav_item(ui: &mut Ui, icon: &str, text: &str, selected: bool) -> Response {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 40.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        if selected {
            p.rect_filled(rect, CornerRadius::same(10), Color32::from_white_alpha(20));
        } else if resp.hovered() {
            p.rect_filled(rect, CornerRadius::same(10), Color32::from_white_alpha(9));
        }
        let ic = if selected { PINK } else { SECONDARY };
        p.text(
            rect.left_center() + vec2(22.0, 0.0),
            Align2::CENTER_CENTER,
            icon,
            regular(17.0),
            ic,
        );
        let font = if selected { bold(15.5) } else { regular(15.5) };
        p.text(
            rect.left_center() + vec2(44.0, 0.0),
            Align2::LEFT_CENTER,
            text,
            font,
            if selected {
                Color32::WHITE
            } else {
                Color32::from_gray(190)
            },
        );
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Título de sección.
pub fn section(ui: &mut Ui, text: &str) {
    ui.add_space(6.0);
    ui.label(
        egui::RichText::new(text)
            .font(semibold(13.0))
            .color(SECONDARY),
    );
    ui.add_space(2.0);
}

/// Rombo de fotograma clave: relleno si hay clave en el cabezal.
pub fn keyframe_toggle(ui: &mut Ui, animated: bool, on_key: bool) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::click());
    let c = rect.center();
    let s = 5.0;
    let pts = vec![
        c + vec2(0.0, -s),
        c + vec2(s, 0.0),
        c + vec2(0.0, s),
        c + vec2(-s, 0.0),
    ];
    let col = if on_key {
        PINK
    } else if animated {
        LILAC
    } else {
        SECONDARY
    };
    if on_key {
        ui.painter()
            .add(Shape::convex_polygon(pts, col, Stroke::NONE));
    } else {
        ui.painter().add(Shape::closed_line(
            pts,
            Stroke::new(1.3, if resp.hovered() { Color32::WHITE } else { col }),
        ));
    }
    resp.on_hover_text(if on_key {
        "Quitar fotograma clave"
    } else {
        "Añadir fotograma clave en el cabezal"
    })
}

/// Rueda de color (lift/gamma/gain): arrastra para desplazar el tono; la
/// rueda vertical de la derecha controla el nivel. Devuelve si cambió.
pub fn color_wheel(ui: &mut Ui, label: &str, rgb: &mut [f32; 3], neutral: f32, range: f32) -> bool {
    let size = 86.0;
    let mut changed = false;
    ui.vertical(|ui| {
        ui.label(
            egui::RichText::new(label)
                .font(regular(12.0))
                .color(SECONDARY),
        );
        let (rect, resp) = ui.allocate_exact_size(vec2(size, size), Sense::click_and_drag());
        let c = rect.center();
        let r = size / 2.0 - 3.0;
        let p = ui.painter();
        // Rueda de tonos.
        let n = 48;
        let mut mesh = Mesh::default();
        mesh.vertices.push(Vertex {
            pos: c,
            uv: WHITE_UV,
            color: Color32::from_gray(60),
        });
        for i in 0..=n {
            let a = i as f32 / n as f32 * std::f32::consts::TAU;
            let hue = egui::ecolor::Hsva::new(a / std::f32::consts::TAU, 0.75, 0.85, 1.0);
            mesh.vertices.push(Vertex {
                pos: c + vec2(a.cos(), a.sin()) * r,
                uv: WHITE_UV,
                color: Color32::from(hue),
            });
        }
        for i in 1..=n as u32 {
            mesh.add_triangle(0, i, i + 1);
        }
        p.add(Shape::mesh(mesh));
        p.circle_stroke(c, r, Stroke::new(1.0, Color32::from_white_alpha(40)));
        // Posición actual a partir del desplazamiento de color.
        let avg = (rgb[0] + rgb[1] + rgb[2]) / 3.0;
        let d = [rgb[0] - avg, rgb[1] - avg, rgb[2] - avg];
        // Proyección en el plano de crominancia (R a 0°, G a 120°, B a 240°).
        let ang = |k: f32| k * std::f32::consts::TAU / 3.0;
        let mut v = Vec2::ZERO;
        for (i, x) in d.iter().enumerate() {
            v += vec2(ang(i as f32).cos(), ang(i as f32).sin()) * *x;
        }
        let dot = c + v / range * r;
        if (resp.dragged() || resp.clicked())
            && let Some(m) = resp.interact_pointer_pos()
        {
            let mut off = (m - c) / r * range;
            if off.length() > range {
                off = off.normalized() * range;
            }
            for (i, x) in rgb.iter_mut().enumerate() {
                let dir = vec2(ang(i as f32).cos(), ang(i as f32).sin());
                *x = avg + off.dot(dir) * 2.0 / 3.0;
            }
            changed = true;
        }
        if resp.double_clicked() {
            *rgb = [neutral; 3];
            changed = true;
        }
        p.circle_filled(dot, 5.0, Color32::WHITE);
        p.circle_stroke(dot, 5.0, Stroke::new(1.5, Color32::BLACK));
        // Nivel (brillo).
        let mut level = avg;
        let lvl = ui.add(
            egui::DragValue::new(&mut level)
                .speed(0.005)
                .range((neutral - range * 2.0)..=(neutral + range * 2.0))
                .max_decimals(2),
        );
        if lvl.changed() {
            let delta = level - avg;
            for x in rgb.iter_mut() {
                *x += delta;
            }
            changed = true;
        }
    });
    changed
}

/// Interruptor tipo iOS.
pub fn toggle(ui: &mut Ui, on: &mut bool) -> Response {
    let (rect, mut resp) = ui.allocate_exact_size(vec2(38.0, 22.0), Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let t = ui.ctx().animate_bool_responsive(resp.id, *on);
    let p = ui.painter();
    if t > 0.01 {
        paint_gradient_rect(p, rect, 11.0, t);
    }
    p.rect_filled(
        rect,
        CornerRadius::same(11),
        RAISED_HI.gamma_multiply(1.0 - t),
    );
    let x = egui::lerp(rect.left() + 11.0..=rect.right() - 11.0, t);
    p.circle_filled(pos2(x, rect.center().y), 8.5, Color32::WHITE);
    resp
}
