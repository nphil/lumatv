//! The pop-up of Home drawn ([`super::popup`]'s spec and layout): a pane of sheet glass over a scrim, the rows on it, and the control in front
//! raised on a lit glass pad that glides to the next one.
//!
//! One picture (`art`) carries every painted part (tracks, swatches, the ring, the header's tile and switch, the chart's cursor), one block of
//! words every line, and the glass sliders are the kit's `Segmented`. The chart's own picture is painted when its readings change, not when
//! the cursor moves. A change of the spec's shape (rows come or go) is a new surface; a change of values repaints the picture and the words.

use super::onhome::chart::{self, Colours, Plot};
use super::onhome::colour::hsv_to_rgb;
use super::onhome::{card, paint};
use super::popup::{self, Layout, LIST_WINDOW, Row, Spec, State, Swatch, Vis};
use super::widgets::{Canvas, Words};
use crate::kit::Kit;
use crate::kit::button::{danger_ink, faded};
use crate::kit::motion::Beat;
use crate::kit::pane::{PaneKind, glass_of};
use crate::kit::picture::{Fit, Picture};
use crate::kit::segmented::{self, Label, Segmented};
use crate::kit::text::role_style;
use compositor_protocol::{Ease, Props, Rect, Rgba};
use lumatv_tokens::{Radius, TypeRole};
use ui::components::{Align, Style, plate};
use ui::geometry::Frame;
use ui::lucent::palette::PaletteRole;
use ui::scene::{GlassLayer, ImageLayer, ShapeLayer};
use ui::text::Weight;

/// How a line is inked.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Ink {
    Main,
    Quiet,
    OnAccent,
    Danger,
}

/// One line of words: where, in what type, what it says.
#[derive(Clone, Debug)]
struct Said {
    at: Frame,
    role: TypeRole,
    weight: Option<Weight>,
    align: Align,
    ink: Ink,
    text: String,
    /// How much of the ink shows: less in a band that fades.
    alpha: f32,
}

fn said(at: Frame, role: TypeRole, weight: Option<Weight>, align: Align, ink: Ink, text: &str) -> Said {
    Said { at, role, weight, align, ink, text: text.to_owned(), alpha: 1.0 }
}

