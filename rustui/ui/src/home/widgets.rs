//! The cards' contents (`widgets/*.qml`), each in its card's content box (`padSide` 32, `padTop` 28): the clock (seven faces,
//! see `clock_card.rs`), the weather (the place, the reading, the week as
//! rows with the range bars, or columns on a wide card), the news (one story at a time, slid every `news.slideMs`), at home (the Home
//! Assistant plugin's cards as rows) the smart home (Home Assistant's shared things as tiles, `onhome.rs`) and the cameras (the Scrypted topic's cameras as rows with the link's state in words). Every card's
//! words are one [`Block`] (one layer, glyph quads) and its pictures one or two image layers painted on the CPU, so a card costs the
//! compositor three or four layers; the pane and its lit glass are the surface's.

use crate::kit::Kit;
use crate::kit::picture::{self, Fit, Picture};
use crate::kit::text::role_style;
use compositor_protocol::{Props, Rgba};
use lumatv_tokens::TypeRole;
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use ui::components::text::{ellipsise, wrap};
use ui::components::{Align, Block, Style};
use ui::geometry::Frame;
use ui::scene::ImageLayer;
use ui::text::Weight;

pub const PAD_SIDE: f32 = 32.0;
pub const PAD_TOP: f32 = 28.0;
const HIDDEN: Props = Props { opacity: 0.0, visible: false, ..Props::at(0.0, 0.0) };

// Light card glass can reveal darker wallpaper; use the palette's reading ink
// for small words instead of a fixed accent tint.
fn card_accent_text(kit: &Kit) -> Rgba {
    if kit.mode == ui::lucent::palette::Mode::Light { kit.ui.look.ink() } else { kit.ui.look.accent() }
}

/// A line of a block: its frame in the content box, its style and its text.
type Line = (Frame, Style, String);

/// A card's words: one block (one layer) and what it says, kept beside it so the lint can read every line's box, style and text.
pub struct Words {
    block: Block,
    lines: Vec<(Frame, Style)>,
    texts: Vec<String>,
    at: Props,
}

impl Words {
    pub fn new(kit: &mut Kit, at: Frame, z: i32, lines: Vec<Line>) -> std::io::Result<Self> {
        let spec = lines.iter().map(|l| (l.0, l.1)).collect();
        let texts = lines.iter().map(|l| l.2.clone()).collect();
        Ok(Self { block: Block::new(&mut kit.ui, at, z, lines)?, lines: spec, texts, at: HIDDEN })
    }

    pub fn set_many(&mut self, kit: &mut Kit, changes: &[(usize, &str, Rgba)]) {
        for &(i, text, colour) in changes {
            if let Some(t) = self.texts.get_mut(i) {
                *t = text.to_owned();
            }
            if let Some(l) = self.lines.get_mut(i) {
                l.1.colour = colour;
            }
        }
        self.block.set_many(&mut kit.ui, changes);
    }

    pub fn set_props(&mut self, at: Props) {
        self.at = at;
        self.block.set_props(at);
    }

    /// Sends the words to `to` on the compositor's clock; from wherever they are now, so a second call retargets the first.
    pub fn animate_props(&mut self, to: Props, ms: u32, ease: compositor_protocol::Ease) {
        self.at = to;
        self.block.animate_props(to, ms, ease);
    }

    pub fn is_glyph_run(&self) -> bool {
        self.block.is_glyph_run()
    }

    /// The lines whose text is wider than their box, which the text layer cuts off at the box's edge.
    #[cfg(test)]
    pub fn cut(&self, kit: &mut Kit) -> Vec<String> {
        let mut wider = |f: &Frame, s: &Style, t: &str| kit.ui.fonts.measure(t, s.ty).width.ceil() > f.w + 1.0;
        self.lines.iter().zip(&self.texts).filter(|((f, s), t)| wider(f, s, t)).map(|(_, t)| t.clone()).collect()
    }

    /// Every line that says something, as the lint takes it: its box on the screen (`origin` is where the block's own origin is) and
    /// the block's layer, which is what the compositor places.
    pub fn lint(&self, kit: &mut Kit, lint: &mut crate::kit::lint::Lint, name: &str, origin: (f32, f32), panel: Option<usize>) {
        self.lint_by(kit, lint, name, origin, |_| panel);
    }

