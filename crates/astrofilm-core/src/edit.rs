//! Operaciones de edición. Todas son no destructivas (los medios no se tocan) y
//! dejan la línea de tiempo ordenada y sin solapes dentro de una pista.

use crate::model::*;
use crate::param::Param;
use thiserror::Error;

/// Duración mínima de un clip (un fotograma a 120 fps).
pub const MIN_DURATION: f64 = 1.0 / 120.0;
const EPS: f64 = 1e-6;

#[derive(Debug, Error, PartialEq)]
pub enum EditError {
    #[error("no existe el clip {0}")]
    ClipNotFound(Id),
    #[error("no existe la pista {0}")]
    TrackNotFound(Id),
    #[error("no existe el medio {0}")]
    AssetNotFound(Id),
    #[error("la pista «{0}» está bloqueada")]
    Locked(String),
    #[error("{0}")]
    Invalid(String),
}

pub type EditResult<T> = Result<T, EditError>;

fn slice_param(p: &Param, from: f64, to: f64) -> Param {
    p.slice(from, to)
}

impl Project {
    fn unlocked_track_mut(&mut self, track: Id) -> EditResult<&mut Track> {
        let t = self
            .track_mut(track)
            .ok_or(EditError::TrackNotFound(track))?;
        if t.locked {
            return Err(EditError::Locked(t.name.clone()));
        }
        Ok(t)
    }

    /// Lo que queda de fuente a partir de `in_point` (las imágenes no se acaban).
    pub fn source_available(&self, clip: &Clip) -> f64 {
        match clip.source {
            ClipSource::Media { asset } => match self.asset(asset) {
                Some(a) if a.kind != MediaKind::Image => {
                    (a.duration - clip.in_point).max(0.0) / clip.speed.max(1e-6)
                }
                _ => f64::INFINITY,
            },
            _ => f64::INFINITY,
        }
    }

    /// Duración por defecto al insertar un medio.
    pub fn default_clip_duration(&self, asset: &MediaAsset) -> f64 {
        if asset.kind == MediaKind::Image {
            5.0
        } else {
            asset.duration
        }
    }

    /// Pista adecuada para un medio: vídeo/imagen → V1, audio → A1.
    pub fn track_for_asset(&self, asset: &MediaAsset) -> Option<Id> {
        match asset.kind {
            MediaKind::Video | MediaKind::Image => self.main_track(TrackKind::Video),
            // La música va a la última pista de audio ("Música").
            MediaKind::Audio => self
                .tracks
                .iter()
                .rev()
                .find(|t| t.kind == TrackKind::Audio)
                .map(|t| t.id),
        }
    }

    /// Añade un medio a la biblioteca y devuelve su id.
    pub fn add_asset(&mut self, mut asset: MediaAsset) -> Id {
        asset.id = self.alloc_id();
        let id = asset.id;
        self.media.push(asset);
        id
    }

    /// Coloca un medio al final de su pista (o de `track`).
    pub fn append_asset(&mut self, asset: Id, track: Option<Id>) -> EditResult<Id> {
        let a = self
            .asset(asset)
            .ok_or(EditError::AssetNotFound(asset))?
            .clone();
        let track = track
            .or_else(|| self.track_for_asset(&a))
            .ok_or(EditError::Invalid("no hay pista".into()))?;
        let at = self
            .track(track)
            .ok_or(EditError::TrackNotFound(track))?
            .end();
        self.place_asset(asset, track, at, false)
    }

    /// Coloca un medio en `at`. Con `ripple`, empuja lo que haya después;
    /// si no, sobrescribe ese tramo.
    pub fn place_asset(&mut self, asset: Id, track: Id, at: f64, ripple: bool) -> EditResult<Id> {
        let a = self
            .asset(asset)
            .ok_or(EditError::AssetNotFound(asset))?
            .clone();
        let dur = self.default_clip_duration(&a);
        let id = self.alloc_id();
        let clip = Clip::new(
            id,
            a.name.clone(),
            ClipSource::Media { asset },
            at.max(0.0),
            0.0,
            dur,
        );
        self.place_clip(clip, track, ripple)?;
        Ok(id)
    }