/// Every line the spec says, in the order the surface's block keeps them (the shape fixes the count).
fn lines_of(m: &super::onhome::layout::Metrics, spec: &Spec, lay: &Layout) -> Vec<Said> {
    let pane = lay.pane;
    let rel = |f: Frame| Frame::new(f.x - pane.x, f.y - pane.y, f.w, f.h);
    let line = spec.notice.clone().unwrap_or_else(|| spec.head.line.clone());
    let mut out = vec![
        said(rel(lay.name), TypeRole::Label, Some(Weight::SemiBold), Align::Left, Ink::Main, &spec.head.name),
        said(rel(lay.line), TypeRole::Caption, None, Align::Left, if spec.notice.is_some() { Ink::Main } else { Ink::Quiet }, &line),
    ];
    let cap = |f: Frame, text: &str, align: Align| said(rel(f), TypeRole::Caption, None, align, Ink::Quiet, text);
    let big_role = if m.scale <= 1.25 { TypeRole::Title } else { TypeRole::Body };
    for (row, at) in spec.rows.iter().zip(&lay.rows) {
        if at.vis == Vis::Hidden {
            continue;
        }
        let from = out.len();
        let ex = &at.extra;
        match row {
            Row::Power { .. } | Row::Ring { .. } | Row::Preview => {}
            Row::Slider { title, text, share, stops, .. } => {
                out.push(cap(ex[0], title, Align::Left));
                let on_fill = stops.is_none() && share.is_some_and(|s| s > 0.9);
                out.push(said(rel(ex[1]), TypeRole::Label, Some(Weight::SemiBold), Align::Right, if on_fill { Ink::OnAccent } else { Ink::Main }, text));
            }
            Row::Swatches { title, name, .. } => {
                out.push(said(rel(ex[0]), TypeRole::Caption, None, Align::Right, Ink::Quiet, name));
                out.push(cap(ex[1], title, Align::Left));
            }
            Row::Segments { title, .. } => out.push(cap(ex[0], title, Align::Left)),
            Row::Thumbs { title, labels, chosen, .. } => {
                out.push(cap(ex[0], title, Align::Left));
                for (k, name) in labels.iter().enumerate() {
                    out.push(said(rel(ex[1 + labels.len() + k]), TypeRole::Caption, None, Align::Centre, if *chosen == Some(k) { Ink::Main } else { Ink::Quiet }, name));
                }
            }
            Row::Stepper { title, text, under, .. } => {
                out.push(cap(ex[0], title, Align::Left));
                out.push(said(rel(ex[1]), big_role, Some(Weight::SemiBold), Align::Centre, Ink::Main, text));
                out.push(cap(ex[2], under, Align::Centre));
            }
            Row::Action { label, danger, .. } => {
                let f = at.parts[0];
                out.push(said(rel(Frame::new(f.x, f.y + ((f.h - m.label) / 2.0).round(), f.w, m.label)), TypeRole::Label, Some(Weight::SemiBold), Align::Centre, if *danger { Ink::Danger } else { Ink::Main }, label));
            }
            Row::Bar { buttons, choice, .. } => {
                for (b, f) in buttons.iter().zip(&at.parts).filter(|(b, _)| !b.label.is_empty()) {
                    out.push(said(rel(Frame::new(f.x, f.bottom() - m.caption - (f.h * 0.14).round(), f.w, m.caption)), TypeRole::Caption, None, Align::Centre, Ink::Main, &b.label));
                }
                if let (Some(c), Some(f)) = (choice, ex.first())
                    && !popup::shown(m, &c.title).is_empty()
                {
                    out.push(cap(*f, &c.title, Align::Left));
                }
            }
            Row::Reading { big, small } => {
                out.push(said(rel(ex[0]), big_role, Some(Weight::SemiBold), Align::Left, Ink::Main, big));
                out.push(cap(ex[1], small, Align::Right));
            }
            Row::Facts(cells) => {
                for ((label, value), f) in cells.iter().zip(&at.parts) {
                    out.push(cap(Frame::new(f.x, f.y, f.w, m.caption), label, Align::Left));
                    out.push(said(rel(Frame::new(f.x, f.y + m.caption + 2.0, f.w, m.label)), TypeRole::Label, Some(Weight::SemiBold), Align::Left, Ink::Main, value));
                }
            }
            Row::Note(text) => out.push(said(rel(Frame::new(at.frame.x, at.frame.y, at.frame.w, m.label)), TypeRole::Label, None, Align::Left, Ink::Quiet, text)),
            Row::Chart(c) => {
                let plot = at.parts[0];
                let inset = 10.0;
                // a label that would sit on the one before it is left out: a short plot at a large text setting has room for fewer
                let mut last_y = f32::NEG_INFINITY;
                for (t, text) in c.axis.ticks.iter().zip(&c.y_labels) {
                    let y = plot.y + inset + c.axis.row(*t, plot.h - 1.0 - 2.0 * inset);
                    let y = (y.round() - (m.caption / 2.0).floor()).min(plot.bottom() - m.caption + 2.0).max(plot.y - 2.0);
                    if (y - last_y).abs() < m.caption + 2.0 {
                        continue;
                    }
                    last_y = y;
                    out.push(said(rel(Frame::new(ex[0].x, y, ex[0].w, m.caption)), TypeRole::Caption, None, Align::Right, Ink::Quiet, text));
                }
                let span = (c.to - c.from).max(1.0);
                let mut free = f32::NEG_INFINITY;
                for (t, text) in &c.x_labels {
                    let x = plot.x + inset + ((t - c.from) / span) as f32 * (plot.w - 1.0 - 2.0 * inset);
                    let w = (m.caption * 4.4).round();
                    let x = (x - w / 2.0).round().min(plot.right() - w + 8.0).max(pane.x + 8.0);
                    if x < free {
                        continue;
                    }
                    free = x + w + 4.0;
                    out.push(said(rel(Frame::new(x, ex[1].y, w, m.caption)), TypeRole::Caption, None, Align::Centre, Ink::Quiet, text));
                }
            }
            Row::Timeline(t) => {
                let dot = (m.caption * 0.55).round();
                let mut x = at.frame.x + dot + 8.0;
                for word in [&t.legend.0, &t.legend.1] {
                    let w = (m.caption * 0.6 * word.chars().count() as f32).ceil() + 8.0;
                    out.push(cap(Frame::new(x, ex[0].y, w, m.caption), word, Align::Left));
                    x += w + dot + 8.0 + 24.0;
                }
                let bar = at.parts[0];
                let span = (t.to - t.from).max(1.0);
                for (at_t, text) in &t.x_labels {
                    let w = (m.caption * 4.4).round();
                    let x = (bar.x + ((at_t - t.from) / span) as f32 * (bar.w - 1.0) - w / 2.0).round().min(bar.right() - w + 8.0).max(pane.x + 8.0);
                    out.push(said(rel(Frame::new(x, ex[1].y, w, m.caption)), TypeRole::Caption, None, Align::Centre, Ink::Quiet, text));
                }
            }
            Row::List { items, .. } => {
                for (k, f) in at.parts.iter().enumerate().take(LIST_WINDOW.min(items.len())) {
                    let (a, b) = items.get(k).cloned().unwrap_or_default();
                    out.push(said(rel(Frame::new(f.x + 16.0, f.y + ((f.h - m.label) / 2.0).round(), f.w * 0.6, m.label)), TypeRole::Label, None, Align::Left, Ink::Main, &a));
                    out.push(said(rel(Frame::new(f.x + f.w * 0.6 + 16.0, f.y + ((f.h - m.caption) / 2.0).round(), f.w * 0.4 - 32.0, m.caption)), TypeRole::Caption, None, Align::Right, Ink::Quiet, &b));
                }
            }
        }
        if at.vis == Vis::Fading {
            fade_lines(&mut out, from, lay);
        }
    }
    out
}

/// The lines of a row the view cuts: one that is not wholly in the view goes, one in a band that fades is that much fainter.
fn fade_lines(out: &mut Vec<Said>, from: usize, lay: &Layout) {
    let Some(v) = lay.view else { return };
    let tail = out.split_off(from);
    for mut s in tail {
        let (top, bottom) = (lay.pane.y + s.at.y, lay.pane.y + s.at.y + s.at.h);
        if top < v.y || bottom > v.bottom() {
            continue;
        }
        let mid = (top + bottom) / 2.0;
        if lay.bands.0 > 0.0 {
            s.alpha = s.alpha.min(((mid - v.y) / lay.bands.0).clamp(0.0, 1.0));
        }
        if lay.bands.1 > 0.0 {
            s.alpha = s.alpha.min(((v.bottom() - mid) / lay.bands.1).clamp(0.0, 1.0));
        }
        out.push(s);
    }
}