    /// [`Words::lint`] with the panel each line (by its index in the block) is read on: a chip's words are read on the chip, not the sheet.
    pub fn lint_by(&self, kit: &mut Kit, lint: &mut crate::kit::lint::Lint, name: &str, origin: (f32, f32), panel_of: impl Fn(usize) -> Option<usize>) {
        let layer = (origin.0 + self.at.x, origin.1 + self.at.y);
        for (i, ((frame, style), text)) in self.lines.iter().zip(self.texts.iter()).enumerate() {
            if text.is_empty() {
                continue;
            }
            let f = Frame::new(layer.0 + frame.x, layer.1 + frame.y, frame.w, frame.h);
            lint.word_on(kit, &format!("{name}.{i}"), text, f, *style, panel_of(i), layer);
        }
    }
}

/// Pictures the cards paint: the module's weather icons and the plugin's base icons, decoded once.
#[derive(Default)]
pub struct Pictures {
    module: Option<PathBuf>,
    kept: HashMap<String, Option<Picture>>,
}

impl Pictures {
    pub fn new(module: &Path) -> Self {
        Self { module: Some(module.to_path_buf()), kept: HashMap::new() }
    }

    /// `get`, for the look: on the light look the pale grey and white of a big icon (a cloud) are darkened towards the ink, as the module's small
    /// icons are (`wx-*_l`): white on the light glass cannot be seen. What has a colour (the sun, the drops) is left as it is.
    pub fn get_look(&mut self, name: &str, light: bool) -> Option<&Picture> {
        if !light {
            return self.get(name);
        }
        let key = format!("{name}#light");
        if !self.kept.contains_key(&key) {
            let dark = self.get(name).cloned().map(|mut p| {
                for px in p.rgba.chunks_exact_mut(4) {
                    let (mx, mn) = (px[0].max(px[1]).max(px[2]), px[0].min(px[1]).min(px[2]));
                    if mx > 0 && u16::from(mx - mn) * 5 < u16::from(mx) {
                        for c in &mut px[..3] {
                            *c = (f32::from(*c) * 0.3).round() as u8;
                        }
                    }
                }
                p
            });
            self.kept.insert(key.clone(), dark);
        }
        self.kept.get(&key).and_then(Option::as_ref)
    }

    /// `<module>/icons/<name>.png`, or an absolute path.
    pub fn get(&mut self, name: &str) -> Option<&Picture> {
        if !self.kept.contains_key(name) {
            let file = if name.starts_with('/') { Some(PathBuf::from(name)) } else { self.module.as_ref().map(|m| m.join("icons").join(format!("{name}.png"))) };
            let mut pic = file.and_then(|path| std::fs::read(path).ok()).and_then(|b| picture::decode(&b).ok());
            // the program's own copy of the module's pictures, when the directory is gone
            if pic.is_none() && !name.starts_with('/') {
                pic = crate::embedded::icon(&format!("{name}.png")).and_then(|b| picture::decode(b).ok());
            }
            self.kept.insert(name.to_owned(), pic);
        }
        self.kept.get(name).and_then(Option::as_ref)
    }
}

// ---- CPU painting into an art layer (premultiplied RGBA)
pub struct Canvas<'a> {
    pub px: &'a mut [u8],
    pub w: u32,
    pub h: u32,
}

impl Canvas<'_> {
    fn over(&mut self, x: i32, y: i32, src: &[u8; 4]) {
        if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 || src[3] == 0 {
            return;
        }
        let i = ((y as u32 * self.w + x as u32) * 4) as usize;
        let a = 255 - src[3] as u32;
        for c in 0..4 {
            self.px[i + c] = (src[c] as u32 + self.px[i + c] as u32 * a / 255).min(255) as u8;
        }
    }

    /// Paints `pic` scaled to `side` with its top left at (`x`, `y`).
    pub fn picture(&mut self, pic: &Picture, x: i32, y: i32, w: u32, h: u32) {
        let fitted = if pic.width == w && pic.height == h { None } else { Some(pic.fitted(w, h, Fit::Contain)) };
        let p = fitted.as_ref().unwrap_or(pic);
        for yy in 0..p.height {
            for xx in 0..p.width {
                let i = ((yy * p.width + xx) * 4) as usize;
                let src = [p.rgba[i], p.rgba[i + 1], p.rgba[i + 2], p.rgba[i + 3]];
                self.over(x + xx as i32, y + yy as i32, &src);
            }
        }
    }

    /// A rounded rectangle of one colour.
    pub fn rounded(&mut self, f: Frame, radius: f32, colour: Rgba) {
        let r = radius.min(f.w / 2.0).min(f.h / 2.0);
        let (x0, y0, x1, y1) = (f.x.floor().max(0.0) as i32, f.y.floor().max(0.0) as i32, f.right().ceil().min(self.w as f32) as i32, f.bottom().ceil().min(self.h as f32) as i32);
        for y in y0..y1 {
            for x in x0..x1 {
                let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                let dx = (f.x + r - px).max(px - (f.right() - r)).max(0.0);
                let dy = (f.y + r - py).max(py - (f.bottom() - r)).max(0.0);
                let d = (dx * dx + dy * dy).sqrt() - r;
                let cov = (0.5 - d).clamp(0.0, 1.0);
                if cov > 0.0 {
                    let a = colour.3 as f32 * cov / 255.0;
                    let src = [(colour.0 as f32 * a) as u8, (colour.1 as f32 * a) as u8, (colour.2 as f32 * a) as u8, (255.0 * a) as u8];
                    self.over(x, y, &src);
                }
            }
        }
    }

    pub fn disc(&mut self, cx: f32, cy: f32, r: f32, colour: Rgba) {
        self.rounded(Frame::new(cx - r, cy - r, 2.0 * r, 2.0 * r), r, colour);
    }
}