    /// Inserta un clip ya construido en una pista.
    pub fn place_clip(&mut self, clip: Clip, track: Id, ripple: bool) -> EditResult<Id> {
        let (start, dur, id) = (clip.start, clip.duration, clip.id);
        self.unlocked_track_mut(track)?;
        if ripple {
            self.split_track_at(track, start);
            self.shift_track(track, start, dur);
        } else {
            self.clear_track_range(track, start, start + dur)?;
        }
        let t = self.unlocked_track_mut(track)?;
        t.clips.push(clip);
        t.sort();
        Ok(id)
    }

    /// Añade un título.
    pub fn add_text(
        &mut self,
        text: &str,
        start: f64,
        duration: f64,
        style: TextStyle,
        track: Option<Id>,
    ) -> EditResult<Id> {
        let track = match track.or_else(|| self.main_track(TrackKind::Text)) {
            Some(t) => t,
            None => self.add_track(TrackKind::Text, "Títulos"),
        };
        let id = self.alloc_id();
        let name: String = text.chars().take(24).collect();
        let clip = Clip::new(
            id,
            name,
            ClipSource::Text {
                text: text.into(),
                style,
                words: Vec::new(),
            },
            start.max(0.0),
            0.0,
            duration.max(MIN_DURATION),
        );
        self.place_clip(clip, track, false)
    }

    /// Añade un sólido de color.
    pub fn add_color(
        &mut self,
        color: Rgba,
        start: f64,
        duration: f64,
        track: Id,
    ) -> EditResult<Id> {
        let id = self.alloc_id();
        let clip = Clip::new(
            id,
            "Color",
            ClipSource::Color { color },
            start,
            0.0,
            duration,
        );
        self.place_clip(clip, track, false)
    }

    // ------------------------------------------------------------ cortes

    /// Corta un clip en el instante `t` de la línea de tiempo. Devuelve el id de la parte derecha.
    pub fn split_clip(&mut self, clip: Id, t: f64) -> EditResult<Option<Id>> {
        let track = self
            .track_of_clip(clip)
            .ok_or(EditError::ClipNotFound(clip))?;
        let new_id = self.alloc_id();
        let tr = self.unlocked_track_mut(track)?;
        let idx = tr
            .clips
            .iter()
            .position(|c| c.id == clip)
            .ok_or(EditError::ClipNotFound(clip))?;
        let c = &tr.clips[idx];
        if t <= c.start + MIN_DURATION || t >= c.end() - MIN_DURATION {
            return Ok(None);
        }
        let local = t - c.start;
        let mut right = c.clone();
        right.id = new_id;
        right.start = t;
        right.duration = c.duration - local;
        if c.reversed {
            right.in_point = c.in_point;
        } else {
            right.in_point = c.in_point + local * c.speed;
        }
        right.fade_in = 0.0;
        right.transition_in = None;
        right.opacity = slice_param(&c.opacity, local, c.duration);
        right.volume_db = slice_param(&c.volume_db, local, c.duration);
        right.transform.x = slice_param(&c.transform.x, local, c.duration);
        right.transform.y = slice_param(&c.transform.y, local, c.duration);
        right.transform.scale = slice_param(&c.transform.scale, local, c.duration);
        right.transform.rotation = slice_param(&c.transform.rotation, local, c.duration);
        if let ClipSource::Text { words, .. } = &mut right.source {
            words.retain(|w| w.end > local);
            for w in words.iter_mut() {
                w.start = (w.start - local).max(0.0);
                w.end -= local;
            }
        }

        let left = &mut tr.clips[idx];
        if left.reversed {
            left.in_point += (left.duration - local) * left.speed;
        }
        left.duration = local;
        left.fade_out = 0.0;
        if let ClipSource::Text { words, .. } = &mut left.source {
            words.retain(|w| w.start < local);
        }
        tr.clips.insert(idx + 1, right);
        Ok(Some(new_id))
    }

    /// Corta todos los clips de una pista que contienen `t`.
    pub fn split_track_at(&mut self, track: Id, t: f64) {
        let ids: Vec<Id> = match self.track(track) {
            Some(tr) => tr
                .clips
                .iter()
                .filter(|c| c.contains(t))
                .map(|c| c.id)
                .collect(),
            None => return,
        };
        for id in ids {
            let _ = self.split_clip(id, t);
        }
    }