/// Clears what a cut row painted outside the `view` and fades the bands at its edges, in the premultiplied pixels of the pane's picture.
fn feather(canvas: &mut Canvas, view: Frame, bands: (f32, f32)) {
    let stride = canvas.w as usize * 4;
    for (y, row) in canvas.px.chunks_exact_mut(stride).enumerate() {
        let mid = y as f32 + 0.5;
        let mut k = if mid < view.y || mid > view.bottom() { 0.0 } else { 1.0_f32 };
        if bands.0 > 0.0 {
            k = k.min(((mid - view.y) / bands.0).clamp(0.0, 1.0));
        }
        if bands.1 > 0.0 {
            k = k.min(((view.bottom() - mid) / bands.1).clamp(0.0, 1.0));
        }
        if k < 1.0 {
            for v in row {
                *v = (f32::from(*v) * k).round() as u8;
            }
        }
    }
}

/// The colours a surface paints in, read from the theme once.
#[derive(Clone, Copy)]
struct Pal {
    ink: Rgba,
    accent: Rgba,
    on: Rgba,
    ground: [u8; 3],
    rest: Rgba,
}

fn straight(rgb: [u8; 3]) -> Rgba {
    Rgba(rgb[0], rgb[1], rgb[2], 255)
}

impl Pal {
    fn of(kit: &Kit) -> Self {
        let ink = kit.ui.look.ink();
        let c = kit.ui.look.canvas();
        let ground = [c.0, c.1, c.2];
        Self { ink, accent: kit.ui.look.accent(), on: kit.ui.look.accent_ink(), ground, rest: straight(paint::mix(ground, [ink.0, ink.1, ink.2], 0.14)) }
    }

    fn wash(&self, alpha: f32) -> Rgba {
        Rgba(self.ink.0, self.ink.1, self.ink.2, (255.0 * alpha).round() as u8)
    }
}

/// The ring of hues as premultiplied pixels, `side` by `side`: pure colours all the way round, clockwise from the top.
fn ring_pixels(side: u32, outer: f32, inner: f32) -> Vec<u8> {
    let mut px = vec![0u8; (side * side * 4) as usize];
    let c = side as f32 / 2.0;
    for y in 0..side {
        for x in 0..side {
            let (dx, dy) = (x as f32 + 0.5 - c, y as f32 + 0.5 - c);
            let d = (dx * dx + dy * dy).sqrt();
            let cover = (outer - d + 0.5).clamp(0.0, 1.0).min((d - inner + 0.5).clamp(0.0, 1.0));
            if cover <= 0.0 {
                continue;
            }
            let rgb = hsv_to_rgb(dx.atan2(-dy).to_degrees().rem_euclid(360.0), 1.0, 1.0);
            let i = ((y * side + x) * 4) as usize;
            for k in 0..3 {
                px[i + k] = (f32::from(rgb[k]) * cover).round() as u8;
            }
            px[i + 3] = (255.0 * cover).round() as u8;
        }
    }
    px
}

/// A horizontal gradient in a rounded track: `at` gives the colour a share of the way along. An end too near the pane's ground to see puts a
/// hairline of `rim` round the whole track, so that its extent reads.
fn gradient_track(canvas: &mut Canvas, track: Frame, at: &dyn Fn(f32) -> [u8; 3], ground: [u8; 3], rim: Rgba) {
    let r = track.h / 2.0;
    if paint::contrast(at(0.0), ground) < 3.0 || paint::contrast(at(1.0), ground) < 3.0 {
        canvas.rounded(Frame::new(track.x - 1.0, track.y - 1.0, track.w + 2.0, track.h + 2.0), r + 1.0, rim);
    }
    for x in track.x.floor() as i32..track.right().ceil() as i32 {
        let t = ((x as f32 + 0.5 - track.x) / track.w).clamp(0.0, 1.0);
        let rgb = at(t);
        let end = r - (x as f32 + 0.5 - track.x).min(track.right() - (x as f32 + 0.5)).clamp(0.0, r);
        let inset = r - (r * r - end * end).max(0.0).sqrt();
        let col = Frame::new(x as f32, track.y + inset, 1.0, (track.h - 2.0 * inset).max(0.0));
        if col.h > 0.0 {
            canvas.rounded(col, 0.5, straight(rgb));
        }
    }
}

/// What a surface's painted parts depend on: a change of it repaints them.
#[derive(Clone, Debug, PartialEq)]
struct Look {
    spec: Spec,
    focus: Option<usize>,
    cursor: usize,
    window: usize,
    hover: Option<(usize, Option<usize>)>,
    /// How many stills the camera's picture is of (0: none).
    still: u64,
}

pub struct PopupSurface {
    _scrim: ShapeLayer,
    _pane: GlassLayer,
    /// The lit glass the control in front is raised on, and where it is.
    pad: Option<(GlassLayer, Frame)>,
    art: ImageLayer,
    words: Words,
    segments: Vec<(usize, Segmented)>,
    /// The chart's or the timeline's picture, and what it was painted for.
    picture: Option<(ImageLayer, Row)>,
    ring: Option<(u32, Vec<u8>)>,
    pub layout: Layout,
    shape: String,
    /// The row the body was asked to scroll from.
    top: usize,
    drawn: Option<Look>,
    /// The app picture of the header as it was cut for a path and a side: read from the disk once, not at every move of the focus.
    head_art: Option<(String, u32, Option<Picture>)>,
    pal: Pal,
    z: i32,
    first: bool,
}