/// Rasters the characters of these types into the atlas now, so a card's words (and the digits and degrees they change to) never
/// wait for a chunk on a frame.
pub(super) fn warm(kit: &mut Kit, mut types: Vec<ui::text::Type>) {
    types.sort_by_key(|t| (t.px, t.weight as u8));
    types.dedup();
    if !types.is_empty() {
        kit.ui.warm(&types);
        let sets: Vec<(ui::text::Type, &str)> = types.iter().map(|t| (*t, "0123456789:\u{b0}\u{b7}%\u{2019}\u{201c}\u{201d}")).collect();
        kit.ui.warm_chars(&sets);
    }
}


pub(super) fn art(kit: &mut Kit, f: Frame, z: i32) -> std::io::Result<ImageLayer> {
    let mut l = kit.ui.scene.image(f.w.max(1.0).round() as u32, f.h.max(1.0).round() as u32, z, HIDDEN)?;
    l.clear();
    l.damage(None);
    Ok(l)
}

/// The kind of content a card has (one is made per card, when the card is: their sizes differ, which costs nothing).
#[allow(clippy::large_enum_variant)]
pub enum Content {
    Clock(super::clock_card::Clock),
    Calendar(super::calendar_card::CalendarCard),
    Weather(super::weather_card::Weather),
    News(News),
    OnHome(super::onhome::card::Card),
    Unknown(Words),
}

impl Content {
    /// Makes the content of `kind` for a box `w` by `h`, inside the card's group (the caller adopts the layers).
    pub fn new(kit: &mut Kit, kind: &str, w: f32, h: f32, z: i32, theme: &Value, entry: &Value) -> std::io::Result<Self> {
        Ok(match kind {
            "clock" => Content::Clock(super::clock_card::Clock::new(kit, w, h, z, theme, entry)?),
            "calendar" => Content::Calendar(super::calendar_card::CalendarCard::new(kit, w, h, z, theme, entry)?),
            "weather" => Content::Weather(super::weather_card::Weather::new(kit, w, h, z, theme)?),
            "news" => Content::News(News::new(kit, w, h, z)?),
            "onhome" => Content::OnHome(super::onhome::card::Card::new(kit, w, h, z, entry)?),
            other => {
                let ink2 = kit.ui.look.ink2();
                let s = role_style(kit, TypeRole::Caption, None, ink2, Align::Left);
                let lines = vec![(Frame::new(0.0, 0.0, w, kit.line(TypeRole::Caption)), s, format!("No card of type \u{201c}{other}\u{201d}"))];
                Content::Unknown(Words::new(kit, Frame::new(0.0, 0.0, w, h), z, lines)?)
            }
        })
    }

    pub fn show(&mut self, at: Props) {
        match self {
            Content::Clock(c) => c.show(at),
            Content::Calendar(c) => c.show(at),
            Content::Weather(c) => c.show(at),
            Content::News(c) => c.show(at),
            Content::OnHome(_) => {}
            Content::Unknown(b) => b.set_props(at),
        }
    }

    pub fn is_glyph_run(&self) -> bool {
        match self {
            Content::Clock(c) => c.block.is_glyph_run(),
            Content::Calendar(c) => c.block.is_glyph_run(),
            Content::Weather(c) => c.block.is_glyph_run(),
            Content::News(c) => c.block.is_glyph_run(),
            Content::OnHome(c) => c.is_glyph_run(),
            Content::Unknown(b) => b.is_glyph_run(),
        }
    }

