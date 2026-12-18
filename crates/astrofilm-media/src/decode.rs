//! Decodificación con FFmpeg en flujo continuo y cachés de fotogramas y audio.

use crate::ffmpeg;
use anyhow::{Result, bail};
use astrofilm_core::{Id, MediaAsset, MediaKind};
use astrofilm_render::{AudioSource, Frame, FrameSource, Pcm};
use std::collections::{HashMap, VecDeque};
use std::io::Read;
use std::path::Path;
use std::process::{Child, ChildStdout, Stdio};
use std::sync::{Arc, Mutex};

/// Tamaño par que cabe en `max_w`×`max_h` respetando el aspecto (sin ampliar).
pub fn fit_size(w: u32, h: u32, max_w: u32, max_h: u32) -> (u32, u32) {
    if w == 0 || h == 0 {
        return (max_w.max(2) & !1, max_h.max(2) & !1);
    }
    let s = (max_w as f64 / w as f64)
        .min(max_h as f64 / h as f64)
        .min(1.0);
    let nw = ((w as f64 * s).round() as u32).max(2) & !1;
    let nh = ((h as f64 * s).round() as u32).max(2) & !1;
    (nw, nh)
}

/// Un proceso de FFmpeg que entrega fotogramas RGBA consecutivos desde `start`.
pub struct FrameStream {
    child: Child,
    out: ChildStdout,
    pub width: u32,
    pub height: u32,
    pub fps: f64,
    pub start: f64,
    /// Índice del siguiente fotograma a leer.
    pub next: u64,
    pub last: Option<Arc<Frame>>,
    pub ended: bool,
}

impl FrameStream {
    pub fn open(path: &Path, start: f64, fps: f64, w: u32, h: u32) -> Result<Self> {
        let mut c = ffmpeg::cmd();
        c.arg("-ss").arg(format!("{:.4}", start.max(0.0)));
        c.arg("-i").arg(path);
        c.args(["-an", "-sn", "-vf"]);
        c.arg(format!(
            "fps={fps:.6},scale={w}:{h}:flags=bicubic,format=rgba"
        ));
        c.args(["-f", "rawvideo", "-pix_fmt", "rgba", "-"]);
        c.stdout(Stdio::piped()).stderr(Stdio::null());
        let mut child = c.spawn()?;
        let out = child.stdout.take().unwrap();
        Ok(Self {
            child,
            out,
            width: w,
            height: h,
            fps,
            start,
            next: 0,
            last: None,
            ended: false,
        })
    }

    pub fn next_time(&self) -> f64 {
        self.start + self.next as f64 / self.fps
    }

    /// Lee el siguiente fotograma.
    pub fn read(&mut self) -> Option<Arc<Frame>> {
        if self.ended {
            return None;
        }
        let mut buf = vec![0u8; (self.width * self.height * 4) as usize];
        if self.out.read_exact(&mut buf).is_err() {
            self.ended = true;
            return None;
        }
        self.next += 1;
        let f = Arc::new(Frame::from_rgba8(self.width, self.height, &buf));
        self.last = Some(f.clone());
        Some(f)
    }

    /// Avanza hasta el fotograma que corresponde a `t`.
    pub fn seek_forward(&mut self, t: f64) -> Option<Arc<Frame>> {
        let target = ((t - self.start) * self.fps + 1e-3).floor().max(0.0) as u64;
        while self.next <= target {
            if self.read().is_none() {
                break;
            }
        }
        self.last.clone()
    }
}