/// What of the pane's picture a move from `was` to `now` changes, when it is the rows that took or lost the focus or the pointer: the glass and
/// the words are other layers, so the compositor takes only these rows again instead of the whole pane. `None`: all of it.
fn dirty_of(was: &Look, now: &Look, lay: &Layout) -> Option<Rect> {
    let (a, b) = (&was.spec, &now.spec);
    if a.head != b.head || a.notice != b.notice || a.rows.len() != b.rows.len() || lay.view.is_some() || was.still != now.still {
        return None;
    }
    let mut hull: Option<(f32, f32, f32, f32)> = None;
    for (i, at) in lay.rows.iter().enumerate() {
        let involved = |l: &Look| (l.focus == Some(i)).then_some((l.cursor, l.window));
        let pointed = |l: &Look| l.hover.filter(|h| h.0 == i);
        if a.rows[i] == b.rows[i] && involved(was) == involved(now) && pointed(was) == pointed(now) {
            continue;
        }
        for f in std::iter::once(&at.frame).chain(&at.parts).chain(&at.extra) {
            let (x0, y0, x1, y1) = (f.x - 12.0, f.y - 12.0, f.right() + 12.0, f.bottom() + 12.0);
            hull = Some(hull.map_or((x0, y0, x1, y1), |h| (h.0.min(x0), h.1.min(y0), h.2.max(x1), h.3.max(y1))));
        }
    }
    let (x0, y0, x1, y1) = hull?;
    let pane = lay.pane;
    let (x0, y0, x1, y1) = ((x0 - pane.x).max(0.0).floor(), (y0 - pane.y).max(0.0).floor(), (x1 - pane.x).min(pane.w).ceil(), (y1 - pane.y).min(pane.h).ceil());
    Some(Rect { x: x0, y: y0, w: x1 - x0, h: y1 - y0 })
}

/// Where the lit pad goes: the control in front, a little over its edge so that it stands out of the row.
fn pad_of(spec: &Spec, lay: &Layout, state: &State) -> Option<Frame> {
    let i = state.at(spec)?;
    if lay.rows[i].vis != Vis::Whole {
        return None;
    }
    let (row, at) = (&spec.rows[i], &lay.rows[i]);
    let by = |f: Frame, n: f32| Frame::new(f.x - n, f.y - n, f.w + 2.0 * n, f.h + 2.0 * n);
    match row {
        Row::Segments { .. } => None,
        Row::Slider { .. } | Row::Chart(_) | Row::Ring { .. } => Some(by(at.parts[0], 6.0)),
        Row::Stepper { .. } => at.extra.get(3).copied().map(|f| by(f, 2.0)),
        Row::Power { .. } => Some(by(at.frame, 4.0)),
        Row::Action { .. } => Some(at.parts[0]),
        Row::Swatches { .. } => at.parts.get(state.cursor).map(|f| by(*f, 8.0)),
        Row::Thumbs { .. } => at.parts.get(state.cursor).map(|f| by(*f, 6.0)),
        Row::Bar { buttons, .. } => (state.cursor < buttons.len()).then(|| at.parts[state.cursor]),
        Row::List { .. } => at.parts.get(state.cursor.saturating_sub(state.window)).copied(),
        _ => None,
    }
}

impl PopupSurface {
    pub fn new(kit: &mut Kit, spec: &Spec, state: &State, z: i32) -> std::io::Result<Self> {
        let m = card::metrics_of(kit);
        let lay = popup::layout(&m, spec, state.top);
        let c = kit.tokens.extra(kit.mode).scrim_hide;
        let scrim = kit.ui.scene.shape(1920, 1080, z, plate::solid(c, 0.0), Props::at(0.0, 0.0));
        let pane = kit.ui.scene.glass(lay.pane.w as u32, lay.pane.h as u32, z + 1, glass_of(kit, PaneKind::Sheet, lay.pane.h, false, false), Props::at(lay.pane.x, lay.pane.y));
        let mut art = kit.ui.scene.image(lay.pane.w as u32, lay.pane.h as u32, z + 4, Props::at(lay.pane.x, lay.pane.y))?;
        art.clear();
        art.damage(None);
        let lines = Self::styled(kit, &lines_of(&m, spec, &lay));
        let mut words = Words::new(kit, Frame::new(0.0, 0.0, lay.pane.w, lay.pane.h), z + 30, lines)?;
        words.set_props(Props::at(lay.pane.x, lay.pane.y));
        let mut me = Self { _scrim: scrim, _pane: pane, pad: None, art, words, segments: Vec::new(), picture: None, ring: None, layout: lay, shape: spec.shape(), top: state.top, drawn: None, head_art: None, pal: Pal::of(kit), z, first: true };
        me.build_segments(kit, spec)?;
        me.update(kit, spec, state, None)?;
        Ok(me)
    }

    fn styled(kit: &mut Kit, said: &[Said]) -> Vec<(Frame, Style, String)> {
        said.iter().map(|s| (s.at, role_style(kit, s.role, s.weight, Self::tinted(kit, s), s.align), s.text.clone())).collect()
    }

    /// A line's ink, fainter in a band that fades.
    fn tinted(kit: &Kit, s: &Said) -> Rgba {
        let c = Self::ink(kit, s.ink);
        if s.alpha < 1.0 { faded(c, s.alpha) } else { c }
    }

    fn ink(kit: &Kit, ink: Ink) -> Rgba {
        match ink {
            Ink::Main => kit.ui.look.ink(),
            Ink::Quiet => kit.ui.look.ink2(),
            Ink::OnAccent => kit.ui.look.accent_ink(),
            Ink::Danger => danger_ink(kit),
        }
    }

    /// Whether this is the surface of a spec of this shape that scrolls from the same row.
    pub fn is_for(&self, spec: &Spec, state: &State) -> bool {
        self.shape == spec.shape() && self.top == state.top
    }

