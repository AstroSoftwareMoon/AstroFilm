//! El aspecto de la familia Astro: negro profundo, grises "de estudio" y el
//! degradado morado → magenta de la luna. Tipografía Outfit.

use egui::{
    Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Stroke, TextStyle,
    Visuals,
};
use std::sync::Arc;

pub const VIOLET: Color32 = Color32::from_rgb(0x7a, 0x00, 0xff);
pub const PURPLE: Color32 = Color32::from_rgb(0xd9, 0x00, 0xe6);
pub const PINK: Color32 = Color32::from_rgb(0xff, 0x0a, 0xa0);
pub const LILAC: Color32 = Color32::from_rgb(0xb9, 0x8c, 0xff);

pub const PAGE: Color32 = Color32::from_rgb(0x1e, 0x1e, 0x20);
pub const SIDEBAR: Color32 = Color32::from_rgb(0x17, 0x17, 0x19);
pub const DEEP: Color32 = Color32::from_rgb(0x12, 0x12, 0x14);
pub const RAISED: Color32 = Color32::from_rgb(0x2a, 0x2a, 0x2d);
pub const RAISED_HI: Color32 = Color32::from_rgb(0x35, 0x35, 0x38);
pub const SECONDARY: Color32 = Color32::from_rgb(0x8e, 0x8e, 0x93);
pub const DIVIDER: Color32 = Color32::from_rgb(0x2c, 0x2c, 0x2e);
pub const TEXT: Color32 = Color32::from_rgb(0xf2, 0xf2, 0xf3);
pub const DESTRUCTIVE: Color32 = Color32::from_rgb(0xff, 0x45, 0x3a);
pub const OK: Color32 = Color32::from_rgb(0x30, 0xd1, 0x58);

pub const CLIP_VIDEO: Color32 = Color32::from_rgb(0x4b, 0x22, 0xb8);
pub const CLIP_AUDIO: Color32 = Color32::from_rgb(0x0d, 0x7d, 0x73);
pub const CLIP_TEXT: Color32 = Color32::from_rgb(0xb0, 0x08, 0x78);
pub const CLIP_OTHER: Color32 = Color32::from_rgb(0x4a, 0x4a, 0x55);

pub fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_unmultiplied(
        l(a.r(), b.r()),
        l(a.g(), b.g()),
        l(a.b(), b.b()),
        l(a.a(), b.a()),
    )
}

/// Degradado de la marca en `t` (0 = morado, 1 = magenta).
pub fn brand(t: f32) -> Color32 {
    if t < 0.5 {
        lerp_color(VIOLET, PURPLE, t * 2.0)
    } else {
        lerp_color(PURPLE, PINK, (t - 0.5) * 2.0)
    }
}

pub fn install(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert(
        "outfit".into(),
        Arc::new(FontData::from_static(include_bytes!(
            "../../../assets/fonts/Outfit-Regular.ttf"
        ))),
    );
    fonts.font_data.insert(
        "outfit-semibold".into(),
        Arc::new(FontData::from_static(include_bytes!(
            "../../../assets/fonts/Outfit-SemiBold.ttf"
        ))),
    );
    fonts.font_data.insert(
        "outfit-bold".into(),
        Arc::new(FontData::from_static(include_bytes!(
            "../../../assets/fonts/Outfit-Bold.ttf"
        ))),
    );
    fonts
        .families
        .get_mut(&FontFamily::Proportional)
        .unwrap()
        .insert(0, "outfit".into());
    fonts.families.insert(
        FontFamily::Name("semibold".into()),
        vec!["outfit-semibold".into(), "outfit".into()],
    );
    fonts.families.insert(
        FontFamily::Name("bold".into()),
        vec!["outfit-bold".into(), "outfit".into()],
    );
    // Los símbolos y emojis siguen saliendo de las fuentes por defecto de egui.
    for fam in [
        FontFamily::Name("semibold".into()),
        FontFamily::Name("bold".into()),
    ] {
        let extra: Vec<String> = fonts.families[&FontFamily::Proportional]
            .iter()
            .skip(1)
            .cloned()
            .collect();
        fonts.families.get_mut(&fam).unwrap().extend(extra);
    }
    ctx.set_fonts(fonts);

    let mut v = Visuals::dark();
    v.panel_fill = PAGE;
    v.window_fill = Color32::from_rgb(0x1b, 0x1b, 0x1e);
    v.extreme_bg_color = DEEP;
    v.faint_bg_color = Color32::from_rgb(0x22, 0x22, 0x25);
    v.hyperlink_color = LILAC;
    v.selection.bg_fill = Color32::from_rgba_unmultiplied(0xd9, 0x00, 0xe6, 90);
    v.selection.stroke = Stroke::new(1.0, PINK);
    v.window_corner_radius = CornerRadius::same(16);
    v.menu_corner_radius = CornerRadius::same(12);
    v.window_stroke = Stroke::new(1.0, Color32::from_white_alpha(22));
    v.override_text_color = None;
    let r = CornerRadius::same(10);
    for w in [
        &mut v.widgets.noninteractive,
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        w.corner_radius = r;
    }
    v.widgets.noninteractive.bg_fill = PAGE;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, DIVIDER);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT);
    v.widgets.inactive.bg_fill = RAISED;
    v.widgets.inactive.weak_bg_fill = RAISED;
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, Color32::from_rgb(0xd1, 0xd1, 0xd6));
    v.widgets.inactive.bg_stroke = Stroke::NONE;
    v.widgets.hovered.bg_fill = RAISED_HI;
    v.widgets.hovered.weak_bg_fill = RAISED_HI;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, Color32::from_white_alpha(30));
    v.widgets.hovered.fg_stroke = Stroke::new(1.0, Color32::WHITE);
    v.widgets.active.bg_fill = Color32::from_rgb(0x3d, 0x1a, 0x5a);
    v.widgets.active.weak_bg_fill = Color32::from_rgb(0x3d, 0x1a, 0x5a);
    v.widgets.active.bg_stroke = Stroke::new(1.0, PINK);
    v.widgets.active.fg_stroke = Stroke::new(1.0, Color32::WHITE);
    v.slider_trailing_fill = true;
    ctx.set_visuals(v);

    ctx.global_style_mut(|s| {
        s.spacing.item_spacing = egui::vec2(8.0, 6.0);
        s.spacing.button_padding = egui::vec2(10.0, 5.0);
        s.spacing.interact_size.y = 26.0;
        s.spacing.slider_width = 150.0;
        s.text_styles.insert(
            TextStyle::Heading,
            FontId::new(22.0, FontFamily::Name("bold".into())),
        );
        s.text_styles
            .insert(TextStyle::Body, FontId::new(14.5, FontFamily::Proportional));
        s.text_styles.insert(
            TextStyle::Button,
            FontId::new(14.0, FontFamily::Proportional),
        );
        s.text_styles.insert(
            TextStyle::Small,
            FontId::new(11.5, FontFamily::Proportional),
        );
        s.text_styles.insert(
            TextStyle::Monospace,
            FontId::new(13.0, FontFamily::Monospace),
        );
    });
}

pub fn semibold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("semibold".into()))
}

pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}

pub fn regular(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}