    /// The words of the card, when it has one block of them (a smart-home card has a text layer for each of its cards).
    pub fn words(&self) -> Option<&Words> {
        match self {
            Content::Clock(c) => Some(&c.block),
            Content::Calendar(c) => Some(&c.block),
            Content::Weather(c) => Some(&c.block),
            Content::News(c) => Some(&c.block),
            Content::OnHome(_) => None,
            Content::Unknown(b) => Some(b),
        }
    }
}

// ---- the news
pub struct News {
    pub block: Words,
    w: f32,
    lines: NewsLines,
    at: Props,
    pub index: usize,
    shown: Option<(String, usize)>,
    title_style: Style,
    summary_style: Style,
    src_style: Style,
    src_w: f32,
}

struct NewsLines {
    tag: usize,
    src: usize,
    title: Vec<usize>,
    summary: Vec<usize>,
    counter: usize,
}

impl News {
    fn new(kit: &mut Kit, w: f32, h: f32, z: i32) -> std::io::Result<Self> {
        let ink = kit.ui.look.ink();
        let ink2 = kit.ui.look.ink2();
        let accent = card_accent_text(kit);
        let tag_s = role_style(kit, TypeRole::Caption, Some(Weight::SemiBold), accent, Align::Left);
        let src_s = role_style(kit, TypeRole::Caption, None, ink2, Align::Left);
        let title_s = role_style(kit, TypeRole::Body, Some(Weight::SemiBold), ink, Align::Left);
        let summary_s = role_style(kit, TypeRole::Caption, None, ink2, Align::Left);
        let cap = kit.line(TypeRole::Caption);
        let body = kit.line(TypeRole::Body);
        let mut lines: Vec<Line> = Vec::new();
        let tag_w = (110.0 * kit.text_scale).round();
        let tag = lines.len();
        lines.push((Frame::new(0.0, 0.0, tag_w, cap), tag_s, String::new()));
        let src = lines.len();
        lines.push((Frame::new(tag_w, 0.0, w - tag_w, cap), src_s, String::new()));
        let mut y = cap + 12.0;
        let title_rows = if h >= 400.0 { 3 } else if h >= 200.0 { 2 } else { 1 };
        let mut title = Vec::new();
        for _ in 0..title_rows {
            title.push(lines.len());
            lines.push((Frame::new(0.0, y, w, body), title_s, String::new()));
            y += body;
        }
        y += 10.0;
        let mut summary = Vec::new();
        let rows = (((h - y - cap) / cap).floor().max(0.0) as usize).min(8);
        for _ in 0..rows {
            summary.push(lines.len());
            lines.push((Frame::new(0.0, y, w, cap), summary_s, String::new()));
            y += cap;
        }
        let counter = lines.len();
        lines.push((Frame::new(0.0, h - cap, w, cap), role_style(kit, TypeRole::Caption, None, ink2, Align::Right), String::new()));
        let block = Words::new(kit, Frame::new(0.0, 0.0, w, h), z + 2, lines)?;
        Ok(Self { block, w, lines: NewsLines { tag, src, title, summary, counter }, at: HIDDEN, index: 0, shown: None, title_style: title_s, summary_style: summary_s, src_style: src_s, src_w: w - tag_w })
    }

    fn show(&mut self, at: Props) {
        self.at = at;
        self.block.set_props(at);
    }