    fn build_segments(&mut self, kit: &mut Kit, spec: &Spec) -> std::io::Result<()> {
        let z = self.z + 10;
        for (i, row) in spec.rows.iter().enumerate() {
            if self.layout.rows[i].vis != Vis::Whole {
                continue;
            }
            let (labels, tray): (&Vec<Label>, Frame) = match row {
                Row::Segments { labels, .. } => (labels, Frame::new(self.layout.rows[i].parts[0].x, self.layout.rows[i].parts[0].y, self.layout.rows[i].frame.w, self.layout.rows[i].parts[0].h)),
                Row::Bar { choice: Some(c), .. } => {
                    let at = &self.layout.rows[i];
                    let n = c.labels.len();
                    let first = at.parts[at.parts.len() - n];
                    (&c.labels, Frame::new(first.x, first.y, first.w * n as f32, first.h))
                }
                _ => continue,
            };
            let spec = segmented::Spec { labels: labels.clone(), ask: segmented::Ask::Equal(tray.w), role: TypeRole::Label, dimmed: false };
            self.segments.push((i, Segmented::new(kit, None, (tray.x, tray.y), z + 3 * i as i32, spec)?));
        }
        Ok(())
    }

    /// Shows the spec's values and where the focus is: the words, the picture, the pad and the sliders.
    /// `still` is the camera's picture with the count of stills it is of, for a camera's pop-up.
    pub fn update(&mut self, kit: &mut Kit, spec: &Spec, state: &State, still: Option<(&Picture, u64)>) -> std::io::Result<()> {
        let look = Look { spec: spec.clone(), focus: state.at(spec), cursor: state.cursor, window: state.window, hover: state.hover, still: still.map_or(0, |s| s.1) };
        if self.drawn.as_ref() == Some(&look) {
            return Ok(());
        }
        let m = card::metrics_of(kit);
        let lay = self.layout.clone();
        // words
        let said = lines_of(&m, spec, &lay);
        let changes: Vec<(usize, &str, Rgba)> = said.iter().enumerate().map(|(i, s)| (i, s.text.as_str(), Self::tinted(kit, s))).collect();
        self.words.set_many(kit, &changes);
        let dirty = self.drawn.as_ref().and_then(|was| dirty_of(was, &look, &lay));
        self.paint(kit, spec, state, &look, still.map(|s| s.0), dirty)?;
        self.glide(kit, spec, state)?;
        for (i, seg) in &mut self.segments {
            let (chosen, cells, row_cursor) = match &spec.rows[*i] {
                Row::Segments { chosen, labels, .. } => (*chosen, labels.len(), Some(0)),
                Row::Bar { choice: Some(c), buttons, .. } => (c.chosen, c.labels.len(), Some(buttons.len())),
                _ => continue,
            };
            let front = look.focus == Some(*i);
            let cursor = row_cursor.filter(|_| front).and_then(|from| state.cursor.checked_sub(from)).filter(|c| *c < cells);
            let hover = look.hover.filter(|h| h.0 == *i).and_then(|h| h.1).and_then(|c| c.checked_sub(row_cursor.unwrap_or(0))).filter(|c| *c < cells);
            seg.set(kit, segmented::State { chosen, cursor, hover }, self.first)?;
        }
        self.first = false;
        self.drawn = Some(look);
        Ok(())
    }

    fn glide(&mut self, kit: &mut Kit, spec: &Spec, state: &State) -> std::io::Result<()> {
        let want = pad_of(spec, &self.layout, state);
        let Some(f) = want else {
            self.pad = None;
            return Ok(());
        };
        let at = Props::at(f.x, f.y);
        let same = self.pad.as_ref().is_some_and(|(_, was)| (was.w, was.h) == (f.w, f.h));
        if same {
            if let Some((layer, was)) = &mut self.pad {
                if (was.x, was.y) != (f.x, f.y) {
                    if kit.ui.look.reduced_motion {
                        layer.set(at);
                    } else {
                        layer.animate(at, kit.beat_ms(Beat::Label), Ease::Out);
                    }
                }
                *was = f;
            }
        } else {
            let glass = glass_of(kit, PaneKind::Control, f.h, true, false);
            let layer = kit.ui.scene.glass(f.w.round() as u32, f.h.round() as u32, self.z + 2, glass, at);
            self.pad = Some((layer, f));
        }
        Ok(())
    }