    /// Corta en el cabezal todas las pistas desbloqueadas. Devuelve cuántos cortes hizo.
    pub fn split_all_at(&mut self, t: f64) -> usize {
        let ids: Vec<Id> = self
            .tracks
            .iter()
            .filter(|tr| !tr.locked)
            .flat_map(|tr| tr.clips.iter().filter(|c| c.contains(t)).map(|c| c.id))
            .collect();
        ids.into_iter()
            .filter(|id| matches!(self.split_clip(*id, t), Ok(Some(_))))
            .count()
    }

    // ------------------------------------------------------------ recortes

    /// Mueve el inicio de un clip (recorta o alarga por la izquierda).
    pub fn trim_start(&mut self, clip: Id, new_start: f64) -> EditResult<()> {
        let (track, c) = self
            .clip(clip)
            .map(|(t, c)| (t.id, c.clone()))
            .ok_or(EditError::ClipNotFound(clip))?;
        let is_media = c.asset().is_some();
        let mut delta = new_start - c.start;
        // No pasar del final.
        delta = delta.min(c.duration - MIN_DURATION);
        // No antes del principio de la fuente.
        if is_media && !c.reversed {
            delta = delta.max(-c.in_point / c.speed);
        }
        // No antes de 0 ni encima del clip anterior.
        let prev_end = self
            .track(track)
            .map(|t| {
                t.clips
                    .iter()
                    .filter(|o| o.id != clip && o.end() <= c.start + EPS)
                    .map(|o| o.end())
                    .fold(0.0, f64::max)
            })
            .unwrap_or(0.0);
        delta = delta.max(prev_end - c.start);
        let src_avail = self.source_available(&c);
        self.unlocked_track_mut(track)?;
        let cm = self.clip_mut(clip).unwrap();
        if cm.reversed {
            // En inverso, alargar por la izquierda consume fuente del final.
            let max_extend = (src_avail - cm.duration).max(0.0);
            delta = delta.max(-max_extend);
        } else {
            cm.in_point += delta * cm.speed;
        }
        cm.start += delta;
        cm.duration -= delta;
        cm.opacity.shift(-delta);
        cm.volume_db.shift(-delta);
        cm.transform.x.shift(-delta);
        cm.transform.y.shift(-delta);
        cm.transform.scale.shift(-delta);
        cm.transform.rotation.shift(-delta);
        Ok(())
    }

    /// Mueve el final de un clip.
    pub fn trim_end(&mut self, clip: Id, new_end: f64) -> EditResult<()> {
        let (track, c) = self
            .clip(clip)
            .map(|(t, c)| (t.id, c.clone()))
            .ok_or(EditError::ClipNotFound(clip))?;
        let next_start = self
            .track(track)
            .map(|t| {
                t.clips
                    .iter()
                    .filter(|o| o.id != clip && o.start >= c.end() - EPS)
                    .map(|o| o.start)
                    .fold(f64::INFINITY, f64::min)
            })
            .unwrap_or(f64::INFINITY);
        let avail = if c.reversed {
            f64::INFINITY
        } else {
            self.source_available(&c)
        };
        let mut dur = (new_end - c.start).max(MIN_DURATION);
        dur = dur.min(avail).min(next_start - c.start);
        self.unlocked_track_mut(track)?;
        self.clip_mut(clip).unwrap().duration = dur.max(MIN_DURATION);
        Ok(())
    }

    /// Desliza el contenido dentro del clip sin moverlo (slip).
    pub fn slip(&mut self, clip: Id, delta_source: f64) -> EditResult<()> {
        let (track, c) = self
            .clip(clip)
            .map(|(t, c)| (t.id, c.clone()))
            .ok_or(EditError::ClipNotFound(clip))?;
        let total = match c.asset().and_then(|a| self.asset(a)) {
            Some(a) if a.kind != MediaKind::Image => a.duration,
            _ => return Ok(()),
        };
        let max_in = (total - c.duration * c.speed).max(0.0);
        self.unlocked_track_mut(track)?;
        let cm = self.clip_mut(clip).unwrap();
        cm.in_point = (cm.in_point + delta_source).clamp(0.0, max_in);
        Ok(())
    }

