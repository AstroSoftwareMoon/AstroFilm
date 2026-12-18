//! Estado de la aplicación y acciones (todas pasan por el historial).

use crate::playback::Playback;
use crate::services::{JobMsg, MediaVisuals, PreviewRequest, PreviewWorker};
use crate::settings::Settings;
use astrofilm_ai::{AgentEvent, Turn};
use astrofilm_core::*;
use astrofilm_media::{AudioCache, MediaCache};
use astrofilm_render::RenderOptions;
use egui::TextureHandle;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Instant;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    Media,
    Titles,
    Effects,
    Transitions,
    Audio,
    Export,
    Versions,
}

impl Section {
    pub const ALL: [(Section, &'static str, &'static str); 7] = [
        (Section::Media, "🎞", "Medios"),
        (Section::Titles, "T", "Títulos"),
        (Section::Effects, "✨", "Efectos"),
        (Section::Transitions, "◑", "Transiciones"),
        (Section::Audio, "🎵", "Audio"),
        (Section::Export, "⬆", "Exportar"),
        (Section::Versions, "🕘", "Versiones"),
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RightTab {
    Inspector,
    Copilot,
}

#[derive(Clone)]
pub struct ChatItem {
    pub role: ChatRole,
    pub text: String,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ChatRole {
    User,
    Assistant,
    Tool,
    ToolError,
    Info,
}

pub struct Toast {
    pub text: String,
    pub error: bool,
    pub until: Instant,
}

pub struct ExportJob {
    pub name: String,
    pub path: PathBuf,
    pub progress: f32,
    pub done: Option<Result<(), String>>,
    pub cancel: Arc<std::sync::atomic::AtomicBool>,
}

pub struct Drag {
    pub kind: DragKind,
    pub clip: Id,
    pub grab_offset: f64,
    pub before: Project,
    pub moved: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum DragKind {
    Move,
    TrimStart,
    TrimEnd,
    Playhead,
}

pub struct AstroApp {
    pub project: Project,
    pub path: Option<PathBuf>,
    pub history: History,
    pub dirty: bool,
    pub last_save: Instant,

    pub playhead: f64,
    pub playing: bool,
    pub play_anchor: (Instant, f64),
    pub selection: Vec<Id>,

    pub zoom: f32,
    pub scroll: f32,
    pub section: Section,
    pub right: RightTab,
    pub preview_format: usize,
    pub show_safe: bool,

    pub frames: Arc<MediaCache>,
    pub audio: Arc<AudioCache>,
    pub preview: PreviewWorker,
    pub preview_tex: Option<TextureHandle>,
    pub preview_gen: u64,
    pub preview_last: Option<(f64, u64)>,
    pub preview_ms: f32,
    pub shared_project: Arc<Project>,
    pub project_gen: u64,

    pub visuals_tx: Sender<MediaVisuals>,
    pub visuals_rx: Receiver<MediaVisuals>,
    pub strips: HashMap<Id, (Vec<TextureHandle>, f64)>,
    pub waves: HashMap<Id, (Vec<f32>, usize)>,
    pub pending_visuals: Vec<MediaVisuals>,

    pub playback: Playback,

    pub chat: Vec<ChatItem>,
    pub chat_history: Vec<Turn>,
    pub chat_input: String,
    pub chat_seen: usize,
    pub inspector_scroll: Option<f32>,
    pub job: Option<(String, Receiver<JobMsg>)>,
    pub job_progress: Option<(f32, String)>,

    pub exports: Vec<ExportJob>,
    pub export_rx: Option<Receiver<(usize, f32, Option<Result<(), String>>)>>,
    pub export_preset: usize,
    pub export_quality: u8,
    pub export_formats: Vec<bool>,
    pub export_name: String,
    pub export_srt: bool,

    pub settings: Settings,
    pub show_settings: bool,
    pub show_palette: bool,
    pub palette_query: String,
    pub palette_index: usize,
    pub toasts: Vec<Toast>,
    pub drag: Option<Drag>,
    pub media_filter: String,
    pub title_text: String,
    pub screenshot: Option<crate::Screenshot>,
    pub frame_count: u64,
    pub ffmpeg: Option<String>,
    pub session_key: String,
    pub ollama_models: Vec<String>,
}

impl AstroApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        project: Option<Project>,
        path: Option<PathBuf>,
        screenshot: Option<crate::Screenshot>,
    ) -> Self {
        crate::theme::install(&cc.egui_ctx);
        let settings = Settings::load();
        let frames = Arc::new(MediaCache::default());
        frames
            .use_proxies
            .store(settings.use_proxies, std::sync::atomic::Ordering::Relaxed);
        let project = project.unwrap_or_else(|| Project::new("Proyecto sin título"));
        let audio = Arc::new(AudioCache::new(project.settings.sample_rate));
        let shared = Arc::new(project.clone());
        let (vt, vr) = channel();
        let preview = PreviewWorker::new(frames.clone(), cc.egui_ctx.clone());
        let playback = Playback::new(shared.clone(), audio.clone());
        let n_formats = project.formats.len();
        let mut app = Self {
            path,
            history: History::new(300),
            dirty: false,
            last_save: Instant::now(),
            playhead: 0.0,
            playing: false,
            play_anchor: (Instant::now(), 0.0),
            selection: vec![],
            zoom: 60.0,
            scroll: 0.0,
            section: Section::Media,
            right: RightTab::Inspector,
            preview_format: 0,
            show_safe: false,
            frames,
            audio,
            preview,
            preview_tex: None,
            preview_gen: 0,
            preview_last: None,
            preview_ms: 0.0,
            shared_project: shared,
            project_gen: 0,
            visuals_tx: vt,
            visuals_rx: vr,
            strips: HashMap::new(),
            waves: HashMap::new(),
            pending_visuals: vec![],
            playback,
            chat: vec![ChatItem {
                role: ChatRole::Assistant,
                text: "¡Hola! Soy tu copiloto de edición. Pídeme cambios con tus palabras; cada petición se deshace con Ctrl+Z.".into(),
            }],
            chat_history: vec![],
            chat_input: String::new(),
            chat_seen: 0,
            inspector_scroll: None,
            job: None,
            job_progress: None,
            exports: vec![],
            export_rx: None,
            export_preset: 0,
            export_quality: 70,
            export_formats: (0..n_formats).map(|i| i == 0).collect(),
            export_name: "astrofilm".into(),
            export_srt: false,
            settings,
            show_settings: false,
            show_palette: false,
            palette_query: String::new(),
            palette_index: 0,
            toasts: vec![],
            drag: None,
            media_filter: String::new(),
            title_text: "Tu título aquí".into(),
            screenshot,
            frame_count: 0,
            ffmpeg: astrofilm_media::ffmpeg::version(),
            session_key: String::new(),
            ollama_models: vec![],
            project,
        };
        app.on_project_loaded(&cc.egui_ctx);
        app
    }

    // ------------------------------------------------------------ proyecto

    pub fn on_project_loaded(&mut self, ctx: &egui::Context) {
        self.frames.reset();
        self.strips.clear();
        self.waves.clear();
        self.export_formats = (0..self.project.formats.len()).map(|i| i == 0).collect();
        for a in self.project.media.clone() {
            crate::services::load_visuals(
                a,
                self.audio.clone(),
                self.visuals_tx.clone(),
                ctx.clone(),
            );
        }
        self.export_name = slug(&self.project.name);
        self.sync();
    }

    /// Publica el proyecto para la vista previa y el audio.
    pub fn sync(&mut self) {
        self.project_gen += 1;
        self.shared_project = Arc::new(self.project.clone());
        if let Ok(mut s) = self.playback.shared.lock() {
            s.project = self.shared_project.clone();
            s.end = self.project.duration();
        }
        self.preview_last = None;
    }

    /// Aplica un cambio con su entrada del historial.
    pub fn edit<T>(&mut self, label: &str, f: impl FnOnce(&mut Project) -> T) -> T {
        let before = self.project.clone();
        let out = f(&mut self.project);
        if self.project != before {
            self.history.push(label, before);
            self.dirty = true;
            self.sync();
        }
        out
    }

    /// Como `edit`, pero para operaciones que pueden fallar.
    pub fn try_edit(
        &mut self,
        label: &str,
        f: impl FnOnce(&mut Project) -> Result<String, String>,
    ) {
        match self.edit(label, f) {
            Ok(msg) if !msg.is_empty() => self.toast(msg),
            Ok(_) => {}
            Err(e) => self.error(e),
        }
    }

    pub fn undo(&mut self) {
        if let Some(l) = self.history.undo(&mut self.project) {
            self.toast(format!("Deshecho: {l}"));
            self.dirty = true;
            self.selection.retain(|id| self.project.clip(*id).is_some());
            self.sync();
        }
    }

    pub fn redo(&mut self) {
        if let Some(l) = self.history.redo(&mut self.project) {
            self.toast(format!("Rehecho: {l}"));
            self.dirty = true;
            self.sync();
        }
    }

    pub fn toast(&mut self, text: impl Into<String>) {
        self.toasts.push(Toast {
            text: text.into(),
            error: false,
            until: Instant::now() + std::time::Duration::from_secs(4),
        });
    }

    pub fn error(&mut self, text: impl Into<String>) {
        self.toasts.push(Toast {
            text: text.into(),
            error: true,
            until: Instant::now() + std::time::Duration::from_secs(7),
        });
    }

    pub fn save(&mut self, save_as: bool) {
        let path = match (&self.path, save_as) {
            (Some(p), false) => Some(p.clone()),
            _ => rfd::FileDialog::new()
                .add_filter("Proyecto AstroFilm", &["astrofilm"])
                .set_file_name(format!("{}.astrofilm", slug(&self.project.name)))
                .save_file(),
        };
        let Some(path) = path else { return };
        match self.project.save(&path) {
            Ok(()) => {
                self.path = Some(path.clone());
                self.dirty = false;
                self.last_save = Instant::now();
                self.settings.push_recent(path);
                self.settings.save();
                self.toast("Proyecto guardado");
            }
            Err(e) => self.error(format!("No se pudo guardar: {e}")),
        }
    }

    pub fn open(&mut self, ctx: &egui::Context, path: Option<PathBuf>) {
        let path = path.or_else(|| {
            rfd::FileDialog::new()
                .add_filter("Proyecto AstroFilm", &["astrofilm"])
                .pick_file()
        });
        let Some(path) = path else { return };
        match Project::load(&path) {
            Ok(p) => {
                self.project = p;
                self.path = Some(path.clone());
                self.history = History::new(300);
                self.dirty = false;
                self.selection.clear();
                self.playhead = 0.0;
                self.settings.push_recent(path);
                self.settings.save();
                self.on_project_loaded(ctx);
                self.toast("Proyecto abierto");
            }
            Err(e) => self.error(format!("No se pudo abrir: {e}")),
        }
    }

    pub fn new_project(&mut self, ctx: &egui::Context) {
        self.project = Project::new("Proyecto sin título");
        self.path = None;
        self.history = History::new(300);
        self.selection.clear();
        self.playhead = 0.0;
        self.on_project_loaded(ctx);
    }

    pub fn import_paths(&mut self, ctx: &egui::Context, paths: Vec<PathBuf>, place: bool) {
        let mut ok = 0;
        for path in paths {
            let r = self.edit("Importar", |p| -> anyhow::Result<Id> {
                let id = astrofilm_media::import(p, &path)?;
                if place {
                    p.append_asset(id, None)?;
                }
                Ok(id)
            });
            match r {
                Ok(id) => {
                    ok += 1;
                    if let Some(a) = self.project.asset(id).cloned() {
                        crate::services::load_visuals(
                            a,
                            self.audio.clone(),
                            self.visuals_tx.clone(),
                            ctx.clone(),
                        );
                    }
                }
                Err(e) => self.error(format!("{}: {e}", path.display())),
            }
        }
        if ok > 0 {
            self.toast(format!("{ok} medios importados"));
        }
    }

    pub fn import_dialog(&mut self, ctx: &egui::Context) {
        if let Some(files) = rfd::FileDialog::new()
            .add_filter(
                "Medios",
                &[
                    "mp4", "mov", "mkv", "webm", "avi", "m4v", "mp3", "wav", "flac", "ogg", "m4a",
                    "aac", "png", "jpg", "jpeg", "webp", "gif",
                ],
            )
            .pick_files()
        {
            self.import_paths(ctx, files, true);
        }
    }

    pub fn load_demo(&mut self, ctx: &egui::Context) {
        let dir = crate::demo::demo_dir();
        match crate::demo::project(&dir) {
            Ok(p) => {
                self.project = p;
                self.path = None;
                self.history = History::new(300);
                self.selection.clear();
                self.on_project_loaded(ctx);
                self.toast("Demo cargada: prueba el copiloto 🌙");
            }
            Err(e) => self.error(format!("No se pudo crear la demo: {e}")),
        }
    }

    // ------------------------------------------------------------ reproducción

    pub fn set_playhead(&mut self, t: f64) {
        self.playhead = t.clamp(0.0, self.project.duration().max(0.0));
        self.play_anchor = (Instant::now(), self.playhead);
        if let Ok(mut s) = self.playback.shared.lock() {
            s.pos = self.playhead;
        }
    }

    pub fn toggle_play(&mut self) {
        self.playing = !self.playing;
        if self.playing && self.playhead >= self.project.duration() - 0.05 {
            self.set_playhead(0.0);
        }
        self.play_anchor = (Instant::now(), self.playhead);
        if let Ok(mut s) = self.playback.shared.lock() {
            s.playing = self.playing;
            s.pos = self.playhead;
            s.end = self.project.duration();
        }
    }

    pub fn tick_playback(&mut self) {
        if !self.playing {
            return;
        }
        let t = if self.playback.has_audio() {
            let s = self.playback.shared.lock().unwrap();
            if !s.playing {
                self.playing = false;
            }
            s.pos
        } else {
            let t = self.play_anchor.1 + self.play_anchor.0.elapsed().as_secs_f64();
            if t >= self.project.duration() {
                self.playing = false;
            }
            t
        };
        self.playhead = t.min(self.project.duration());
    }

    pub fn request_preview(&mut self, max_w: u32) {
        let fmt = self.preview_format;
        let key = (
            self.playhead,
            self.project_gen * 1000 + fmt as u64 * 10 + (max_w / 100) as u64,
        );
        if self.preview_last == Some(key) {
            return;
        }
        self.preview_last = Some(key);
        self.preview_gen += 1;
        let opts = if fmt == 0 {
            RenderOptions::for_project(&self.project, max_w)
        } else {
            let v = &self.project.formats[fmt.min(self.project.formats.len() - 1)];
            let h_max = (max_w as f64 * 9.0 / 16.0) as u32;
            let w = ((h_max as f64) * v.width as f64 / v.height as f64) as u32;
            RenderOptions::for_variant(&self.project, v, w.min(max_w))
        };
        self.preview.request(PreviewRequest {
            project: self.shared_project.clone(),
            time: self.playhead,
            opts,
            generation: self.preview_gen,
        });
    }

    // ------------------------------------------------------------ edición rápida

    pub fn split_at_playhead(&mut self) {
        let t = self.playhead;
        let sel = self.selection.clone();
        let n = self.edit("Cortar", |p| {
            if sel.is_empty() {
                p.split_all_at(t)
            } else {
                sel.iter()
                    .filter(|id| matches!(p.split_clip(**id, t), Ok(Some(_))))
                    .count()
            }
        });
        if n == 0 {
            self.toast("No hay nada que cortar en el cabezal");
        }
    }

    pub fn delete_selection(&mut self, ripple: bool) {
        let sel = std::mem::take(&mut self.selection);
        if sel.is_empty() {
            return;
        }
        let r = self.edit(if ripple { "Borrar con rizo" } else { "Borrar" }, |p| {
            for id in &sel {
                p.delete_clip(*id, ripple)?;
            }
            Ok::<(), EditError>(())
        });
        if let Err(e) = r {
            self.error(e.to_string());
        }
    }

    pub fn duplicate_selection(&mut self) {
        let sel = self.selection.clone();
        self.try_edit("Duplicar", |p| {
            for id in sel {
                p.duplicate_clip(id).map_err(|e| e.to_string())?;
            }
            Ok(String::new())
        });
    }

    pub fn add_marker(&mut self) {
        let t = self.playhead;
        let n = self.project.markers.len() + 1;
        self.edit("Marcador", |p| {
            p.add_marker(t, format!("Marcador {n}"), MarkerKind::Note)
        });
    }

    // ------------------------------------------------------------ IA y tareas

    pub fn busy(&self) -> bool {
        self.job.is_some()
    }

    /// Lanza una tarea que modifica una copia del proyecto en otro hilo.
    pub fn spawn_project_job(
        &mut self,
        label: &str,
        f: impl FnOnce(&mut Project, &AudioCache, &Sender<JobMsg>) -> Result<String, String>
        + Send
        + 'static,
    ) {
        if self.busy() {
            self.toast("Espera a que termine la tarea en curso");
            return;
        }
        let (tx, rx) = channel();
        let mut p = self.project.clone();
        let audio = self.audio.clone();
        let label_s = label.to_string();
        std::thread::spawn(move || {
            let r = f(&mut p, &audio, &tx);
            if r.is_ok() {
                let _ = tx.send(JobMsg::Project(Box::new(p), label_s));
            }
            let _ = tx.send(JobMsg::Done(r));
        });
        self.job = Some((label.to_string(), rx));
        self.job_progress = Some((0.0, label.to_string()));
    }

    pub fn ask_copilot(&mut self, prompt: String) {
        let prompt = prompt.trim().to_string();
        if prompt.is_empty() {
            return;
        }
        self.right = RightTab::Copilot;
        self.chat.push(ChatItem {
            role: ChatRole::User,
            text: prompt.clone(),
        });
        let mut cfg = self.settings.provider.clone();
        if !self.session_key.is_empty() {
            cfg.api_key = Some(self.session_key.clone());
        }
        let history = self.chat_history.clone();
        let playhead = self.playhead;
        let p_clone = prompt.clone();
        self.spawn_project_job(
            &format!("IA: {}", short(&prompt, 40)),
            move |p, audio, tx| {
                let mut tb = astrofilm_ai::Toolbox::new(p, audio);
                tb.playhead = playhead;
                let tx2 = tx.clone();
                astrofilm_ai::run(&cfg, &history, &p_clone, &mut tb, &mut |e| {
                    let _ = tx2.send(JobMsg::Event(e));
                })
                .map_err(|e| format!("{e:#}"))
            },
        );
        self.chat_history.push(Turn {
            user: prompt,
            assistant: String::new(),
        });
    }

    pub fn poll_jobs(&mut self, ctx: &egui::Context) {
        // Miniaturas.
        while let Ok(v) = self.visuals_rx.try_recv() {
            self.pending_visuals.push(v);
        }
        for v in std::mem::take(&mut self.pending_visuals) {
            let texs: Vec<TextureHandle> = v
                .strip
                .into_iter()
                .enumerate()
                .map(|(i, img)| {
                    ctx.load_texture(
                        format!("strip-{}-{i}", v.asset),
                        img,
                        egui::TextureOptions::LINEAR,
                    )
                })
                .collect();
            self.strips.insert(v.asset, (texs, v.strip_every));
            self.waves
                .insert(v.asset, (v.waveform, v.waveform_per_second));
        }
        // Tarea en curso.
        let mut finished = None;
        let mut new_project = None;
        if let Some((_, rx)) = &self.job {
            while let Ok(m) = rx.try_recv() {
                match m {
                    JobMsg::Progress(f, s) => self.job_progress = Some((f, s)),
                    JobMsg::Event(e) => match e {
                        AgentEvent::Text(t) => {
                            if let Some(last) = self.chat_history.last_mut() {
                                last.assistant = t.clone();
                            }
                            self.chat.push(ChatItem {
                                role: ChatRole::Assistant,
                                text: t,
                            });
                        }
                        AgentEvent::ToolCall(n, _) => {
                            self.job_progress = Some((0.5, format!("Usando «{n}»…")))
                        }
                        AgentEvent::ToolResult(n, r) => self.chat.push(ChatItem {
                            role: ChatRole::Tool,
                            text: format!("{n} · {r}"),
                        }),
                        AgentEvent::ToolError(n, r) => self.chat.push(ChatItem {
                            role: ChatRole::ToolError,
                            text: format!("{n} · {r}"),
                        }),
                        AgentEvent::Info(i) => self.chat.push(ChatItem {
                            role: ChatRole::Info,
                            text: i,
                        }),
                    },
                    JobMsg::Project(p, label) => new_project = Some((p, label)),
                    JobMsg::Done(r) => finished = Some(r),
                }
            }
        }
        if let Some((p, label)) = new_project
            && *p != self.project
        {
            let before = std::mem::replace(&mut self.project, *p);
            self.history.push(label, before);
            self.dirty = true;
            self.selection.retain(|id| self.project.clip(*id).is_some());
            // Medios nuevos (p. ej. proxies) o análisis: refrescar visuales que falten.
            for a in self.project.media.clone() {
                if !self.strips.contains_key(&a.id) {
                    crate::services::load_visuals(
                        a,
                        self.audio.clone(),
                        self.visuals_tx.clone(),
                        ctx.clone(),
                    );
                }
            }
            self.sync();
        }
        if let Some(r) = finished {
            let label = self.job.take().map(|j| j.0).unwrap_or_default();
            self.job_progress = None;
            match r {
                Ok(msg) => {
                    if !label.starts_with("IA:") && !msg.is_empty() {
                        self.toast(msg);
                    }
                }
                Err(e) => {
                    if label.starts_with("IA:") {
                        self.chat.push(ChatItem {
                            role: ChatRole::ToolError,
                            text: e,
                        });
                    } else {
                        self.error(e);
                    }
                }
            }
        }
        // Exportaciones.
        if let Some(rx) = &self.export_rx {
            while let Ok((i, prog, done)) = rx.try_recv() {
                if let Some(j) = self.exports.get_mut(i) {
                    j.progress = prog;
                    if let Some(d) = done {
                        j.done = Some(d);
                    }
                }
            }
        }
        self.toasts.retain(|t| t.until > Instant::now());
    }

    /// Exporta los formatos marcados en cola, en otro hilo.
    pub fn start_export(&mut self) {
        let preset = astrofilm_media::Preset::ALL[self.export_preset];
        let dir = self
            .settings
            .export_dir
            .clone()
            .or_else(dirs::video_dir)
            .unwrap_or_else(|| std::env::current_dir().unwrap_or_default());
        let mut jobs = Vec::new();
        for (i, on) in self.export_formats.iter().enumerate() {
            if !*on {
                continue;
            }
            let v = self.project.formats.get(i).cloned();
            let suffix = if i == 0 {
                String::new()
            } else {
                format!(
                    "-{}",
                    slug(v.as_ref().map(|v| v.name.as_str()).unwrap_or(""))
                )
            };
            let path = dir.join(format!(
                "{}{suffix}.{}",
                self.export_name,
                preset.extension()
            ));
            let mut s = astrofilm_media::ExportSettings::new(&path, preset);
            s.quality = self.export_quality;
            if i > 0 {
                s.variant = v;
            }
            jobs.push(s);
        }
        if jobs.is_empty() {
            self.error("Marca al menos un formato");
            return;
        }
        if self.export_srt {
            let srt = astrofilm_ai::captions::srt(&self.project);
            let p = dir.join(format!("{}.srt", self.export_name));
            if std::fs::write(&p, srt).is_ok() {
                self.toast(format!("Subtítulos: {}", p.display()));
            }
        }
        let (tx, rx) = channel();
        self.export_rx = Some(rx);
        let base = self.exports.len();
        let project = self.project.clone();
        let frames = self.frames.clone();
        let audio = self.audio.clone();
        let mut cancels = Vec::new();
        for (k, s) in jobs.iter().enumerate() {
            let cancel = Arc::new(std::sync::atomic::AtomicBool::new(false));
            cancels.push(cancel.clone());
            self.exports.push(ExportJob {
                name: s
                    .variant
                    .as_ref()
                    .map(|v| v.name.clone())
                    .unwrap_or_else(|| "Formato del proyecto".into()),
                path: s.path.clone(),
                progress: 0.0,
                done: None,
                cancel,
            });
            let _ = k;
        }
        std::thread::spawn(move || {
            for (k, s) in jobs.into_iter().enumerate() {
                let i = base + k;
                let cancel = cancels[k].clone();
                let tx2 = tx.clone();
                let r = astrofilm_media::export(&project, &s, &frames, &audio, &mut |a, n| {
                    let _ = tx2.send((i, a as f32 / n.max(1) as f32, None));
                    !cancel.load(std::sync::atomic::Ordering::Relaxed)
                });
                let _ = tx.send((i, 1.0, Some(r.map_err(|e| e.to_string()))));
            }
        });
        self.toast("Exportación en marcha");
    }

    pub fn autosave(&mut self) {
        if self.settings.autosave && self.dirty && self.last_save.elapsed().as_secs() > 30 {
            if let Some(p) = &self.path
                && self.project.save(p).is_ok()
            {
                self.dirty = false;
            }
            self.last_save = Instant::now();
        }
    }

    pub fn selected_clip(&self) -> Option<Id> {
        self.selection
            .first()
            .copied()
            .filter(|id| self.project.clip(*id).is_some())
    }
}

pub fn slug(s: &str) -> String {
    let s: String = s
        .to_lowercase()
        .chars()
        .map(|c| match c {
            'á' => 'a',
            'é' => 'e',
            'í' => 'i',
            'ó' => 'o',
            'ú' | 'ü' => 'u',
            'ñ' => 'n',
            c if c.is_ascii_alphanumeric() => c,
            _ => '-',
        })
        .collect();
    let s = s
        .split('-')
        .filter(|x| !x.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    if s.is_empty() { "astrofilm".into() } else { s }
}

pub fn short(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_string()
    } else {
        format!("{}…", s.chars().take(n).collect::<String>())
    }
}
