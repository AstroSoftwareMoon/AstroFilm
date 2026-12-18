//! AstroFilm: editor de vídeo escrito en Rust, de la familia Astro.

#![cfg_attr(
    all(not(debug_assertions), target_os = "windows"),
    windows_subsystem = "windows"
)]

mod app;
mod demo;
mod playback;
mod services;
mod settings;
mod theme;
mod timeline;
mod ui_panels;
mod ui_side;
mod viewer;
mod widgets;

use app::*;
use egui::{Color32, CornerRadius, Key, Modifiers, Ui, vec2};
use std::path::PathBuf;

/// Captura automática (para la documentación y las pruebas).
#[derive(Clone)]
pub struct Screenshot {
    pub path: PathBuf,
    pub after_frames: u64,
    pub script: Vec<String>,
}

impl eframe::App for AstroApp {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.frame_count += 1;
        self.poll_jobs(&ctx);
        self.tick_playback();
        self.autosave();
        shortcuts(self, &ctx);
        dropped_files(self, &ctx);
        if self.playing || self.busy() || self.exports.iter().any(|e| e.done.is_none()) {
            ctx.request_repaint();
        }

        let panel_frame = |fill: Color32| {
            egui::Frame::default()
                .fill(fill)
                .inner_margin(egui::Margin::symmetric(10, 4))
        };

        egui::Panel::top("barra")
            .exact_size(68.0)
            .frame(egui::Frame::default().fill(theme::DEEP))
            .show(ui, |ui| ui_panels::top_bar(self, ui));
        egui::Panel::left("lateral")
            .exact_size(206.0)
            .resizable(false)
            .frame(panel_frame(theme::SIDEBAR).inner_margin(egui::Margin::symmetric(12, 8)))
            .show(ui, |ui| ui_panels::sidebar(self, ui));
        egui::Panel::bottom("linea")
            .resizable(true)
            .default_size(330.0)
            .size_range(180.0..=700.0)
            .frame(panel_frame(theme::PAGE).inner_margin(egui::Margin {
                left: 8,
                right: 10,
                top: 6,
                bottom: 10,
            }))
            .show(ui, |ui| {
                timeline::toolbar(self, ui);
                ui.add_space(4.0);
                timeline::timeline(self, ui);
            });
        egui::Panel::left("biblioteca")
            .default_size(300.0)
            .size_range(240.0..=460.0)
            .frame(panel_frame(theme::PAGE))
            .show(ui, |ui| ui_panels::left_panel(self, ui));
        egui::Panel::right("derecha")
            .default_size(360.0)
            .size_range(300.0..=560.0)
            .frame(panel_frame(theme::PAGE))
            .show(ui, |ui| ui_side::right_panel(self, ui));
        egui::CentralPanel::default()
            .frame(
                egui::Frame::default()
                    .fill(theme::PAGE)
                    .inner_margin(egui::Margin::symmetric(6, 4)),
            )
            .show(ui, |ui| viewer::viewer(self, ui));

        ui_side::palette(self, &ctx);
        ui_side::settings_window(self, &ctx);
        toasts(self, &ctx);
        screenshot(self, &ctx);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.settings.save();
    }
}