    // ------------------------------------------------------------ borrar y mover

    /// Borra un clip. Con `ripple`, cierra el hueco en su pista.
    pub fn delete_clip(&mut self, clip: Id, ripple: bool) -> EditResult<()> {
        let (track, c) = self
            .clip(clip)
            .map(|(t, c)| (t.id, c.clone()))
            .ok_or(EditError::ClipNotFound(clip))?;
        let tr = self.unlocked_track_mut(track)?;
        tr.clips.retain(|x| x.id != clip);
        if ripple {
            self.shift_track(track, c.end() - EPS, -c.duration);
        }
        Ok(())
    }

    /// Vacía `[a, b)` en una pista, recortando o partiendo lo que solape.
    pub fn clear_track_range(&mut self, track: Id, a: f64, b: f64) -> EditResult<()> {
        if b <= a {
            return Ok(());
        }
        self.unlocked_track_mut(track)?;
        self.split_track_at(track, a);
        self.split_track_at(track, b);
        let tr = self.track_mut(track).unwrap();
        tr.clips
            .retain(|c| !(c.start >= a - EPS && c.end() <= b + EPS));
        Ok(())
    }

    /// Desplaza en una pista todos los clips que empiezan en `from` o después.
    pub fn shift_track(&mut self, track: Id, from: f64, delta: f64) {
        if let Some(tr) = self.track_mut(track) {
            for c in tr.clips.iter_mut().filter(|c| c.start >= from - EPS) {
                c.start = (c.start + delta).max(0.0);
            }
            tr.sort();
        }
    }

    /// Borra un tramo de tiempo en todas las pistas desbloqueadas. Con `ripple`,
    /// todo lo posterior se adelanta (y los marcadores también).
    pub fn delete_range(&mut self, a: f64, b: f64, ripple: bool) -> EditResult<()> {
        let tracks: Vec<Id> = self
            .tracks
            .iter()
            .filter(|t| !t.locked)
            .map(|t| t.id)
            .collect();
        self.delete_range_on(&tracks, a, b, ripple)
    }

    /// Como `delete_range`, pero solo en las pistas indicadas.
    pub fn delete_range_on(
        &mut self,
        tracks: &[Id],
        a: f64,
        b: f64,
        ripple: bool,
    ) -> EditResult<()> {
        if b - a < MIN_DURATION {
            return Ok(());
        }
        let tracks: Vec<Id> = tracks
            .iter()
            .copied()
            .filter(|t| self.track(*t).is_some_and(|t| !t.locked))
            .collect();
        for t in &tracks {
            self.clear_track_range(*t, a, b)?;
        }
        if ripple {
            let d = b - a;
            for t in &tracks {
                self.shift_track(*t, b, -d);
            }
            self.markers.retain(|m| m.time < a || m.time >= b);
            for m in self.markers.iter_mut().filter(|m| m.time >= b) {
                m.time -= d;
            }
        }
        Ok(())
    }

    /// Borra varios tramos (de atrás hacia delante, para que los tiempos sigan valiendo).
    pub fn delete_ranges(&mut self, ranges: &[(f64, f64)], ripple: bool) -> EditResult<usize> {
        let tracks: Vec<Id> = self.tracks.iter().map(|t| t.id).collect();
        self.delete_ranges_on(&tracks, ranges, ripple)
    }

    pub fn delete_ranges_on(
        &mut self,
        tracks: &[Id],
        ranges: &[(f64, f64)],
        ripple: bool,
    ) -> EditResult<usize> {
        let mut r: Vec<(f64, f64)> = ranges.iter().copied().filter(|(a, b)| b > a).collect();
        r.sort_by(|x, y| y.0.total_cmp(&x.0));
        for (a, b) in &r {
            self.delete_range_on(tracks, *a, *b, ripple)?;
        }
        Ok(r.len())
    }

    /// Pistas de música: de audio, con solo medios de audio. Los recortes
    /// automáticos (silencios) las respetan para no trocear la canción.
    pub fn music_tracks(&self) -> Vec<Id> {
        self.tracks
            .iter()
            .filter(|t| {
                t.kind == TrackKind::Audio
                    && !t.clips.is_empty()
                    && t.clips.iter().all(|c| {
                        c.asset()
                            .and_then(|a| self.asset(a))
                            .is_some_and(|a| a.kind == MediaKind::Audio)
                    })
            })
            .map(|t| t.id)
            .collect()
    }