    fn paint(&mut self, kit: &mut Kit, spec: &Spec, state: &State, look: &Look, still: Option<&Picture>, dirty: Option<Rect>) -> std::io::Result<()> {
        let pal = self.pal;
        let lay = self.layout.clone();
        let pane = lay.pane;
        let rel = |f: Frame| Frame::new(f.x - pane.x, f.y - pane.y, f.w, f.h);
        let radius = kit.tokens.radius(Radius::Row);
        let rim = Rgba(pal.ink.0, pal.ink.1, pal.ink.2, 128);
        // icons first: painting borrows the art whole
        let mut icons: Vec<(Picture, i32, i32)> = Vec::new();
        let mut body_icons: Vec<(Picture, i32, i32)> = Vec::new();
        let icon = |kit: &mut Kit, name: &str, side: u32, at: Frame, ink: Rgba, out: &mut Vec<(Picture, i32, i32)>| {
            if let Some(px) = kit.icons.draw(name, side, ink).or_else(|| crate::kit::glyph::render(name, side, ink)) {
                out.push((Picture { width: side, height: side, rgba: px }, (at.x + (at.w - side as f32) / 2.0).round() as i32, (at.y + (at.h - side as f32) / 2.0).round() as i32));
            }
        };
        let head_icon = rel(lay.icon);
        let tint = spec.head.tint.map(|t| paint::mix(pal.ground, t, 0.30));
        // an app's own picture fills the tile; without one (or when it will not load) the glyph stands
        let side = head_icon.w.round() as u32;
        let app = match spec.head.picture.as_deref() {
            Some(path) => {
                if self.head_art.as_ref().is_none_or(|(was, s, _)| was != path || *s != side) {
                    let pic = crate::kit::picture::load_icon(path, None).map(|pic| {
                        let mut pic = pic.fitted_sharp(side, side);
                        pic.round_corners((head_icon.w * 0.28).round());
                        pic
                    });
                    self.head_art = Some((path.to_string(), side, pic));
                }
                self.head_art.as_ref().and_then(|a| a.2.clone())
            }
            None => None,
        };
        match app {
            Some(pic) => icons.push((pic, head_icon.x.round() as i32, head_icon.y.round() as i32)),
            None => icon(kit, &spec.head.glyph, (head_icon.w * 0.5).round() as u32, head_icon, spec.head.tint.map_or(pal.ink, |t| straight(paint::mix(t, [pal.ink.0, pal.ink.1, pal.ink.2], 0.45))), &mut icons),
        }
        for (row, at) in spec.rows.iter().zip(&lay.rows) {
            if at.vis == Vis::Hidden {
                continue;
            }
            if let Row::Bar { buttons, .. } = row {
                let caption = card::metrics_of(kit).caption;
                for (b, f) in buttons.iter().zip(&at.parts) {
                    // at a large text size the word is tall: the glyph takes what is left above it
                    let room = f.h - (f.h * 0.14).round() * 2.0 - caption;
                    let side = ((f.h * 0.42).min(room).max(12.0)).round() as u32;
                    let f = rel(*f);
                    icon(kit, b.glyph, side, Frame::new(f.x, f.y + (f.h * 0.14).round(), f.w, side as f32), if b.on { pal.accent } else { pal.ink }, &mut icons);
                }
            }
            if let Row::Stepper { .. } = row {
                for (k, name) in ["minus", "plus"].into_iter().enumerate() {
                    let f = rel(at.parts[k]);
                    icon(kit, name, (f.w * 0.5).round() as u32, f, pal.ink, if at.scrolls { &mut body_icons } else { &mut icons });
                }
            }
        }
        // the ring's pixels, made once for a side
        let ring_px = spec.rows.iter().zip(&lay.rows).find_map(|(r, a)| matches!(r, Row::Ring { .. }).then(|| a.parts[0].w as u32));
        if let Some(side) = ring_px {
            if self.ring.as_ref().map(|r| r.0) != Some(side) {
                let o = side as f32 / 2.0;
                self.ring = Some((side, ring_pixels(side, o, o * 0.62)));
            }
        }
        let (w, h) = (self.art.width(), self.art.height());
        self.art.clear();
        {
            let px = self.art.pixels_mut();
            let mut canvas = Canvas { px, w, h };
            let front = look.focus;
            // the rows of a scrolling body go down first: what a cut row spills past the view is cleared and the bands faded before the header
            // and the footer are drawn
            let scrolled = lay.rows.iter().filter(|r| r.scrolls).count();
            let order: Vec<usize> = (0..lay.rows.len()).filter(|&i| lay.rows[i].scrolls).chain((0..lay.rows.len()).filter(|&i| !lay.rows[i].scrolls)).collect();
            let flush = |canvas: &mut Canvas| {
                for (pic, x, y) in &body_icons {
                    canvas.picture(pic, *x, *y, pic.width, pic.height);
                }
                if let Some(v) = lay.view {
                    feather(canvas, rel(v), lay.bands);
                }
                canvas.rounded(head_icon, (head_icon.w * 0.28).round(), straight(tint.unwrap_or_else(|| paint::mix(pal.ground, [pal.ink.0, pal.ink.1, pal.ink.2], 0.10))));
            };
            for (n, &i) in order.iter().enumerate() {
                if n == scrolled {
                    flush(&mut canvas);
                }
                let (row, at) = (&spec.rows[i], &lay.rows[i]);
                if at.vis == Vis::Hidden {
                    continue;
                }
                let hovered = |cell: Option<usize>| look.hover == Some((i, cell));
                match row {
                    Row::Power { on, .. } => {
                        let f = rel(at.parts[0]);
                        canvas.rounded(f, f.h / 2.0, if *on { pal.accent } else { straight(paint::mix(pal.ground, [pal.ink.0, pal.ink.1, pal.ink.2], 0.22)) });
                        let r = f.h / 2.0 - 5.0;
                        let cx = if *on { f.right() - r - 5.0 } else { f.x + r + 5.0 };
                        canvas.disc(cx, f.y + f.h / 2.0, r, if *on { pal.on } else { pal.ink });
                    }
                    Row::Slider { share, tint, stops, .. } => {
                        let t = rel(at.parts[0]);
                        let (pill_r, share_v) = (t.h / 2.0, share.unwrap_or(0.0).clamp(0.0, 1.0));
                        match stops {
                            Some(stops) if stops.len() >= 2 => {
                                let stops = stops.clone();
                                gradient_track(&mut canvas, t, &|x| lerp_stops(&stops, x), pal.ground, rim);
                            }
                            _ => {
                                canvas.rounded(t, pill_r, pal.rest);
                                if share_v > 0.0 {
                                    let fill = Frame::new(t.x, t.y, (t.w * share_v).max(t.h).min(t.w), t.h);
                                    canvas.rounded(fill, pill_r, tint.map_or(pal.accent, straight));
                                }
                            }
                        }
                        if stops.is_some() {
                            if let Some(s) = share {
                                let (tx, ty) = (t.x + s.clamp(0.0, 1.0) * t.w, t.y + t.h / 2.0);
                                canvas.disc(tx, ty, t.h / 2.0 + 2.0, Rgba(0, 0, 0, 70));
                                canvas.disc(tx, ty, t.h / 2.0, pal.ink);
                            }
                        }
                        if hovered(None) && front != Some(i) {
                            canvas.rounded(t, pill_r, pal.wash(0.06));
                        }
                    }
                    Row::Swatches { items, chosen, .. } => {
                        for (k, f) in at.parts.iter().enumerate() {
                            let f = rel(*f);
                            let (cx, cy, r) = (f.x + f.w / 2.0, f.y + f.h / 2.0, f.w / 2.0);
                            if *chosen == Some(k) {
                                canvas.disc(cx, cy, r + 4.0, pal.ink);
                                canvas.disc(cx, cy, r + 1.5, straight(pal.ground));
                            } else if hovered(Some(k)) {
                                canvas.disc(cx, cy, r + 3.0, pal.wash(0.14));
                            }
                            match &items[k] {
                                Swatch::Colour(c) => {
                                    // a colour too near the pane's ground to see (the white of the light look) is ringed, so that its edge reads
                                    if paint::contrast(*c, pal.ground) < 3.0 {
                                        canvas.disc(cx, cy, r, Rgba(pal.ink.0, pal.ink.1, pal.ink.2, 140));
                                    }
                                    canvas.disc(cx, cy, r - 1.0, straight(*c));
                                }
                                Swatch::Wheel => {
                                    let side = (r * 2.0).round() as u32;
                                    let px = ring_pixels(side, side as f32 / 2.0, side as f32 * 0.22);
                                    paint::lay(canvas.px, w, h, &px, side, side, f.x.round() as i32, f.y.round() as i32);
                                }
                            }
                        }
                    }
                    Row::Thumbs { labels, chosen, .. } => {
                        // each picture sits on a quiet plate; the chosen one's plate stands out of it in the accent, which is the mark of what is in use
                        for k in 0..labels.len() {
                            let f = rel(at.extra[1 + k]);
                            if *chosen == Some(k) {
                                canvas.rounded(Frame::new(f.x - 4.0, f.y - 4.0, f.w + 8.0, f.h + 8.0), radius + 4.0, faded_accent(pal.accent));
                            }
                            canvas.rounded(f, radius, if hovered(Some(k)) && !(front == Some(i) && state.cursor == k) { pal.wash(0.14) } else { pal.wash(0.08) });
                        }
                    }
                    Row::Stepper { ends, .. } => {
                        let band = rel(at.extra[3]);
                        canvas.rounded(band, radius, pal.wash(0.06));
                        for (k, held) in [ends.0, ends.1].into_iter().enumerate() {
                            let f = rel(at.parts[k]);
                            canvas.disc(f.x + f.w / 2.0, f.y + f.h / 2.0, f.w / 2.0, if held { pal.wash(0.05) } else { pal.rest });
                            if hovered(Some(k)) && !held {
                                canvas.disc(f.x + f.w / 2.0, f.y + f.h / 2.0, f.w / 2.0, pal.wash(0.10));
                            }
                        }
                    }
                    Row::Ring { hue, tint, .. } => {
                        let r = rel(at.parts[0]);
                        if let Some((side, ring)) = &self.ring {
                            paint::lay(canvas.px, w, h, ring, *side, *side, r.x.round() as i32, r.y.round() as i32);
                        }
                        let (cx, cy, outer) = (r.x + r.w / 2.0, r.y + r.h / 2.0, r.w / 2.0);
                        let inner = outer * 0.62;
                        canvas.disc(cx, cy, inner * 0.78, straight(*tint));
                        let (mid, a) = ((outer + inner) / 2.0, hue * std::f32::consts::TAU);
                        let (tx, ty, tr) = (cx + mid * a.sin(), cy - mid * a.cos(), (outer - inner) / 2.0 + 2.0);
                        canvas.disc(tx, ty, tr + 2.0, Rgba(0, 0, 0, 80));
                        canvas.disc(tx, ty, tr, pal.ink);
                        canvas.disc(tx, ty, tr - 4.0, straight(hsv_to_rgb(hue * 360.0, 1.0, 1.0)));
                    }
                    Row::Action { .. } => {
                        let f = rel(at.parts[0]);
                        if front != Some(i) {
                            canvas.rounded(f, f.h / 2.0, if hovered(None) { straight(paint::mix(pal.ground, [pal.ink.0, pal.ink.1, pal.ink.2], 0.20)) } else { pal.rest });
                        }
                    }
                    Row::Bar { buttons, rule, .. } => {
                        if *rule {
                            canvas.rounded(Frame::new(at.frame.x - pane.x, at.frame.y - pane.y, at.frame.w, 1.0), 0.0, pal.wash(0.14));
                        }
                        for (k, b) in buttons.iter().enumerate() {
                            let f = rel(at.parts[k]);
                            let in_front = front == Some(i) && state.cursor == k;
                            if !in_front && (b.on || hovered(Some(k))) {
                                canvas.rounded(f, radius, if b.on { faded_accent(pal.accent) } else { pal.wash(0.10) });
                            }
                        }
                    }
                    Row::Chart(c) => {
                        let plot = rel(at.parts[0]);
                        if let Some(n) = c.cursor.filter(|n| *n < c.points.len()) {
                            let p = Plot { w: plot.w as u32, h: plot.h as u32, inset: 10.0, from: c.from, to: c.to, axis: &c.axis, points: &c.points };
                            let (x, y) = (plot.x + p.x(c.points[n].0), plot.y + p.y(c.points[n].1));
                            canvas.rounded(Frame::new(x - 0.5, plot.y, 1.0, plot.h), 0.0, pal.wash(0.30));
                            canvas.disc(x, y, 8.0, straight(paint::mix(pal.ground, [pal.ink.0, pal.ink.1, pal.ink.2], 0.0)));
                            canvas.disc(x, y, 5.5, pal.accent);
                        }
                    }
                    Row::Timeline(t) => {
                        let dot = 14.0_f32.min(at.extra[0].h);
                        let mut x = at.frame.x - pane.x;
                        let y = at.extra[0].y - pane.y + ((at.extra[0].h - dot) / 2.0).round();
                        for (n, word) in [&t.legend.0, &t.legend.1].into_iter().enumerate() {
                            let colour = if n == 0 { pal.accent } else { straight(paint::mix(pal.ground, [pal.ink.0, pal.ink.1, pal.ink.2], 0.30)) };
                            canvas.disc(x + dot / 2.0, y + dot / 2.0, dot / 2.0, colour);
                            x += dot + 8.0 + ((at.extra[0].h * 0.6 * word.chars().count() as f32).ceil() + 8.0) + 24.0;
                        }
                    }
                    Row::Preview => {
                        let f = rel(at.parts[0]);
                        canvas.rounded(f, radius, pal.wash(0.08));
                        if let Some(pic) = still {
                            let (w, h) = (f.w as u32, f.h as u32);
                            let mut fitted = pic.fitted(w, h, Fit::Cover);
                            fitted.round_corners(radius);
                            canvas.picture(&fitted, f.x as i32, f.y as i32, w, h);
                        }
                    }
                    Row::List { items, .. } => {
                        for (k, f) in at.parts.iter().enumerate() {
                            let n = state.window + k;
                            if n >= items.len() {
                                break;
                            }
                            let f = rel(*f);
                            let in_front = front == Some(i) && state.cursor == n;
                            if !in_front {
                                canvas.rounded(f, radius, if hovered(Some(k)) { pal.wash(0.10) } else { pal.wash(0.05) });
                            }
                        }
                    }
                    Row::Segments { .. } | Row::Reading { .. } | Row::Facts(_) | Row::Note(_) => {}
                }
            }
            if scrolled >= order.len() {
                flush(&mut canvas);
            }
            for (pic, x, y) in &icons {
                canvas.picture(pic, *x, *y, pic.width, pic.height);
            }
        }
        self.art.damage(dirty);
        self.paint_picture(kit, spec);
        Ok(())
    }