impl Drop for FrameStream {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Decodifica un solo fotograma (lento: para miniaturas sueltas).
pub fn decode_frame(path: &Path, t: f64, w: u32, h: u32) -> Result<Frame> {
    let out = ffmpeg::cmd()
        .arg("-ss")
        .arg(format!("{:.4}", t.max(0.0)))
        .arg("-i")
        .arg(path)
        .args(["-frames:v", "1", "-an", "-vf"])
        .arg(format!("scale={w}:{h},format=rgba"))
        .args(["-f", "rawvideo", "-pix_fmt", "rgba", "-"])
        .stderr(Stdio::null())
        .output()?;
    let need = (w * h * 4) as usize;
    if out.stdout.len() < need {
        bail!("no se pudo decodificar el fotograma en {t:.2}s");
    }
    Ok(Frame::from_rgba8(w, h, &out.stdout[..need]))
}

/// Muestras periódicas en tamaño reducido (gris o RGB) para el análisis.
pub fn sample_frames(path: &Path, every: f64, w: u32, h: u32, gray: bool) -> Result<Vec<Vec<u8>>> {
    let fmt = if gray { "gray" } else { "rgb24" };
    let out = ffmpeg::cmd()
        .arg("-i")
        .arg(path)
        .args(["-an", "-vf"])
        .arg(format!("fps=1/{every:.4},scale={w}:{h},format={fmt}"))
        .args(["-f", "rawvideo", "-pix_fmt", fmt, "-"])
        .stderr(Stdio::null())
        .output()?;
    let n = (w * h * if gray { 1 } else { 3 }) as usize;
    Ok(out.stdout.chunks_exact(n).map(|c| c.to_vec()).collect())
}

/// Audio completo como estéreo f32 a `rate` Hz.
pub fn decode_audio(path: &Path, rate: u32) -> Result<Pcm> {
    let out = ffmpeg::cmd()
        .arg("-i")
        .arg(path)
        .args(["-vn", "-sn", "-ac", "2", "-ar"])
        .arg(rate.to_string())
        .args(["-f", "f32le", "-"])
        .stderr(Stdio::null())
        .output()?;
    if !out.status.success() && out.stdout.is_empty() {
        bail!("no se pudo decodificar el audio de «{}»", path.display());
    }
    let samples = out
        .stdout
        .chunks_exact(4)
        .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        .collect();
    Ok(Pcm { rate, samples })
}

// ---------------------------------------------------------------- cachés

struct Lru {
    map: HashMap<(Id, i64, u32, u32), Arc<Frame>>,
    order: VecDeque<(Id, i64, u32, u32)>,
    bytes: usize,
    budget: usize,
}

impl Lru {
    fn get(&mut self, k: &(Id, i64, u32, u32)) -> Option<Arc<Frame>> {
        self.map.get(k).cloned()
    }
    fn put(&mut self, k: (Id, i64, u32, u32), f: Arc<Frame>) {
        let sz = f.data.len() * 16;
        if self.map.insert(k, f).is_none() {
            self.order.push_back(k);
            self.bytes += sz;
        }
        while self.bytes > self.budget {
            let Some(old) = self.order.pop_front() else {
                break;
            };
            if let Some(f) = self.map.remove(&old) {
                self.bytes -= f.data.len() * 16;
            }
        }
    }
}

/// Caché de fotogramas con un flujo de FFmpeg por medio y tamaño: la
/// reproducción y la exportación leen en secuencia (rápido) y los saltos
/// reabren el flujo.
pub struct MediaCache {
    lru: Mutex<Lru>,
    streams: Mutex<HashMap<(Id, u32, u32), Arc<Mutex<FrameStream>>>>,
    stills: Mutex<HashMap<(Id, u32, u32), Arc<Frame>>>,
    /// Usar proxies si existen.
    pub use_proxies: std::sync::atomic::AtomicBool,
}

impl Default for MediaCache {
    fn default() -> Self {
        Self::new(384 * 1024 * 1024)
    }
}

impl MediaCache {
    pub fn new(budget_bytes: usize) -> Self {
        Self {
            lru: Mutex::new(Lru {
                map: HashMap::new(),
                order: VecDeque::new(),
                bytes: 0,
                budget: budget_bytes,
            }),
            streams: Mutex::new(HashMap::new()),
            stills: Mutex::new(HashMap::new()),
            use_proxies: std::sync::atomic::AtomicBool::new(false),
        }
    }