    /// Mueve un clip (sobrescribiendo donde caiga). `track` opcional para cambiar de pista.
    pub fn move_clip(&mut self, clip: Id, new_start: f64, track: Option<Id>) -> EditResult<()> {
        let (from, mut c) = self
            .clip(clip)
            .map(|(t, c)| (t.id, c.clone()))
            .ok_or(EditError::ClipNotFound(clip))?;
        let to = track.unwrap_or(from);
        let dest_kind = self.track(to).ok_or(EditError::TrackNotFound(to))?.kind;
        let ok = match (&c.source, dest_kind) {
            (ClipSource::Media { asset }, k) => match self.asset(*asset).map(|a| a.kind) {
                Some(MediaKind::Audio) => k == TrackKind::Audio,
                _ => k == TrackKind::Video,
            },
            (ClipSource::Text { .. }, k) => k != TrackKind::Audio,
            (_, k) => k == TrackKind::Video,
        };
        if !ok {
            return Err(EditError::Invalid(
                "ese clip no puede ir en esa pista".into(),
            ));
        }
        self.unlocked_track_mut(from)?;
        self.track_mut(from).unwrap().clips.retain(|x| x.id != clip);
        c.start = new_start.max(0.0);
        self.place_clip(c, to, false)?;
        Ok(())
    }

    /// Cierra todos los huecos de una pista.
    pub fn close_gaps(&mut self, track: Id) -> EditResult<usize> {
        let tr = self.unlocked_track_mut(track)?;
        tr.sort();
        let mut t = 0.0;
        let mut n = 0;
        for c in tr.clips.iter_mut() {
            if c.start > t + EPS {
                n += 1;
            }
            c.start = t;
            t = c.end();
        }
        Ok(n)
    }

    /// Cambia la velocidad conservando el mismo tramo de fuente (la duración cambia).
    pub fn set_speed(&mut self, clip: Id, speed: f64) -> EditResult<()> {
        if !(0.05..=20.0).contains(&speed) {
            return Err(EditError::Invalid(
                "la velocidad debe estar entre 0.05× y 20×".into(),
            ));
        }
        let (track, c) = self
            .clip(clip)
            .map(|(t, c)| (t.id, c.clone()))
            .ok_or(EditError::ClipNotFound(clip))?;
        self.unlocked_track_mut(track)?;
        let new_dur = c.duration * c.speed / speed;
        let delta = new_dur - c.duration;
        {
            let cm = self.clip_mut(clip).unwrap();
            cm.speed = speed;
            cm.duration = new_dur;
        }
        // Mantener la pista sin solapes: lo que venga después se desplaza.
        self.shift_track(track, c.end() - EPS, delta);
        // El propio clip no debe moverse.
        if let Some(cm) = self.clip_mut(clip) {
            cm.start = c.start;
        }
        self.track_mut(track).unwrap().sort();
        Ok(())
    }

    /// Duplica un clip justo detrás de sí mismo (sobrescribiendo).
    pub fn duplicate_clip(&mut self, clip: Id) -> EditResult<Id> {
        let (track, mut c) = self
            .clip(clip)
            .map(|(t, c)| (t.id, c.clone()))
            .ok_or(EditError::ClipNotFound(clip))?;
        c.id = self.alloc_id();
        c.start += c.duration;
        self.place_clip(c, track, true)
    }

    /// Pone una transición de entrada al clip (necesita un clip justo antes para mezclar).
    pub fn set_transition(
        &mut self,
        clip: Id,
        kind: TransitionKind,
        duration: f64,
    ) -> EditResult<()> {
        let c = self.clip_mut(clip).ok_or(EditError::ClipNotFound(clip))?;
        let duration = duration.clamp(MIN_DURATION, c.duration / 2.0);
        c.transition_in = Some(Transition { kind, duration });
        Ok(())
    }