fn shortcuts(app: &mut AstroApp, ctx: &egui::Context) {
    let typing = ctx.egui_wants_keyboard_input();
    let cmd = Modifiers::COMMAND;
    let shift_cmd = Modifiers::COMMAND | Modifiers::SHIFT;
    let pressed = |m: Modifiers, k: Key| ctx.input_mut(|i| i.consume_key(m, k));
    if pressed(cmd, Key::K) {
        app.show_palette = !app.show_palette;
    }
    if pressed(shift_cmd, Key::Z) || pressed(cmd, Key::Y) {
        app.redo();
    }
    if pressed(cmd, Key::Z) {
        app.undo();
    }
    if pressed(cmd, Key::S) {
        app.save(false);
    }
    if pressed(cmd, Key::O) {
        app.open(ctx, None);
    }
    if pressed(cmd, Key::I) {
        app.import_dialog(ctx);
    }
    if pressed(cmd, Key::D) {
        app.duplicate_selection();
    }
    if typing || app.show_palette {
        return;
    }
    let fps = app.project.settings.fps;
    if (pressed(Modifiers::NONE, Key::Space) || pressed(Modifiers::NONE, Key::L))
        && (!app.playing || ctx.input(|i| i.key_pressed(Key::Space)))
    {
        app.toggle_play();
    }
    if pressed(Modifiers::NONE, Key::K) && app.playing {
        app.toggle_play();
    }
    if pressed(Modifiers::NONE, Key::J) {
        app.set_playhead(app.playhead - 5.0);
    }
    if pressed(Modifiers::NONE, Key::ArrowLeft) {
        app.set_playhead(app.playhead - 1.0 / fps);
    }
    if pressed(Modifiers::NONE, Key::ArrowRight) {
        app.set_playhead(app.playhead + 1.0 / fps);
    }
    if pressed(Modifiers::SHIFT, Key::ArrowLeft) {
        app.set_playhead(app.playhead - 1.0);
    }
    if pressed(Modifiers::SHIFT, Key::ArrowRight) {
        app.set_playhead(app.playhead + 1.0);
    }
    if pressed(Modifiers::NONE, Key::Home) {
        app.set_playhead(0.0);
    }
    if pressed(Modifiers::NONE, Key::End) {
        app.set_playhead(app.project.duration());
    }
    if pressed(Modifiers::NONE, Key::S) || pressed(cmd, Key::B) {
        app.split_at_playhead();
    }
    if pressed(Modifiers::SHIFT, Key::Delete) || pressed(Modifiers::SHIFT, Key::Backspace) {
        app.delete_selection(true);
    }
    if pressed(Modifiers::NONE, Key::Delete) || pressed(Modifiers::NONE, Key::Backspace) {
        app.delete_selection(false);
    }
    if pressed(Modifiers::NONE, Key::M) {
        app.add_marker();
    }
    if pressed(Modifiers::NONE, Key::Plus) || pressed(Modifiers::NONE, Key::Equals) {
        app.zoom = (app.zoom * 1.25).min(800.0);
    }
    if pressed(Modifiers::NONE, Key::Minus) {
        app.zoom = (app.zoom / 1.25).max(2.0);
    }
    if pressed(Modifiers::NONE, Key::Escape) {
        app.selection.clear();
    }
}

fn dropped_files(app: &mut AstroApp, ctx: &egui::Context) {
    let files: Vec<PathBuf> = ctx.input(|i| {
        i.raw
            .dropped_files
            .iter()
            .map(|f| f.path().to_path_buf())
            .collect()
    });
    if files.is_empty() {
        return;
    }
    let (projects, media): (Vec<PathBuf>, Vec<PathBuf>) = files
        .into_iter()
        .partition(|p| p.extension().is_some_and(|e| e == "astrofilm"));
    if let Some(p) = projects.into_iter().next() {
        app.open(ctx, Some(p));
    }
    if !media.is_empty() {
        app.import_paths(ctx, media, true);
    }
}

fn toasts(app: &mut AstroApp, ctx: &egui::Context) {
    let screen = ctx.content_rect();
    let mut y = screen.bottom() - 24.0;
    for t in app.toasts.iter().rev().take(4) {
        let galley = ctx
            .fonts_mut(|f| f.layout_no_wrap(t.text.clone(), theme::regular(14.0), Color32::WHITE));
        let size = galley.size() + vec2(32.0, 18.0);
        let rect =
            egui::Rect::from_center_size(egui::pos2(screen.center().x, y - size.y / 2.0), size);
        let layer = egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique(("toast", y as i32)));
        let p = ctx.layer_painter(layer);
        widgets::paint_glass(&p, rect, 18);
        if t.error {
            p.rect_stroke(
                rect,
                CornerRadius::same(18),
                egui::Stroke::new(1.5, theme::DESTRUCTIVE),
                egui::StrokeKind::Inside,
            );
        }
        p.galley(rect.min + vec2(16.0, 9.0), galley, Color32::WHITE);
        y -= size.y + 8.0;
    }
    if !app.toasts.is_empty() {
        ctx.request_repaint_after(std::time::Duration::from_millis(250));
    }
}