    /// The chart's or the timeline's picture, painted when its readings are not those it was painted for.
    fn paint_picture(&mut self, kit: &mut Kit, spec: &Spec) {
        let lay = &self.layout;
        let found = spec.rows.iter().zip(&lay.rows).find(|(r, a)| a.vis == Vis::Whole && matches!(r, Row::Chart(_) | Row::Timeline(_)));
        let Some((row, at)) = found else {
            self.picture = None;
            return;
        };
        let mut key = row.clone();
        if let Row::Chart(c) = &mut key {
            c.cursor = None;
        }
        if self.picture.as_ref().is_some_and(|p| p.1 == key) {
            return;
        }
        let bar = at.parts[0];
        let (w, h) = (bar.w as u32, bar.h as u32);
        let Ok(mut img) = kit.ui.scene.image(w, h, self.z + 3, Props::at(bar.x, bar.y)) else { return };
        img.clear();
        let pal = self.pal;
        match row {
            Row::Chart(c) => {
                let accent = kit.ui.look.accent();
                let colours = Colours { line: accent, fill: faded(accent, 0.34), grid: faded(pal.ink, 0.12), mark: accent, halo: kit.ui.look.colour(PaletteRole::Sheet) };
                let plot = Plot { w, h, inset: 10.0, from: c.from, to: c.to, axis: &c.axis, points: &c.points };
                let width = (3.0 * self.layout.scale.min(1.5)).round().max(3.0);
                chart::paint(img.pixels_mut(), &plot, &colours, width, &c.marks);
            }
            Row::Timeline(t) => {
                let (on, off) = (kit.ui.look.accent(), kit.ui.look.theme.materials.track_off);
                let unknown = faded(kit.ui.look.ink3(), 0.5);
                let bands: Vec<(f64, f64, &str)> = t.bands.iter().map(|(a, b, s)| (*a, *b, s.as_str())).collect();
                chart::paint_bands(img.pixels_mut(), w, h, t.from, t.to, &bands, on, off, unknown);
            }
            _ => {}
        }
        img.damage(None);
        self.picture = Some((img, key));
    }

