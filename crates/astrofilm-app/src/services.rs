//! Trabajo en segundo plano: vista previa, miniaturas/formas de onda y tareas.

use astrofilm_core::{Id, MediaAsset, Project};
use astrofilm_media::{AudioCache, MediaCache, ops};
use astrofilm_render::{Frame, RenderOptions, render};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};

// ---------------------------------------------------------------- vista previa

pub struct PreviewRequest {
    pub project: Arc<Project>,
    pub time: f64,
    pub opts: RenderOptions,
    pub generation: u64,
}

pub struct PreviewResult {
    pub frame: Frame,
    pub time: f64,
    pub generation: u64,
    pub ms: f32,
}

/// Un hilo que pinta siempre la petición más reciente (descarta las viejas).
pub struct PreviewWorker {
    pending: Arc<(Mutex<Option<PreviewRequest>>, std::sync::Condvar)>,
    pub rx: Receiver<PreviewResult>,
}

impl PreviewWorker {
    pub fn new(frames: Arc<MediaCache>, ctx: egui::Context) -> Self {
        let pending: Arc<(Mutex<Option<PreviewRequest>>, std::sync::Condvar)> = Arc::default();
        let (tx, rx) = channel();
        let p2 = pending.clone();
        std::thread::Builder::new()
            .name("vista-previa".into())
            .spawn(move || {
                loop {
                    let req = {
                        let (lock, cv) = &*p2;
                        let mut g = lock.lock().unwrap();
                        while g.is_none() {
                            g = cv.wait(g).unwrap();
                        }
                        g.take().unwrap()
                    };
                    let t0 = std::time::Instant::now();
                    let frame = render(&req.project, req.time, &req.opts, &*frames);
                    let ms = t0.elapsed().as_secs_f32() * 1000.0;
                    if tx
                        .send(PreviewResult {
                            frame,
                            time: req.time,
                            generation: req.generation,
                            ms,
                        })
                        .is_err()
                    {
                        break;
                    }
                    ctx.request_repaint();
                }
            })
            .expect("hilo de vista previa");
        Self { pending, rx }
    }

    pub fn request(&self, r: PreviewRequest) {
        let (lock, cv) = &*self.pending;
        *lock.lock().unwrap() = Some(r);
        cv.notify_one();
    }
}

// ---------------------------------------------------------------- miniaturas

pub struct MediaVisuals {
    pub asset: Id,
    pub strip: Vec<egui::ColorImage>,
    pub strip_every: f64,
    pub waveform: Vec<f32>,
    pub waveform_per_second: usize,
}

/// Prepara tiras de miniaturas, formas de onda y audio decodificado.
pub fn load_visuals(
    asset: MediaAsset,
    audio: Arc<AudioCache>,
    tx: Sender<MediaVisuals>,
    ctx: egui::Context,
) {
    std::thread::spawn(move || {
        let count = ((asset.duration / 1.0).ceil() as usize).clamp(1, 120);
        let mut strip = Vec::new();
        if asset.kind != astrofilm_core::MediaKind::Audio
            && let Ok((w, h, frames)) = ops::filmstrip(
                &asset,
                if asset.kind == astrofilm_core::MediaKind::Image {
                    1
                } else {
                    count
                },
                54,
            )
        {
            strip = frames
                .into_iter()
                .map(|rgba| {
                    egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba)
                })
                .collect();
        }
        let per_second = 40;
        let waveform = if asset.has_audio {
            ops::waveform(&asset, &audio, per_second)
        } else {
            vec![]
        };
        let every = if strip.is_empty() {
            1.0
        } else {
            asset.duration / strip.len() as f64
        };
        let _ = tx.send(MediaVisuals {
            asset: asset.id,
            strip,
            strip_every: every,
            waveform,
            waveform_per_second: per_second,
        });
        ctx.request_repaint();
    });
}

// ---------------------------------------------------------------- tareas

/// Resultado de una tarea larga (IA, análisis, exportación…).
pub enum JobMsg {
    #[allow(dead_code)]
    Progress(f32, String),
    /// Proyecto modificado (se aplica como una sola entrada del historial).
    Project(Box<Project>, String),
    Event(astrofilm_ai::AgentEvent),
    Done(Result<String, String>),
}