    /// Clip anterior en la misma pista que termina justo donde empieza `clip`.
    pub fn previous_adjacent(&self, clip: Id) -> Option<&Clip> {
        let (t, c) = self.clip(clip)?;
        t.clips
            .iter()
            .find(|o| o.id != clip && (o.end() - c.start).abs() < 1e-3)
    }

    /// Instantes de corte de todas las pistas (para imantar).
    pub fn edit_points(&self) -> Vec<f64> {
        let mut v: Vec<f64> = self
            .all_clips()
            .flat_map(|(_, c)| [c.start, c.end()])
            .collect();
        v.extend(self.markers.iter().map(|m| m.time));
        v.sort_by(f64::total_cmp);
        v.dedup_by(|a, b| (*a - *b).abs() < 1e-4);
        v
    }

    /// Ajusta `t` al punto de edición más cercano si está a menos de `tol`.
    pub fn snap(&self, t: f64, tol: f64, ignore_clip: Option<Id>) -> f64 {
        let mut best = t;
        let mut dist = tol;
        let mut consider = |p: f64| {
            if (p - t).abs() < dist {
                dist = (p - t).abs();
                best = p;
            }
        };
        consider(0.0);
        for (_, c) in self.all_clips().filter(|(_, c)| Some(c.id) != ignore_clip) {
            consider(c.start);
            consider(c.end());
        }
        for m in &self.markers {
            consider(m.time);
        }
        best
    }