    /// The lint's view: the pane, the words on it and the sliders.
    pub fn lint(&self, kit: &mut Kit, lint: &mut crate::kit::lint::Lint, paint: Rgba) {
        let panel = lint.panel("popup", self.layout.pane, paint, true);
        for (_, seg) in &self.segments {
            seg.feed_lint(kit, lint, "popup", panel);
        }
        // a value over the filled end of a track is read on the accent
        let fill = lint.panel_on("popup.fill", self.layout.pane, kit.ui.look.accent(), true, panel);
        let on_fill: Vec<bool> = self.drawn.as_ref().map_or_else(Vec::new, |d| lines_of(&card::metrics_of(kit), &d.spec, &self.layout).iter().map(|s| s.ink == Ink::OnAccent).collect());
        self.words.lint_by(kit, lint, "popup", (0.0, 0.0), |i| Some(if on_fill.get(i).copied().unwrap_or(false) { fill } else { panel }));
    }
}

fn lerp_stops(stops: &[[u8; 3]], t: f32) -> [u8; 3] {
    let x = t.clamp(0.0, 1.0) * (stops.len() - 1) as f32;
    let i = (x.floor() as usize).min(stops.len() - 2);
    paint::mix(stops[i], stops[i + 1], x - i as f32)
}

fn faded_accent(c: Rgba) -> Rgba {
    Rgba(c.0, c.1, c.2, 70)
}