fn shot_slot() -> &'static std::sync::Arc<std::sync::Mutex<Option<std::sync::Arc<egui::ColorImage>>>>
{
    static S: std::sync::OnceLock<
        std::sync::Arc<std::sync::Mutex<Option<std::sync::Arc<egui::ColorImage>>>>,
    > = std::sync::OnceLock::new();
    S.get_or_init(Default::default)
}

/// Modo captura: ejecuta un pequeño guion y guarda la ventana como PNG.
fn screenshot(app: &mut AstroApp, ctx: &egui::Context) {
    let Some(shot) = app.screenshot.clone() else {
        return;
    };
    ctx.request_repaint();
    // Guion: acciones separadas por ';' que se ejecutan en el fotograma 3.
    if app.frame_count == 3 {
        for step in &shot.script {
            let (cmd, arg) = step.split_once('=').unwrap_or((step.as_str(), ""));
            match cmd {
                "demo" => app.load_demo(ctx),
                "open" => app.open(ctx, Some(PathBuf::from(arg))),
                "section" => {
                    app.section = match arg {
                        "titles" => Section::Titles,
                        "effects" => Section::Effects,
                        "transitions" => Section::Transitions,
                        "audio" => Section::Audio,
                        "export" => Section::Export,
                        "versions" => Section::Versions,
                        _ => Section::Media,
                    }
                }
                "copilot" => app.right = RightTab::Copilot,
                "ask" => {
                    // Ejecuta la IA local de forma síncrona para la captura.
                    app.chat.push(ChatItem {
                        role: ChatRole::User,
                        text: arg.to_string(),
                    });
                    let mut p = app.project.clone();
                    let mut tb = astrofilm_ai::Toolbox::new(&mut p, &app.audio);
                    tb.playhead = app.playhead;
                    let mut items = Vec::new();
                    let r = astrofilm_ai::agent::run_local(arg, &mut tb, &mut |e| match e {
                        astrofilm_ai::AgentEvent::ToolResult(n, r) => items.push(ChatItem {
                            role: ChatRole::Tool,
                            text: format!("{n} · {r}"),
                        }),
                        astrofilm_ai::AgentEvent::ToolError(n, r) => items.push(ChatItem {
                            role: ChatRole::ToolError,
                            text: format!("{n} · {r}"),
                        }),
                        _ => {}
                    });
                    app.chat.extend(items);
                    if let Ok(t) = r {
                        app.chat.push(ChatItem {
                            role: ChatRole::Assistant,
                            text: t,
                        });
                    }
                    app.history
                        .push(format!("IA: {arg}"), std::mem::replace(&mut app.project, p));
                    app.sync();
                }
                "select" => {
                    let i: usize = arg.parse().unwrap_or(0);
                    if let Some(id) = app
                        .project
                        .main_track(astrofilm_core::TrackKind::Video)
                        .and_then(|t| app.project.track(t))
                        .and_then(|t| t.clips.get(i))
                        .map(|c| c.id)
                    {
                        app.selection = vec![id];
                    }
                }
                "playhead" => app.set_playhead(arg.parse().unwrap_or(0.0)),
                "format" => app.preview_format = arg.parse().unwrap_or(0),
                "zoom" => app.zoom = arg.parse().unwrap_or(60.0),
                "palette" => {
                    app.show_palette = true;
                    app.palette_query = arg.to_string();
                }
                "settings" => app.show_settings = true,
                "provider" => {
                    app.settings.provider.kind = match arg {
                        "claude" => astrofilm_ai::ProviderKind::Claude,
                        "ollama" => astrofilm_ai::ProviderKind::Ollama,
                        "openai" => astrofilm_ai::ProviderKind::OpenAiCompatible,
                        _ => astrofilm_ai::ProviderKind::Local,
                    }
                }
                "scroll" => app.inspector_scroll = arg.parse().ok(),
                "welcome" => {}
                _ => log::warn!("paso de guion desconocido: {step}"),
            }
        }
    }
    if app.frame_count == shot.after_frames - 2 {
        app.toasts.clear();
    }
    let ready =
        app.frame_count >= shot.after_frames && app.job.is_none() && app.pending_visuals.is_empty();
    if ready
        && app.frame_count < shot.after_frames + 1000
        && !ctx.data(|d| {
            d.get_temp::<bool>(egui::Id::unique("shot-sent"))
                .unwrap_or(false)
        })
    {
        ctx.data_mut(|d| d.insert_temp(egui::Id::unique("shot-sent"), true));
        let slot = shot_slot().clone();
        let c2 = ctx.clone();
        ctx.request_screenshot(move |img| {
            *slot.lock().unwrap() = Some(img);
            c2.request_repaint();
        });
    }
    let image = shot_slot().lock().unwrap().take();
    if let Some(img) = image {
        let [w, h] = img.resolution();
        let rgba: Vec<u8> = img.pixels().iter().flat_map(|c| c.to_array()).collect();
        match astrofilm_ai::mcp::save_png(&shot.path, w as u32, h as u32, &rgba) {
            Ok(()) => eprintln!("captura guardada en {}", shot.path.display()),
            Err(e) => eprintln!("no se pudo guardar la captura: {e}"),
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }
}

fn icon() -> egui::IconData {
    // Icono de la ventana: la luna con el degradado, pintada a mano.
    let n = 64usize;
    let mut rgba = vec![0u8; n * n * 4];
    let c = (n as f32 / 2.0, n as f32 / 2.0);
    let r = n as f32 * 0.46;
    let c2 = (c.0 + r * 0.42, c.1 - r * 0.30);
    let r2 = r * 0.8;
    for y in 0..n {
        for x in 0..n {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            let d1 = ((fx - c.0).powi(2) + (fy - c.1).powi(2)).sqrt();
            let d2 = ((fx - c2.0).powi(2) + (fy - c2.1).powi(2)).sqrt();
            let a = ((r - d1).clamp(0.0, 1.0)) * ((d2 - r2).clamp(0.0, 1.0));
            if a > 0.0 {
                let t = (fx / n as f32 * 0.6 + (n as f32 - fy) / n as f32 * 0.4).clamp(0.0, 1.0);
                let col = theme::brand(t);
                let i = (y * n + x) * 4;
                rgba[i] = col.r();
                rgba[i + 1] = col.g();
                rgba[i + 2] = col.b();
                rgba[i + 3] = (a * 255.0) as u8;
            }
        }
    }
    egui::IconData {
        rgba,
        width: n as u32,
        height: n as u32,
    }
}

fn main() -> eframe::Result {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn")).init();
    let args: Vec<String> = std::env::args().collect();
    let mut path = None;
    let mut shot = None;
    let mut size = [1500.0, 920.0];
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--screenshot" => {
                let out = PathBuf::from(
                    args.get(i + 1)
                        .cloned()
                        .unwrap_or_else(|| "captura.png".into()),
                );
                let script = args
                    .get(i + 2)
                    .map(|s| {
                        s.split(';')
                            .map(String::from)
                            .filter(|s| !s.is_empty())
                            .collect()
                    })
                    .unwrap_or_default();
                shot = Some(Screenshot {
                    path: out,
                    after_frames: 40,
                    script,
                });
                i += 2;
            }
            "--size" => {
                if let Some((w, h)) = args.get(i + 1).and_then(|s| s.split_once('x')) {
                    size = [w.parse().unwrap_or(1500.0), h.parse().unwrap_or(920.0)];
                }
                i += 1;
            }
            "--version" | "-V" => {
                println!("AstroFilm {}", env!("CARGO_PKG_VERSION"));
                return Ok(());
            }
            "--help" | "-h" => {
                println!(
                    "AstroFilm {} — editor de vídeo en Rust\n\nUso: astrofilm [proyecto.astrofilm]\n\nPara la línea de comandos y el servidor MCP, usa `astrofilm-cli`.",
                    env!("CARGO_PKG_VERSION")
                );
                return Ok(());
            }
            a if !a.starts_with("--") => path = Some(PathBuf::from(a)),
            _ => {}
        }
        i += 1;
    }
    let project = path
        .as_ref()
        .and_then(|p| astrofilm_core::Project::load(p).ok());
    let path = if project.is_some() { path } else { None };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("AstroFilm")
            .with_app_id("astrofilm")
            .with_inner_size(size)
            .with_min_inner_size([1100.0, 700.0])
            .with_icon(icon()),
        ..Default::default()
    };
    eframe::run_native(
        "AstroFilm",
        options,
        Box::new(move |cc| Ok(Box::new(AstroApp::new(cc, project, path, shot)))),
    )
}