    /// Aplica un "look" a uno o a todos los clips visuales.
    pub fn apply_grade<F: FnMut(&mut Grade)>(
        &mut self,
        clip: Option<Id>,
        mut f: F,
    ) -> EditResult<usize> {
        let mut n = 0;
        for tr in self
            .tracks
            .iter_mut()
            .filter(|t| t.kind == TrackKind::Video && !t.locked)
        {
            for c in tr.clips.iter_mut() {
                if clip.is_none_or(|id| id == c.id) && !matches!(c.source, ClipSource::Text { .. })
                {
                    f(c.grade_mut());
                    n += 1;
                }
            }
        }
        if n == 0
            && let Some(id) = clip
        {
            return Err(EditError::ClipNotFound(id));
        }
        Ok(n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asset(p: &mut Project, dur: f64, kind: MediaKind) -> Id {
        p.add_asset(MediaAsset {
            id: 0,
            name: "a".into(),
            path: "a.mp4".into(),
            kind,
            duration: dur,
            width: 1920,
            height: 1080,
            fps: 30.0,
            has_audio: true,
            proxy: None,
            beats: vec![],
            bpm: None,
            saliency: vec![],
            words: vec![],
        })
    }

    fn v1(p: &Project) -> Id {
        p.main_track(TrackKind::Video).unwrap()
    }

    fn no_overlaps(p: &Project) {
        for t in &p.tracks {
            for w in t.clips.windows(2) {
                assert!(
                    w[0].end() <= w[1].start + 1e-6,
                    "solape en {}: {:?} / {:?}",
                    t.name,
                    w[0].id,
                    w[1].id
                );
            }
        }
    }

    #[test]
    fn append_and_split() {
        let mut p = Project::new("t");
        let a = asset(&mut p, 10.0, MediaKind::Video);
        let c1 = p.append_asset(a, None).unwrap();
        let c2 = p.append_asset(a, None).unwrap();
        assert_eq!(p.clip(c2).unwrap().1.start, 10.0);
        let right = p.split_clip(c1, 4.0).unwrap().unwrap();
        let (_, r) = p.clip(right).unwrap();
        assert_eq!(r.start, 4.0);
        assert_eq!(r.in_point, 4.0);
        assert_eq!(r.duration, 6.0);
        assert_eq!(p.clip(c1).unwrap().1.duration, 4.0);
        no_overlaps(&p);
    }

    #[test]
    fn ripple_delete_range() {
        let mut p = Project::new("t");
        let a = asset(&mut p, 10.0, MediaKind::Video);
        p.append_asset(a, None).unwrap();
        p.append_asset(a, None).unwrap();
        p.add_marker(15.0, "m", MarkerKind::Note);
        p.delete_range(2.0, 4.0, true).unwrap();
        assert!((p.duration() - 18.0).abs() < 1e-9);
        assert!((p.markers[0].time - 13.0).abs() < 1e-9);
        let t = p.track(v1(&p)).unwrap();
        assert_eq!(t.clips.len(), 3);
        assert_eq!(t.clips[1].in_point, 4.0);
        assert_eq!(t.clips[1].start, 2.0);
        no_overlaps(&p);
    }

    #[test]
    fn delete_many_ranges() {
        let mut p = Project::new("t");
        let a = asset(&mut p, 30.0, MediaKind::Video);
        p.append_asset(a, None).unwrap();
        p.delete_ranges(&[(1.0, 2.0), (10.0, 12.0), (20.0, 25.0)], true)
            .unwrap();
        assert!((p.duration() - 22.0).abs() < 1e-9);
        no_overlaps(&p);
    }

    #[test]
    fn trims_are_clamped() {
        let mut p = Project::new("t");
        let a = asset(&mut p, 10.0, MediaKind::Video);
        let c = p.append_asset(a, None).unwrap();
        p.trim_end(c, 50.0).unwrap();
        assert_eq!(p.clip(c).unwrap().1.duration, 10.0);
        p.trim_start(c, 3.0).unwrap();
        let (_, cl) = p.clip(c).unwrap();
        assert_eq!((cl.start, cl.in_point, cl.duration), (3.0, 3.0, 7.0));
        p.trim_start(c, -5.0).unwrap();
        let (_, cl) = p.clip(c).unwrap();
        assert_eq!((cl.start, cl.in_point), (0.0, 0.0));
    }

    #[test]
    fn move_overwrites() {
        let mut p = Project::new("t");
        let a = asset(&mut p, 10.0, MediaKind::Video);
        let c1 = p.append_asset(a, None).unwrap();
        let c2 = p.append_asset(a, None).unwrap();
        p.move_clip(c2, 5.0, None).unwrap();
        assert_eq!(p.clip(c1).unwrap().1.duration, 5.0);
        no_overlaps(&p);
        let audio = p.main_track(TrackKind::Audio).unwrap();
        assert!(p.move_clip(c2, 0.0, Some(audio)).is_err());
    }

    #[test]
    fn speed_changes_duration_and_pushes() {
        let mut p = Project::new("t");
        let a = asset(&mut p, 10.0, MediaKind::Video);
        let c1 = p.append_asset(a, None).unwrap();
        let c2 = p.append_asset(a, None).unwrap();
        p.set_speed(c1, 0.5).unwrap();
        assert_eq!(p.clip(c1).unwrap().1.duration, 20.0);
        assert_eq!(p.clip(c2).unwrap().1.start, 20.0);
        no_overlaps(&p);
    }

    #[test]
    fn insert_ripple_pushes_everything() {
        let mut p = Project::new("t");
        let a = asset(&mut p, 10.0, MediaKind::Video);
        p.append_asset(a, None).unwrap();
        let t = v1(&p);
        p.place_asset(a, t, 5.0, true).unwrap();
        assert!((p.duration() - 20.0).abs() < 1e-9);
        no_overlaps(&p);
    }

    #[test]
    fn locked_tracks_are_respected() {
        let mut p = Project::new("t");
        let a = asset(&mut p, 10.0, MediaKind::Video);
        let c = p.append_asset(a, None).unwrap();
        let t = v1(&p);
        p.track_mut(t).unwrap().locked = true;
        assert!(matches!(p.delete_clip(c, false), Err(EditError::Locked(_))));
        assert_eq!(p.split_all_at(5.0), 0);
    }

    #[test]
    fn close_gaps_works() {
        let mut p = Project::new("t");
        let a = asset(&mut p, 10.0, MediaKind::Video);
        let t = v1(&p);
        p.place_asset(a, t, 3.0, false).unwrap();
        p.place_asset(a, t, 20.0, false).unwrap();
        assert_eq!(p.close_gaps(t).unwrap(), 2);
        assert_eq!(p.duration(), 20.0);
    }

    #[test]
    fn snapping_prefers_nearest() {
        let mut p = Project::new("t");
        let a = asset(&mut p, 10.0, MediaKind::Video);
        p.append_asset(a, None).unwrap();
        assert_eq!(p.snap(9.9, 0.2, None), 10.0);
        assert_eq!(p.snap(5.0, 0.2, None), 5.0);
    }
}