    /// Cierra los flujos (al cambiar de proyecto, por ejemplo).
    pub fn reset(&self) {
        self.streams.lock().unwrap().clear();
        self.stills.lock().unwrap().clear();
        let mut l = self.lru.lock().unwrap();
        l.map.clear();
        l.order.clear();
        l.bytes = 0;
    }
}

impl FrameSource for MediaCache {
    fn frame(&self, a: &MediaAsset, t: f64, max_w: u32, max_h: u32) -> Option<Arc<Frame>> {
        let (w, h) = fit_size(a.width, a.height, max_w, max_h);
        let use_proxy = self.use_proxies.load(std::sync::atomic::Ordering::Relaxed);
        let path = match (&a.proxy, use_proxy) {
            (Some(p), true) if p.is_file() => p.clone(),
            _ => a.path.clone(),
        };
        if a.kind == MediaKind::Image {
            let key = (a.id, w, h);
            if let Some(f) = self.stills.lock().unwrap().get(&key) {
                return Some(f.clone());
            }
            let f = Arc::new(decode_frame(&path, 0.0, w, h).ok()?);
            self.stills.lock().unwrap().insert(key, f.clone());
            return Some(f);
        }
        let fps = if a.fps > 0.0 { a.fps } else { 30.0 };
        let idx = (t * fps + 1e-3).floor() as i64;
        let key = (a.id, idx, w, h);
        if let Some(f) = self.lru.lock().unwrap().get(&key) {
            return Some(f);
        }
        let sk = (a.id, w, h);
        let stream = {
            let mut streams = self.streams.lock().unwrap();
            let reuse = streams.get(&sk).and_then(|s| {
                let g = s.lock().ok()?;
                let nt = g.next_time();
                // Reutilizar si vamos hacia delante y no muy lejos.
                (!g.ended && t >= nt - 1.5 / fps && t < nt + 2.0).then(|| s.clone())
            });
            match reuse {
                Some(s) => s,
                None => {
                    let start = idx as f64 / fps;
                    let s = Arc::new(Mutex::new(FrameStream::open(&path, start, fps, w, h).ok()?));
                    streams.insert(sk, s.clone());
                    s
                }
            }
        };
        let f = {
            let mut g = stream.lock().unwrap();
            let f = g.seek_forward(t)?;
            // Guardar también el índice exacto que se pidió.
            f
        };
        self.lru.lock().unwrap().put(key, f.clone());
        Some(f)
    }
}

/// Caché de audio decodificado por medio.
pub struct AudioCache {
    pub rate: u32,
    map: Mutex<HashMap<Id, Option<Arc<Pcm>>>>,
}

impl AudioCache {
    pub fn new(rate: u32) -> Self {
        Self {
            rate,
            map: Mutex::new(HashMap::new()),
        }
    }

    /// Decodifica de antemano (en otro hilo, por ejemplo).
    pub fn preload(&self, a: &MediaAsset) {
        let _ = self.pcm(a);
    }

    pub fn forget(&self, id: Id) {
        self.map.lock().unwrap().remove(&id);
    }

    /// Audio ya decodificado, sin bloquear ni decodificar (para el hilo de audio).
    pub fn loaded(&self, id: Id) -> Option<Arc<Pcm>> {
        self.map.try_lock().ok()?.get(&id).cloned().flatten()
    }
}

/// Fuente de audio que solo usa lo ya decodificado: segura en tiempo real.
pub struct LoadedOnly<'a>(pub &'a AudioCache);

impl AudioSource for LoadedOnly<'_> {
    fn pcm(&self, a: &MediaAsset) -> Option<Arc<Pcm>> {
        self.0.loaded(a.id)
    }
}

impl AudioSource for AudioCache {
    fn pcm(&self, a: &MediaAsset) -> Option<Arc<Pcm>> {
        if let Some(p) = self.map.lock().unwrap().get(&a.id) {
            return p.clone();
        }
        if !a.has_audio {
            self.map.lock().unwrap().insert(a.id, None);
            return None;
        }
        let p = decode_audio(&a.path, self.rate).ok().map(Arc::new);
        self.map.lock().unwrap().insert(a.id, p.clone());
        p
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn fits() {
        assert_eq!(super::fit_size(1920, 1080, 960, 960), (960, 540));
        assert_eq!(super::fit_size(640, 360, 1920, 1080), (640, 360));
        assert_eq!(super::fit_size(1080, 1920, 540, 540), (304, 540));
    }
}