    /// Story `index` of the topic.
    pub fn set(&mut self, kit: &mut Kit, topic: &Value, index: usize, now_ms: u64) {
        let items = topic.pointer("/doc/items").and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
        let index = if items.is_empty() { 0 } else { index % items.len() };
        let key = (topic.pointer("/doc/fetchedAt").map(Value::to_string).unwrap_or_default(), index);
        if self.shown.as_ref() == Some(&key) {
            return;
        }
        self.shown = Some(key);
        self.index = index;
        let ink = kit.ui.look.ink();
        let ink2 = kit.ui.look.ink2();
        let accent = card_accent_text(kit);
        let mut changes: Vec<(usize, String, Rgba)> = Vec::new();
        match items.get(index) {
            Some(it) => {
                let s = |k: &str| it.get(k).and_then(Value::as_str).unwrap_or("").to_owned();
                changes.push((self.lines.tag, s("tag"), accent));
                let age = it.get("pubMs").and_then(Value::as_u64).map(|p| ago(now_ms.saturating_sub(p))).unwrap_or_default();
                let src = if age.is_empty() { s("src") } else { format!("{} \u{b7} {age}", s("src")) };
                changes.push((self.lines.src, ellipsise(&mut kit.ui.fonts, &src, self.src_style.ty, self.src_w), ink2));
                let title = wrap(&mut kit.ui.fonts, &s("title"), self.title_style.ty, self.w);
                for (i, li) in self.lines.title.iter().enumerate() {
                    let last = i + 1 == self.lines.title.len();
                    let text = match title.get(i) {
                        Some(_) if last && title.len() > self.lines.title.len() => ellipsise(&mut kit.ui.fonts, &title[i..].join(" "), self.title_style.ty, self.w),
                        Some(t) => t.clone(),
                        None => String::new(),
                    };
                    changes.push((*li, text, ink));
                }
                let summary = wrap(&mut kit.ui.fonts, &s("summary"), self.summary_style.ty, self.w);
                for (i, li) in self.lines.summary.iter().enumerate() {
                    let last = i + 1 == self.lines.summary.len();
                    let text = match summary.get(i) {
                        Some(_) if last && summary.len() > self.lines.summary.len() => ellipsise(&mut kit.ui.fonts, &summary[i..].join(" "), self.summary_style.ty, self.w),
                        Some(t) => t.clone(),
                        None => String::new(),
                    };
                    changes.push((*li, text, ink2));
                }
                changes.push((self.lines.counter, if items.len() > 1 { format!("{} of {}", index + 1, items.len()) } else { String::new() }, ink2));
            }
            None => {
                changes.push((self.lines.tag, "NEWS".into(), accent));
                changes.push((self.lines.src, "Nothing yet".into(), ink2));
                for li in self.lines.title.iter().chain(self.lines.summary.iter()).chain(std::iter::once(&self.lines.counter)) {
                    changes.push((*li, String::new(), ink));
                }
            }
        }
        let refs: Vec<(usize, &str, Rgba)> = changes.iter().map(|(i, s, c)| (*i, s.as_str(), *c)).collect();
        self.block.set_many(kit, &refs);
    }
}

/// "Just now", "12 min ago", "3 h ago", "Yesterday", "4 days ago".
pub fn ago(ms: u64) -> String {
    let s = ms / 1000;
    if s < 60 {
        "Just now".into()
    } else if s < 90 * 60 {
        format!("{} min ago", s / 60)
    } else if s < 24 * 3600 {
        format!("{} h ago", s / 3600)
    } else if s < 48 * 3600 {
        "Yesterday".into()
    } else {
        format!("{} days ago", s / 86400)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn card_accent_words_keep_their_role_after_updates() {
        for mode in [ui::lucent::palette::Mode::Light, ui::lucent::palette::Mode::Dark] {
            let (h, mut kit) = crate::kit::testkit::kit_in(mode, 1.0);
            let expected = if mode == ui::lucent::palette::Mode::Light { kit.ui.look.ink() } else { kit.ui.look.accent() };
            let mut news = News::new(&mut kit, 500.0, 250.0, 1).unwrap();
            assert_eq!(news.block.lines[news.lines.tag].1.colour, expected);
            for topic in [serde_json::json!({}), serde_json::json!({"doc": {"fetchedAt": 1, "items": [{"tag": "WORLD"}]}})] {
                news.set(&mut kit, &topic, 0, 0);
                assert_eq!(news.block.lines[news.lines.tag].1.colour, expected);
            }
            std::mem::forget(h);
        }
    }

    #[test]
    fn the_words_age() {
        assert_eq!(ago(30_000), "Just now");
        assert_eq!(ago(12 * 60_000), "12 min ago");
        assert_eq!(ago(3 * 3_600_000), "3 h ago");
        assert_eq!(ago(30 * 3_600_000), "Yesterday");
        assert_eq!(ago(4 * 86_400_000), "4 days ago");
    }

    #[test]
    fn the_canvas_paints_inside_its_bounds() {
        let mut px = vec![0u8; 40 * 20 * 4];
        let mut c = Canvas { px: &mut px, w: 40, h: 20 };
        c.rounded(Frame::new(-10.0, 5.0, 30.0, 10.0), 4.0, Rgba(255, 0, 0, 255));
        c.disc(38.0, 18.0, 5.0, Rgba(0, 255, 0, 255));
        assert!(px[(10 * 40 + 5) * 4] > 200);
        assert_eq!(px[(2 * 40 + 5) * 4], 0);
        assert!(px[(18 * 40 + 38) * 4 + 1] > 200);
    }
}
