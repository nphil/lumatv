//! Where everything of the quick panel goes (`QuickPanel.qml`, `QuickTile.qml`, `QuickEdit.qml`, `QuickPopup.qml` of the QML shell, the
//! same equations): the sheet, its head, the profiles' strip, the rows with their words broken into lines by the measure of the type, the
//! foot (with the time at its right), the PIN pad, the edit list and the card beside the sheet. Pure: a function of the view and the kit (the type roles at the person's
//! text size, the tokens), so what is drawn is what the tests measure and the lint reads.
//!
//! Sizes are the theme's: `space` steps, the `target` and `row`, the radii. The row's rule is the QML's: an icon tile, the name and, only
//! when it says something, a second line; a control that fits on the name's line sits at its right, one that needs width (a stepper's value)
//! goes at the right of the words on the same line when the words, as they would be written on one line, and the control fit side by side,
//! else on a line of its own under them. Words wrap and the row grows: nothing is cut off, at any text size.

use super::quick::tiles::{Kind, Row};
use super::quick::{DisplayInfo, PopupView, VideoInfo, View};
use crate::kit::text::{role_style, width_of};
use crate::kit::widgets::{Chip, Slider, Stepper, Toggle};
use crate::kit::wrap;
use crate::kit::{Kit, hint::Hint};
use lumatv_tokens::TypeRole;
use ui::components::Align;
use ui::geometry::Frame;

pub const SHEET_W: f32 = 560.0;
/// 40 from the right edge and 56 from the top and bottom (the Notification Centre's place).
pub const EDGE_X: f32 = 40.0;
pub const EDGE_Y: f32 = 56.0;
pub const SHEET_H: f32 = 1080.0 - 2.0 * EDGE_Y;
/// How far the sheet travels to come in: the edge and its own width.
pub const TRAVEL: f32 = EDGE_X + SHEET_W;

thread_local! {
    /// Where the sheet is now: under the button it grew out of ([`dropdown`]), set by the surface before it lays itself out.
    static SHEET: std::cell::Cell<Option<Frame>> = const { std::cell::Cell::new(None) };
}

/// The sheet's place now: the shipped one (at the right edge, from the top margin) until a surface says where its button is.
pub fn sheet() -> Frame {
    SHEET.with(std::cell::Cell::get).unwrap_or_else(|| Frame::new(1920.0 - EDGE_X - SHEET_W, EDGE_Y, SHEET_W, SHEET_H))
}

/// The sheet is where `f` is from now on.
pub fn set_sheet(f: Frame) {
    SHEET.with(|s| s.set(Some(f)));
}

/// A sheet of `w` by at most `h` under the button it grows out of (`button`, `[x, y, w, h]`, as the status bar lays it out now): its middle under the
/// button's middle, its top `gap` under the pill the button is in, and kept `EDGE_X` from the sides (against a side where the button is nearer to it
/// than half the sheet) and `EDGE_Y` from the foot of the screen (shorter where the room runs out).
pub fn dropdown(button: [f32; 4], w: f32, h: f32, gap: f32) -> Frame {
    let top = (button[1] + button[3] + crate::home::model::STATUS_INSET + gap).round();
    let x = (button[0] + button[2] / 2.0 - w / 2.0).round().clamp(EDGE_X, (1920.0 - EDGE_X - w).max(EDGE_X));
    Frame::new(x, top, w, h.min(1080.0 - EDGE_Y - top).max(0.0))
}

/// The sheet under the button as [`dropdown`] puts it, but let to grow to `inset` from the foot of the screen (the quick panel never scrolls, so
/// it takes all the room the screen has under the status bar).
pub fn dropdown_to_foot(button: [f32; 4], w: f32, gap: f32, inset: f32) -> Frame {
    let top = (button[1] + button[3] + crate::home::model::STATUS_INSET + gap).round();
    let x = (button[0] + button[2] / 2.0 - w / 2.0).round().clamp(EDGE_X, (1920.0 - EDGE_X - w).max(EDGE_X));
    Frame::new(x, top, w, (1080.0 - inset - top).max(0.0))
}

/// A sheet `w` wide over an app, where no status bar is on the screen: against the right edge and the screen's whole height, `inset` (the
/// theme's spacing step) from the top, the right and the bottom alike.
pub fn flush_right(w: f32, inset: f32) -> Frame {
    Frame::new(1920.0 - inset - w, inset, w, 1080.0 - 2.0 * inset)
}

/// The Lucide icon of the display's sync chip.
pub const SYNC_ICON: &str = "refresh-cw";

/// What one chip of the header's signal row shows.
#[derive(Clone, Debug, PartialEq)]
pub enum ChipFace {
    /// The picture's size ("4K").
    Size(String),
    /// The picture's frame rate ("23.976 fps").
    Rate(String),
    /// The display's refresh, after the sync glyph.
    Sync(String),
    /// An input's variable refresh.
    Vrr,
    /// One of the format badge's marks (`kit::logo::VIDEO_MARKS`): the dynamic range.
    Mark(&'static str),
}

impl ChipFace {
    /// How soon the chip is given up when the row is too narrow for all of them: the larger, the sooner. The range (Dolby Vision, HDR10,
    /// HLG) and the size say what the signal is and stay longest; the content's frame rate goes before them, the display's refresh
    /// before the frame rate (the panel's own state, which the system menus also show), and VRR first.
    fn drop_rank(&self) -> u8 {
        match self {
            ChipFace::Mark(_) => 0,
            ChipFace::Size(_) => 1,
            ChipFace::Rate(_) => 2,
            ChipFace::Sync(_) => 3,
            ChipFace::Vrr => 4,
        }
    }
}

/// The signal's chips in the order they read: the picture's size, its frame rate, the display's refresh (and VRR on an input), its range.
/// A refresh that is not known is no chip: nothing stands in for it.
pub fn signal_faces(video: Option<VideoInfo>, display: DisplayInfo) -> Vec<ChipFace> {
    let mut faces = Vec::new();
    if let Some(v) = video {
        if let (Some(w), Some(h)) = (v.width, v.height) {
            faces.push(ChipFace::Size(size_words(w, h)));
        }
        if let Some(fps) = v.fps {
            let number = format!("{fps:.3}");
            faces.push(ChipFace::Rate(format!("{} fps", number.trim_end_matches('0').trim_end_matches('.'))));
        }
    }
    match display {
        DisplayInfo::Hz(hz) => faces.push(ChipFace::Sync(format!("{hz} Hz"))),
        DisplayInfo::Unavailable => {}
    }
    if let Some(v) = video {
        if v.vrr {
            faces.push(ChipFace::Vrr);
        }
        if let Some(range) = v.range.filter(|r| *r != "sdr") {
            faces.push(ChipFace::Mark(range));
        }
    }
    faces
}

/// The usual sizes by their names, any other as it is.
fn size_words(w: u64, h: u64) -> String {
    match (w, h) {
        (7680, 4320) => "8K".into(),
        (3840 | 4096, 2160) => "4K".into(),
        (2560, 1440) => "1440p".into(),
        (1920, 1080) => "1080p".into(),
        (1280, 720) => "720p".into(),
        (720, 576) => "576p".into(),
        (720 | 640, 480) => "480p".into(),
        _ => format!("{w}×{h}"),
    }
}

/// A range mark's words, for a kit without the mark's art.
fn mark_words(mark: &str) -> &'static str {
    match mark {
        "dolby-vision" => "Dolby Vision",
        "hdr10plus" => "HDR10+",
        "hdr10" => "HDR10",
        "hlg" => "HLG",
        _ => "HDR",
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SignalChip {
    pub face: ChipFace,
    /// Relative to the line's corner.
    pub frame: Frame,
}

/// The signal row: small chips side by side on the header's one line, from the content edge. It never wraps and never overlaps: what
/// does not fit at the roomy spacing is set at the compact one (`space(2)` in the chip, `space(1)` between), and what does not fit
/// then is given up in [`ChipFace::drop_rank`] order.
#[derive(Clone, Debug, PartialEq)]
pub struct SignalLayout {
    pub chips: Vec<SignalChip>,
    /// The chip's height (the header's height, with or without a reading, so the rows under it stand still), its side pad, a mark's
    /// height and the sync glyph's side.
    pub chip_h: f32,
    pub pad_x: f32,
    pub mark_h: u32,
    pub glyph: u32,
}

pub fn signal_layout(kit: &mut Kit, faces: &[ChipFace], inner: f32) -> SignalLayout {
    let style = role_style(kit, TypeRole::Caption, None, kit.ui.look.ink(), Align::Left);
    let s1 = kit.space(1);
    let chip_h = kit.line(TypeRole::Caption) + 2.0 * s1;
    // every glyph in a chip (the sync mark and the format badge) stands as tall as the caption's glyph
    let glyph = crate::kit::hint::glyph_side(kit, TypeRole::Caption);
    let mark_h = glyph;
    let body = |kit: &mut Kit, face: &ChipFace| match face {
        ChipFace::Size(t) | ChipFace::Rate(t) => width_of(kit, style, t),
        ChipFace::Vrr => width_of(kit, style, "VRR"),
        ChipFace::Sync(t) => {
            let icon = if kit.icons.has(SYNC_ICON) { glyph as f32 + s1 } else { 0.0 };
            icon + width_of(kit, style, t)
        }
        ChipFace::Mark(m) => kit.marks.iter().find(|a| a.name == *m).map_or(0, |a| a.width_at(mark_h)) as f32,
    };
    // a mark without its art is its words (a kit without the module), and keeps the mark's rank
    let bodies: Vec<(u8, ChipFace, f32)> = faces
        .iter()
        .map(|f| {
            let shown = match f {
                ChipFace::Mark(m) if !kit.marks.iter().any(|a| a.name == *m) => ChipFace::Size(mark_words(m).into()),
                f => f.clone(),
            };
            let w = body(kit, &shown);
            (f.drop_rank(), shown, w)
        })
        .collect();
    let spacings = [(kit.space(3), kit.space(2)), (kit.space(2), s1)];
    let row_w = |chips: &[&(u8, ChipFace, f32)], (pad, gap): (f32, f32)| chips.iter().map(|(_, _, b)| (b + 2.0 * pad).ceil()).sum::<f32>() + gap * chips.len().saturating_sub(1) as f32;
    let mut kept: Vec<&(u8, ChipFace, f32)> = bodies.iter().collect();
    let mut spacing = spacings[0];
    if row_w(&kept, spacing) > inner {
        spacing = spacings[1];
        while kept.len() > 1 && row_w(&kept, spacing) > inner {
            let last = kept.iter().enumerate().max_by_key(|(i, (rank, _, _))| (*rank, *i)).map_or(0, |(i, _)| i);
            kept.remove(last);
        }
    }
    let (pad_x, gap) = spacing;
    let mut x = 0.0_f32;
    let chips = kept
        .iter()
        .map(|(_, face, b)| {
            let w = (b + 2.0 * pad_x).ceil().min(inner);
            let chip = SignalChip { face: face.clone(), frame: Frame::new(x, 0.0, w, chip_h) };
            x += w + gap;
            chip
        })
        .collect();
    SignalLayout { chips, chip_h, pad_x, mark_h, glyph }
}

/// What sits at a row's right.
#[derive(Clone, Debug, PartialEq)]
pub enum Trail {
    None,
    Toggle,
    /// A chip: a state tag (AI access's On) or an action's button words.
    Chip {
        text: String,
        tone: String,
        w: f32,
        h: f32,
    },
    /// The value's words and a chevron.
    Value {
        text: String,
        text_w: f32,
        chevron: bool,
        w: f32,
        h: f32,
    },
}

impl Trail {
    pub fn width(&self, kit: &Kit) -> f32 {
        match self {
            Trail::None => 0.0,
            Trail::Toggle => Toggle::size(kit).0,
            Trail::Chip { w, .. } | Trail::Value { w, .. } => *w,
        }
    }

    pub fn height(&self, kit: &Kit) -> f32 {
        match self {
            Trail::None => 0.0,
            Trail::Toggle => Toggle::size(kit).1,
            Trail::Chip { h, .. } | Trail::Value { h, .. } => *h,
        }
    }
}

/// A control that needs width: a stepper's value (also a nudge's).
#[derive(Clone, Debug, PartialEq)]
pub struct Below {
    pub need: f32,
    pub h: f32,
    pub value: String,
    /// Where it is in the row and how wide.
    pub frame: Frame,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RowLayout {
    pub id: String,
    pub kind: Kind,
    pub icon: String,
    pub h: f32,
    pub stacked: bool,
    pub beside: bool,
    pub tile: Frame,
    pub words: Frame,
    pub label: Vec<String>,
    pub detail: Vec<String>,
    pub trail: Trail,
    pub trail_at: (f32, f32),
    pub below: Option<Below>,
    pub level: Option<LevelLayout>,
}

/// Where the parts of a level row (a track, its number, the Auto control and the room's reading) are inside it.
#[derive(Clone, Debug, PartialEq)]
pub struct LevelLayout {
    pub slider: Frame,
    pub value: Frame,
    /// The Auto pill.
    pub auto: Frame,
    /// The reading's place: its glyph at the left, its number after it.
    pub room: Frame,
    pub glyph: f32,
}

/// What the room's reading says.
pub const ROOM_ICON: &str = "lightbulb";

/// The pill's size: the Auto word as a control of the same height as a stepper.
pub fn auto_pill(kit: &mut Kit) -> (f32, f32) {
    let style = role_style(kit, TypeRole::Label, None, kit.ui.look.ink(), Align::Centre);
    ((2.0 * kit.space(5) + width_of(kit, style, AUTO).ceil()).ceil(), (kit.line(TypeRole::Label) + 2.0 * kit.space(2)).ceil())
}

pub const AUTO: &str = "Auto";

/// A level row: the tile and the name with the Auto pill at the right, then the track with its number at the left of the room's reading. When
/// the name would not stay on one line beside the pill, or the track would be short (a large text size), the pill goes on a line of its own
/// above the track, the reading at its right and the number beside the name; Auto stays above the track either way.
fn level_layout(kit: &mut Kit, r: &Row, width: f32, d: Density) -> RowLayout {
    let ink = kit.ui.look.ink();
    let ink2 = kit.ui.look.ink2();
    let (pad, gap, s2) = (kit.space(3), kit.space(4), kit.space(2));
    let tile = (kit.tokens.target * 0.75).round();
    let text_x = pad + tile + gap;
    let w = width - text_x - pad;
    let label_style = role_style(kit, TypeRole::Label, None, ink, Align::Left);
    let (label_line, caption_line) = (kit.line(TypeRole::Label), kit.line(TypeRole::Caption));
    let value_w = width_of(kit, role_style(kit, TypeRole::Label, None, ink, Align::Right), r.widest).ceil();
    let glyph = (caption_line * 0.85).round();
    let cap = role_style(kit, TypeRole::Caption, None, ink2, Align::Left);
    let room_w = (glyph + kit.space(1) + width_of(kit, cap, "100%")).ceil();
    let (pill_w, pill_h) = auto_pill(kit);
    let slider_h = Slider::thumb_size(kit).max(label_line);
    let col_w = value_w.max(room_w);
    let beside = width_of(kit, label_style, &r.label) + pill_w + kit.space(3) <= w && w - col_w - gap >= 6.0 * Slider::thumb_size(kit);
    let at = |y: f32, h: f32, band: f32| y + ((band - h) / 2.0).round();

    let trail_w = if beside { pill_w } else { value_w };
    let label = wrap::lines(kit, label_style, &r.label, (w - trail_w - kit.space(3)).max(1.0), 12);
    let head_h = (label.len() as f32 * label_line).max(if beside { pill_h } else { label_line });
    let y0 = d.vpad;
    let sy = y0 + head_h + s2;
    let (slider, value, auto, room, h);
    if beside {
        let line = slider_h.max(label_line);
        slider = Frame::new(0.0, at(sy, slider_h, line), w - col_w - gap, slider_h);
        value = Frame::new(w - col_w, at(sy, label_line, line), col_w, label_line);
        room = Frame::new(w - room_w, sy + line, room_w, caption_line);
        auto = Frame::new(w - pill_w, at(y0, pill_h, head_h), pill_w, pill_h);
        h = sy + line + caption_line + d.vpad;
    } else {
        value = Frame::new(w - value_w, at(y0, label_line, head_h), value_w, label_line);
        auto = Frame::new(0.0, sy, pill_w, pill_h);
        room = Frame::new(w - room_w, at(sy, caption_line, pill_h), room_w, caption_line);
        slider = Frame::new(0.0, sy + pill_h + s2, w, slider_h);
        h = sy + pill_h + s2 + slider_h + d.vpad;
    }
    let shift = |f: Frame| Frame::new(f.x + text_x, f.y, f.w, f.h);
    let words_h = label.len() as f32 * label_line;
    RowLayout {
        id: r.id.clone(),
        kind: r.kind,
        icon: r.icon.clone(),
        h,
        stacked: true,
        beside: false,
        tile: Frame::new(pad, d.vpad, tile, tile),
        words: Frame::new(text_x, d.vpad + ((head_h - words_h) / 2.0).round(), (w - trail_w - kit.space(3)).max(1.0), words_h),
        label,
        detail: Vec::new(),
        trail: Trail::None,
        trail_at: (0.0, 0.0),
        below: None,
        level: Some(LevelLayout { slider: shift(slider), value: shift(value), auto: shift(auto), room: shift(room), glyph }),
    }
}

impl RowLayout {
    /// What the row's layers depend on: when this differs from what was built the row is built again (a value that only changes in place
    /// is not in it).
    pub fn signature(&self) -> String {
        format!(
            "{}|{:?}|{}|{}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}",
            self.id,
            self.kind,
            self.icon,
            self.h,
            self.label,
            self.detail,
            self.trail,
            self.below.as_ref().map(|b| (b.need, b.h, b.frame)),
            (self.stacked, self.beside),
            self.words,
            self.level
        )
    }
}

/// A row's value text as the control shows it: a stepper's current choice, a nudge's reading.
pub fn below_text(r: &Row) -> Option<String> {
    match r.kind {
        Kind::Stepper => Some(r.index.and_then(|i| r.options.get(i)).cloned().unwrap_or_else(|| r.value.clone())),
        Kind::Nudge => Some(r.value.clone()),
        _ => None,
    }
}

/// How tightly the panel's rows and profile strip are laid out. The panel never scrolls, so when every tile does not fit the sheet at the roomy
/// spacing it is laid out compact: less above and below a row's words, rows as short as their icon tile allows, and a tighter strip.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Density {
    /// Space above and below a row's words (a row's side padding is `space(3)` either way).
    pub vpad: f32,
    /// The least a row is tall.
    pub row: f32,
    /// Between two rows.
    pub gap: f32,
    /// Round the avatars and between the strip's name and its avatar.
    pub strip: f32,
    /// Between the header and what follows, and between the rows and the foot.
    pub section: f32,
}

impl Density {
    pub fn roomy(kit: &Kit) -> Self {
        Self { vpad: kit.space(3), row: kit.tokens.row, gap: kit.space(1), strip: kit.space(2), section: kit.space(4) }
    }

    pub fn compact(kit: &Kit) -> Self {
        let vpad = kit.space(2);
        Self { vpad, row: ((kit.tokens.target * 0.75).round() + 2.0 * vpad).min(kit.tokens.row), gap: kit.space(1), strip: kit.space(1), section: kit.space(3) }
    }
}

/// The height the rows take in a column, with the gaps between them.
pub fn content_h(layouts: &[RowLayout], gap: f32) -> f32 {
    (layouts.iter().map(|l| l.h + gap).sum::<f32>() - gap).max(0.0)
}

/// The height of the foot: "All settings" and, when the panel can be edited, the hints of what the keys do.
pub fn foot_h(kit: &Kit, hints: bool) -> f32 {
    crate::kit::button::Button::height(kit) + if hints { kit.line(TypeRole::Caption) + kit.space(2) } else { 0.0 }
}

/// The foot: "All settings" and the time at its right, on the foot's first row, the time ending at the sheet's inner right edge. The
/// frames are from the foot's top left.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FootLayout {
    pub button: Frame,
    pub clock: Option<Frame>,
}

/// The widest time, so a minute that changes moves nothing.
pub fn clock_width(kit: &mut Kit) -> f32 {
    width_of(kit, role_style(kit, TypeRole::Caption, None, kit.ui.look.ink2(), Align::Right), "12:59 AM") + 2.0
}

/// The time is the foot's own words (the caption's type, as the hints under the button), centred on the button's height. The button is
/// as wide as the row leaves it, never narrower than its own label and icon: where the time would not leave it that, the time is left
/// out (a large text size) rather than overlap.
pub fn foot_layout(kit: &mut Kit, inner: f32, clock: &str) -> FootLayout {
    let h = crate::kit::button::Button::height(kit);
    let full = Frame::new(0.0, 0.0, inner, h);
    if clock.is_empty() {
        return FootLayout { button: full, clock: None };
    }
    let (w, gap) = (clock_width(kit), kit.space(4));
    let least = crate::kit::button::Button::width_for(kit, ALL_SETTINGS, true);
    if inner - w - gap < least {
        return FootLayout { button: full, clock: None };
    }
    let line = kit.line(TypeRole::Caption);
    FootLayout { button: Frame::new(0.0, 0.0, inner - w - gap, h), clock: Some(Frame::new(inner - w, ((h - line) / 2.0).round(), w, line)) }
}

/// The foot button's words.
pub const ALL_SETTINGS: &str = "All settings";

/// The sheet's height that the header, the strip, the list and the foot take together, the list at `content`.
pub fn stack_h(kit: &Kit, d: Density, head_h: f32, strip_h: f32, content: f32, foot: f32) -> f32 {
    let strip = if strip_h > 0.0 { strip_h + kit.space(2) } else { 0.0 };
    kit.space(6) + head_h + d.section + strip + content + d.section + foot + kit.space(6)
}

/// One row laid out for a column `width` wide (its own box; the caller places it).
pub fn row_layout(kit: &mut Kit, r: &Row, width: f32, d: Density) -> RowLayout {
    if r.kind == Kind::Level {
        return level_layout(kit, r, width, d);
    }
    let ink = kit.ui.look.ink();
    let ink2 = kit.ui.look.ink2();
    let pad = kit.space(3);
    let gap = kit.space(4);
    let tile = (kit.tokens.target * 0.75).round();
    let text_x = pad + if r.icon.is_empty() { 0.0 } else { tile + gap };
    let label_style = role_style(kit, TypeRole::Label, None, ink, Align::Left);
    let caption_style = role_style(kit, TypeRole::Caption, None, ink2, Align::Left);
    let label_line = kit.line(TypeRole::Label);
    let caption_line = kit.line(TypeRole::Caption);

    let trail = match r.kind {
        Kind::Toggle => Trail::Toggle,
        Kind::Value | Kind::Action => {
            let (text, tone, chip) =
                if r.kind == Kind::Action { (r.button.clone(), String::new(), true) } else { (r.value.clone(), r.tone.to_string(), r.chip) };
            if chip {
                let (w, h) = Chip::size(kit, &text, &tone);
                Trail::Chip { text, tone, w, h }
            } else {
                let chevron_side = (kit.tokens.target * 0.5).round();
                let text_w = if text.is_empty() { 0.0 } else { width_of(kit, role_style(kit, TypeRole::Label, None, ink2, Align::Left), &text) };
                let chevron = r.chevron;
                let w = text_w + if text_w > 0.0 && chevron { kit.space(3) } else { 0.0 } + if chevron { chevron_side } else { 0.0 };
                let h = if text_w > 0.0 {
                    label_line.max(if chevron { chevron_side } else { 0.0 })
                } else if chevron {
                    chevron_side
                } else {
                    0.0
                };
                Trail::Value { text, text_w, chevron, w, h }
            }
        }
        _ => Trail::None,
    };
    let trail_w = trail.width(kit);
    let trail_h = trail.height(kit);

    let below_value = below_text(r);
    let (need, below_h) = match &below_value {
        Some(v) => (Stepper::need(kit, v, r.widest), Stepper::height(kit)),
        None => (0.0, 0.0),
    };
    let label_w = width_of(kit, label_style, &r.label);
    let detail_w = width_of(kit, caption_style, &r.detail);
    // A row that keeps lines for an answer that comes late (`detail_lines`) is always stacked: whether the answer would fit beside the control
    // is not known until it comes, and a row that moved when it did would move the rows below it while the panel slides in.
    let beside = need > 0.0 && r.detail_lines <= 1 && label_w.max(detail_w) + gap + need <= width - text_x - pad;
    let text_w = (width - text_x - pad - if trail_w > 0.0 { trail_w + gap } else { 0.0 } - if beside { need + gap } else { 0.0 }).max(1.0);
    let shown_detail = if detail_w > text_w { r.detail.replace(" \u{b7} ", "\n") } else { r.detail.clone() };
    let label = wrap::lines(kit, label_style, &r.label, text_w, 12);
    let detail = if r.detail.is_empty() { Vec::new() } else { wrap::lines(kit, caption_style, &shown_detail, text_w, 12) };
    let words_h = label.len() as f32 * label_line + detail.len() as f32 * caption_line;
    // a row whose second line is an answer that arrives later keeps its lines, so the answer changes no row's height
    let kept = if r.detail_lines > 1 && !r.detail.is_empty() { label.len() as f32 * label_line + f32::from(r.detail_lines) * caption_line } else { 0.0 };
    let text_h = words_h.max(kept);
    let stacked = below_h > 0.0 && !beside;
    let h = if stacked {
        d.vpad + text_h + kit.space(2) + below_h + d.vpad
    } else {
        d.row.max(d.vpad + text_h.max(tile).max(trail_h).max(if beside { below_h } else { 0.0 }) + d.vpad)
    };
    let tile_y = if stacked { d.vpad } else { ((h - tile) / 2.0).round() };
    let words_y = if stacked { d.vpad } else { ((h - words_h) / 2.0).round() };
    let below = below_value.map(|value| {
        let (x, y, w) =
            if beside { (width - pad - need, ((h - below_h) / 2.0).round(), need) } else { (text_x, d.vpad + text_h + kit.space(2), width - text_x - pad) };
        Below { need, h: below_h, value, frame: Frame::new(x, y, w, below_h) }
    });
    RowLayout {
        id: r.id.clone(),
        kind: r.kind,
        icon: r.icon.clone(),
        h,
        stacked,
        beside,
        tile: Frame::new(pad, tile_y, tile, tile),
        words: Frame::new(text_x, words_y, text_w, words_h),
        label,
        detail,
        trail_at: (width - pad - trail_w, ((h - trail_h) / 2.0).round()),
        trail,
        below,
        level: None,
    }
}

/// The head of the edit list and the PIN pad: the title in lines, the hints of what the keys do beside it while both fit on a line, else
/// under it (a large text size). The list's own header is the signal row.
#[derive(Clone, Debug, PartialEq)]
pub struct HeadLayout {
    pub title: Vec<String>,
    pub title_w: f32,
    pub hints: Vec<Hint>,
    pub hints_at: (f32, f32),
    pub below: bool,
    pub h: f32,
}

pub fn head_layout(kit: &mut Kit, v: &View, inner: f32) -> HeadLayout {
    let title_style = role_style(kit, TypeRole::Title, Some(ui::text::Weight::SemiBold), kit.ui.look.ink(), Align::Left);
    let title_line = kit.line(TypeRole::Title);
    let one_line = width_of(kit, title_style, &v.title);
    let gap = kit.space(4);
    let hinted = v.editing || !v.hints_head.is_empty();
    let (side_w, side_h) = if hinted {
        (super::ui::hints_width(kit, &v.hints_head, TypeRole::Label, kit.space(5)), crate::kit::hint::glyph_side(kit, TypeRole::Label) as f32)
    } else {
        (0.0, 0.0)
    };
    let below = side_w > 0.0 && !v.title.is_empty() && one_line + side_w + gap > inner;
    let title_w = if below || side_w == 0.0 || v.title.is_empty() { inner } else { inner - side_w - gap };
    let title = if v.title.is_empty() { Vec::new() } else { wrap::lines(kit, title_style, &v.title, title_w, 3) };
    let title_h = title.len() as f32 * title_line;
    let h = if side_w == 0.0 {
        title_h
    } else if below {
        title_h + side_h
    } else {
        title_h.max(side_h)
    };
    let hints_at = if !hinted {
        (0.0, 0.0)
    } else if below {
        (0.0, title_h)
    } else {
        (inner - side_w, ((title_h.min(title_line) - side_h) / 2.0).round().max(0.0))
    };
    HeadLayout { title, title_w, hints: if hinted { v.hints_head.clone() } else { Vec::new() }, hints_at, below, h }
}

/// Where the parts of an edit row go (relative to the row), and how tall every row is.
#[derive(Clone, Debug, PartialEq)]
pub struct EditMetrics {
    pub row_h: f32,
    /// The marks (up, down, remove) are under the words, not beside them: at a text size where the names would be cut beside them.
    pub stacked: bool,
    pub tile_side: f32,
    pub words_x: f32,
    pub words_y: f32,
    pub words_w: f32,
    /// The most lines a detail takes (stacked rows give a long one a second line).
    pub detail_lines: usize,
    pub mark: f32,
    pub grip_w: f32,
    pub grip_x: f32,
    pub grip_y: f32,
}

/// The edit list's rows: an icon tile, the name (and what it says under it) and the three marks. Beside the words while every name and every
/// line under it fits there, else under them with the words given the row's width: a large text size grows every row alike and no name is cut
/// off (an elision is the last resort, for a name that is longer than the row itself).
pub fn edit_metrics(kit: &mut Kit, area_w: f32, texts: &[(&str, &str)]) -> EditMetrics {
    let tile_side = (kit.tokens.target * 0.75).round();
    let words_x = kit.space(3) + tile_side + kit.space(4);
    let mark = tile_side;
    let grip_w = 3.0 * mark + 2.0 * kit.space(1);
    let beside_w = area_w - words_x - grip_w - 2.0 * kit.space(3);
    let (label, detail) =
        (role_style(kit, TypeRole::Label, None, kit.ui.look.ink(), Align::Left), role_style(kit, TypeRole::Caption, None, kit.ui.look.ink2(), Align::Left));
    let fits = texts.iter().all(|(l, d)| width_of(kit, label, l) <= beside_w && (d.is_empty() || width_of(kit, detail, d) <= beside_w));
    let (label_line, caption_line) = (kit.line(TypeRole::Label), kit.line(TypeRole::Caption));
    let two_lines = (kit.tokens.row * 0.95).round().max(label_line + caption_line + kit.space(4));
    if fits {
        return EditMetrics {
            row_h: two_lines,
            stacked: false,
            tile_side,
            words_x,
            words_y: 0.0,
            words_w: beside_w,
            detail_lines: 1,
            mark,
            grip_w,
            grip_x: area_w - kit.space(3) - grip_w,
            grip_y: ((two_lines - mark) / 2.0).round(),
        };
    }
    // the marks take a line of their own at the foot of the row, at its right; a detail longer than the words' room goes on to a second line
    let top = kit.space(2);
    let words_w = area_w - words_x - kit.space(3);
    let detail_lines = texts.iter().map(|(_, d)| if d.is_empty() { 1 } else { wrap::lines(kit, detail, d, words_w, 2).len() }).max().unwrap_or(1);
    let row_h = (top + label_line + caption_line * detail_lines as f32 + kit.space(1) + mark + top).ceil().max(two_lines);
    EditMetrics {
        row_h,
        stacked: true,
        tile_side,
        words_x,
        words_y: top,
        words_w,
        detail_lines,
        mark,
        grip_w,
        grip_x: area_w - kit.space(3) - grip_w,
        grip_y: row_h - top - mark,
    }
}

/// The strip of profiles above the list.
#[derive(Clone, Debug, PartialEq)]
pub struct StripLayout {
    pub cells: Vec<Frame>,
    pub avatar: f32,
    /// Above the avatar and below the name.
    pub pad: f32,
    pub h: f32,
}

/// A profile's avatar in the strip: 1.5 times the 0.875 of a touch target it was, 84 px at the shipped 64.
pub fn avatar_side(kit: &Kit) -> f32 {
    (kit.tokens.target * 0.875 * 1.5).round()
}

pub fn strip_layout(kit: &Kit, n: usize, inner: f32, d: Density) -> StripLayout {
    let gap = d.strip;
    let n_f = n.max(1) as f32;
    let cell_w = ((inner - gap * (n_f - 1.0)) / n_f).floor().min(120.0);
    let total = cell_w * n_f + gap * (n_f - 1.0);
    let x0 = ((inner - total) / 2.0).floor();
    let h = gap + avatar_side(kit) + kit.space(1) + kit.line(TypeRole::Label) + gap;
    StripLayout { cells: (0..n).map(|i| Frame::new(x0 + i as f32 * (cell_w + gap), 0.0, cell_w, h)).collect(), avatar: avatar_side(kit), pad: gap, h }
}

/// The PIN pad in place: an avatar and the name, four dots, what happened, and twelve keys.
#[derive(Clone, Debug, PartialEq)]
pub struct PadLayout {
    pub avatar: Frame,
    pub name: Frame,
    pub dots: Vec<Frame>,
    pub note: Frame,
    pub cells: Vec<Frame>,
    pub bottom: f32,
}

/// `avail` is how tall the room under the head is: the keys give way to it (never below a label and a hair of air), and when the words above
/// them still take too much (large text) the avatar is left out, since the name says who it is.
pub fn pad_layout(kit: &Kit, inner: f32, avail: f32) -> PadLayout {
    let s1 = kit.space(1);
    let gap = kit.space(3);
    let name_h = kit.line(TypeRole::Title);
    let d = 28.0;
    let note_h = kit.line(TypeRole::Caption);
    let ch_nominal = kit.tokens.target.max(kit.line(TypeRole::Label) + 2.0 * kit.space(2)).ceil();
    let ch_least = (kit.line(TypeRole::Label) + 2.0 * s1).ceil();
    let words = name_h + kit.space(3) + d + kit.space(3) + note_h + kit.space(4);
    let keys = |ch: f32| 4.0 * ch + 3.0 * gap;
    let mut av = (kit.tokens.target * 1.125).round();
    let mut ch = ch_nominal;
    if av + s1 + words + keys(ch) > avail {
        ch = ((avail - av - s1 - words - 3.0 * gap) / 4.0).floor().clamp(ch_least, ch_nominal);
    }
    if av + s1 + words + keys(ch) > avail {
        av = 0.0;
        ch = ((avail - words - 3.0 * gap) / 4.0).floor().clamp(ch_least, ch_nominal);
    }
    let mut y = 0.0;
    let avatar = Frame::new(((inner - av) / 2.0).round(), y, av, av);
    if av > 0.0 {
        y += av + s1;
    }
    let name = Frame::new(0.0, y, inner, name_h);
    y += name_h + kit.space(3);
    let dgap = kit.space(4);
    let dots_w = 4.0 * d + 3.0 * dgap;
    let dots = (0..4).map(|i| Frame::new(((inner - dots_w) / 2.0).round() + i as f32 * (d + dgap), y, d, d)).collect();
    y += d + kit.space(3);
    let note = Frame::new(0.0, y, inner, note_h);
    y += note.h + kit.space(4);
    let cw = ((inner - 2.0 * gap) / 3.0).floor();
    let x0 = ((inner - (3.0 * cw + 2.0 * gap)) / 2.0).floor();
    let cells: Vec<Frame> = (0..12).map(|i| Frame::new(x0 + (i % 3) as f32 * (cw + gap), y + (i / 3) as f32 * (ch + gap), cw, ch)).collect();
    let bottom = y + keys(ch);
    PadLayout { avatar, name, dots, note, cells, bottom }
}

/// The card beside the sheet: 48 px from it, level with the second row of the head. `h` is as tall as its content.
pub fn popup_x(kit: &Kit) -> f32 {
    let (s, room) = (sheet(), SHEET_W + kit.space(8) + kit.space(2));
    // at the left of the sheet; at its right where the sheet is against the left margin and the left has no room
    if s.x - room >= EDGE_X { s.x - room } else { s.right() + kit.space(8) + kit.space(2) }
}

pub fn popup_y() -> f32 {
    sheet().y + 81.0
}

#[derive(Clone, Debug, PartialEq)]
pub struct PopupLayout {
    pub frame: Frame,
    pub title: Vec<String>,
    pub title_w: f32,
    pub text: Vec<String>,
    pub options: Vec<Frame>,
    pub body_y: f32,
    /// The options are taller than the room the card has (a long list at a large text size): the card is as tall as the screen allows and the
    /// options move in a window of it.
    pub scroll: Option<PopupScroll>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PopupScroll {
    /// Where the options show, on the screen.
    pub window: Frame,
    /// How tall the options are together, from the window's top.
    pub content_h: f32,
    /// Each option's top from the window's top.
    pub tops: Vec<f32>,
}

impl PopupLayout {
    /// The card rises to the top of the safe area and fills the room to `limit`; the options go in a window of what is under its words.
    fn scroll_options(&mut self, kit: &Kit, limit: f32) {
        let (Some(first), Some(last)) = (self.options.first(), self.options.last()) else { return };
        let content_h = last.y + last.h - first.y;
        self.frame.y = POPUP_EDGE;
        self.frame.h = limit - POPUP_EDGE;
        let window = Frame::new(self.frame.x + first.x, self.frame.y + first.y, first.w, (self.frame.h - first.y - kit.space(5)).max(1.0));
        self.scroll = Some(PopupScroll { window, content_h, tops: self.options.iter().map(|o| o.y - first.y).collect() });
    }
}

/// The card keeps this far from the top and bottom of the screen (the safe area).
const POPUP_EDGE: f32 = 54.0;

/// The card beside the sheet. When its content is taller than the room (a list of options at large text) it rises to the top of the safe area,
/// then gives up lines of its explanation one at a time; it never leaves the screen for a list of up to seven or eight options. A list too
/// long to fit even then scrolls, and since scrolling makes the room, the explanation is shown whole.
pub fn popup_layout(kit: &mut Kit, p: &PopupView) -> PopupLayout {
    const WHOLE: usize = 6;
    let limit = 1080.0 - POPUP_EDGE;
    let place = |l: &mut PopupLayout| {
        if l.frame.y + l.frame.h > limit {
            l.frame.y = (limit - l.frame.h).max(POPUP_EDGE);
        }
        l.frame.y + l.frame.h <= limit
    };
    let mut text_max = WHOLE;
    loop {
        let mut l = popup_layout_with(kit, p, text_max);
        if place(&mut l) {
            return l;
        }
        if text_max == 1 || l.text.is_empty() {
            let mut l = if text_max == WHOLE { l } else { popup_layout_with(kit, p, WHOLE) };
            place(&mut l);
            l.scroll_options(kit, limit);
            return l;
        }
        text_max -= 1;
    }
}

fn popup_layout_with(kit: &mut Kit, p: &PopupView, text_max: usize) -> PopupLayout {
    let pad = kit.space(6);
    let w = SHEET_W;
    let body_w = w - 2.0 * pad;
    let ink = kit.ui.look.ink();
    let title_style = role_style(kit, TypeRole::Title, Some(ui::text::Weight::SemiBold), ink, Align::Left);
    let caption_style = role_style(kit, TypeRole::Caption, None, kit.ui.look.ink2(), Align::Left);
    let PopupView::Pick { title: title_s, text: text_s, options: opts, .. } = p;
    let title_w = body_w;
    let title = wrap::lines(kit, title_style, title_s, title_w, 1);
    let title_h = kit.line(TypeRole::Title);
    let text = if text_s.is_empty() { Vec::new() } else { wrap::lines(kit, caption_style, text_s, body_w, text_max) };
    let gap = kit.space(3);
    let mut y = pad + title_h + gap;
    if !text.is_empty() {
        y += text.len() as f32 * kit.line(TypeRole::Caption) + gap;
    }
    let body_y = y;
    let label_style = role_style(kit, TypeRole::Label, Some(ui::text::Weight::SemiBold), ink, Align::Left);
    let mut options = Vec::new();
    for o in opts {
        let x = kit.space(4) + if o.icon.is_empty() { 0.0 } else { 28.0 + kit.space(4) };
        let lines = wrap::lines(kit, label_style, &o.label, body_w - x - 120.0, 4);
        let h = 72f32.max(lines.len() as f32 * kit.line(TypeRole::Label) + kit.space(4));
        options.push(Frame::new(pad, y, body_w, h));
        y += h + kit.space(1);
    }
    y -= if opts.is_empty() { 0.0 } else { kit.space(1) };
    let h = y + kit.space(5);
    let frame = Frame::new(popup_x(kit), popup_y(), w, h);
    PopupLayout { frame, title, title_w, text, options, body_y, scroll: None }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::panels::quick::{DisplayInfo, VideoInfo};

    fn roomy_row(kit: &mut Kit, r: &Row, width: f32) -> RowLayout {
        let d = Density::roomy(kit);
        row_layout(kit, r, width, d)
    }
    use crate::kit::testkit;
    use crate::panels::quick::tiles::Kind;

    fn row(kind: Kind) -> Row {
        let mut r = tiles_row("picture", kind);
        r.label = "Picture mode".into();
        r
    }

    fn tiles_row(id: &str, kind: Kind) -> Row {
        let env = crate::panels::env::Env::new(serde_json::json!({}));
        let mut r = crate::panels::quick::tiles::tiles(&env).remove(0);
        r.id = id.into();
        r.kind = kind;
        r
    }

    /// The owner's tiles (picture, receiver, sleep, do-not-disturb, OLED brightness with Auto) as the panel builds them.
    fn owner_rows() -> Vec<Row> {
        let env = crate::panels::env::Env::new(serde_json::json!({}));
        let mut all = crate::panels::quick::tiles::tiles(&env);
        all.extend(crate::panels::quick::tiles::extras(&env));
        ["picture", "receiver", "sleep", "dnd", "oled"].iter().map(|id| all.iter().find(|r| r.id == *id).cloned().expect("a tile")).collect()
    }

    /// At 100 % text the owner's tiles, the strip, the header and the foot fit the sheet without scrolling, over an app and over Home (where the
    /// sheet hangs from the gear); the compact spacing is what makes them fit (at 200 % text the rows wrap to about twice the sheet's height and
    /// the list scrolls by whole rows instead).
    #[test]
    fn the_owners_tiles_fit_the_sheet_without_scrolling_at_100_percent() {
        let over_home = dropdown_to_foot([1700.0, 8.0, 64.0, 64.0], SHEET_W, 8.0, 40.0).h;
        let (_h, mut kit) = testkit::kit(1.0);
        let rows = owner_rows();
        let inner = SHEET_W - 2.0 * kit.space(6);
        let signal = signal_layout(&mut kit, &[ChipFace::Size("4K".into()), ChipFace::Rate("24 fps".into()), ChipFace::Sync("120 Hz".into())], inner);
        let head_h = signal.chip_h;
        let d = Density::compact(&kit);
        let layouts: Vec<RowLayout> = rows.iter().map(|r| row_layout(&mut kit, r, inner, d)).collect();
        let h = stack_h(&kit, d, head_h, strip_layout(&kit, 4, inner, d).h, content_h(&layouts, d.gap), foot_h(&kit, false));
        assert!(h <= over_home.min(SHEET_H), "{h} against {over_home} over Home and {SHEET_H} over an app");
    }

    #[test]
    fn the_sheet_is_560_wide_40_from_the_right_edge_and_56_from_the_top_and_bottom() {
        let s = sheet();
        assert_eq!((s.x, s.y, s.w, s.h), (1320.0, 56.0, 560.0, 968.0));
        assert_eq!(TRAVEL, 600.0);
    }

    #[test]
    fn a_stepper_whose_words_and_value_fit_side_by_side_sits_at_the_right_else_on_a_line_of_its_own() {
        let (_h, mut kit) = testkit::kit(1.0);
        let mut r = row(Kind::Stepper);
        r.options = vec!["Filmmaker".into(), "Cinema".into()];
        r.index = Some(1);
        r.detail = String::new();
        let beside = roomy_row(&mut kit, &r, 512.0);
        assert!(beside.beside && !beside.stacked, "a short name leaves room for the control");
        assert_eq!(beside.h, 80.0, "the row's own height");
        let b = beside.below.as_ref().unwrap();
        assert_eq!(b.frame.x + b.frame.w, 512.0 - 12.0, "at the row's right inside its padding");
        r.detail = "HDMI 1 \u{b7} Dolby Vision".into();
        let stacked = roomy_row(&mut kit, &r, 512.0);
        assert!(stacked.stacked && !stacked.beside, "the long second line pushes the control down");
        let b = stacked.below.as_ref().unwrap();
        assert_eq!((b.frame.x, b.frame.w), (76.0, 512.0 - 76.0 - 12.0), "under the words, as wide as they are");
        assert!(stacked.h > 130.0, "{}", stacked.h);
        assert_eq!(b.frame.y, 12.0 + kit.line(TypeRole::Label) + kit.line(TypeRole::Caption) + 8.0);
    }

    #[test]
    fn the_receivers_row_keeps_two_lines_for_its_answer_so_the_answer_changes_no_height() {
        let (_h, mut kit) = testkit::kit(1.0);
        let mut r = row(Kind::Nudge);
        r.id = "receiver".into();
        r.label = "Denon receiver".into();
        r.detail_lines = 2;
        r.widest = "\u{2212}34.5 dB";
        r.value = "\u{2013}".into();
        r.detail = "Not answering".into();
        let silent = roomy_row(&mut kit, &r, 512.0);
        r.detail = "TV Audio \u{b7} Dolby Surround".into();
        r.value = "-34.5 dB".into();
        let answered = roomy_row(&mut kit, &r, 512.0);
        assert_eq!(silent.h, answered.h, "the same two lines either way");
        assert!(silent.stacked && answered.stacked, "a row that waits for an answer is stacked whatever the answer says");
        assert_eq!(silent.below.as_ref().map(|b| b.need), answered.below.as_ref().map(|b| b.need), "the control is sized to the widest value");
    }

    #[test]
    fn a_second_line_that_does_not_fit_breaks_at_its_dots_and_a_toggle_and_a_chip_sit_at_the_right() {
        let (_h, mut kit) = testkit::kit(1.0);
        let mut toggle = tiles_row("plugin.ambient.ambient", Kind::Toggle);
        toggle.label = "Ambient light".into();
        toggle.detail = "Follows the picture \u{b7} 70% of full brightness".into();
        let t = roomy_row(&mut kit, &toggle, 512.0);
        assert_eq!(t.trail, Trail::Toggle);
        assert_eq!(t.trail_at.0, 512.0 - 12.0 - 84.0);
        assert!(t.detail.len() >= 2 && t.detail[0] == "Follows the picture", "{:?}", t.detail);
        assert!(t.words.w <= 512.0 - 76.0 - 12.0 - 84.0 - 16.0 + 0.5, "the words give the toggle its room");
        let mut ai = tiles_row("ai", Kind::Value);
        ai.chip = true;
        ai.chevron = false;
        ai.value = "On".into();
        ai.tone = "positive";
        let a = roomy_row(&mut kit, &ai, 512.0);
        assert!(matches!(a.trail, Trail::Chip { .. }));
    }

    #[test]
    fn at_200_percent_every_row_grows_and_nothing_is_cut() {
        let (_h, mut kit1) = testkit::kit(1.0);
        let (_h2, mut kit2) = testkit::kit(2.0);
        let mut r = row(Kind::Toggle);
        r.label = "Magic Remote pointer".into();
        r.detail = "Speakers and headphones".into();
        let a = roomy_row(&mut kit1, &r, 512.0);
        let b = roomy_row(&mut kit2, &r, 512.0);
        assert!(b.h > a.h, "{} against {}", b.h, a.h);
        assert!(b.label.len() > 1, "the name wraps at 200 %: {:?}", b.label);
        assert!(b.words.w >= 100.0);
    }

    /// The owner's signal: Dolby Vision, 4K, 23.976 fps, 120 Hz and an input's VRR, as the panel's view says it.
    fn full_signal() -> Vec<ChipFace> {
        let video = VideoInfo { width: Some(3840), height: Some(2160), fps: Some(23.976), range: Some("dolby-vision"), vrr: true };
        signal_faces(Some(video), DisplayInfo::Hz(120))
    }

    fn marked(scale: f32) -> Kit {
        let (h, mut kit) = testkit::kit(scale);
        std::mem::forget(h);
        kit.marks = crate::kit::logo::load_all(&testkit::module_dir().join("icons/video"), &crate::kit::logo::VIDEO_MARKS);
        kit
    }

    #[test]
    fn the_list_has_no_title_and_its_header_is_the_chips_alone_from_the_left() {
        for scale in [1.0, 2.0] {
            let (_h, mut kit) = testkit::kit(scale);
            let env = crate::panels::env::Env::new(serde_json::json!({}));
            let q = crate::panels::quick::Quick::new();
            let mut v = q.view(&env, 1_761_000_000_000);
            v.clock = "9:52 PM".into();
            let head = head_layout(&mut kit, &v, 512.0);
            assert!(head.title.is_empty() && !head.below && head.h == 0.0 && head.hints.is_empty(), "the time is not in the head: {head:?}");
            let s = signal_layout(&mut kit, &full_signal(), 512.0);
            assert!(s.chips.iter().all(|c| c.frame.h == s.chip_h && c.frame.y == 0.0 && c.frame.x + c.frame.w <= 512.0), "{scale}: one row, inside the sheet");
            assert_eq!(s.chips[0].frame.x, 0.0, "from the content edge");
            let empty = signal_layout(&mut kit, &[], 512.0);
            assert_eq!(empty.chip_h, s.chip_h, "{scale}: with or without a reading the rows under the header stand where they stood");
        }
    }

    #[test]
    fn the_dolby_vision_4k_frame_rate_and_refresh_badges_all_fit_the_header_row_at_the_sheets_width() {
        let mut kit = marked(1.0);
        let inner = SHEET_W - 2.0 * kit.space(6);
        let video = VideoInfo { width: Some(3840), height: Some(2160), fps: Some(23.976), range: Some("dolby-vision"), vrr: false };
        let faces = signal_faces(Some(video), DisplayInfo::Hz(120));
        assert_eq!(faces.len(), 4, "{faces:?}");
        let s = signal_layout(&mut kit, &faces, inner);
        assert_eq!(s.chips.iter().map(|c| c.face.clone()).collect::<Vec<_>>(), faces, "nothing is given up when everything fits");
        assert!(s.chips.iter().all(|c| c.frame.y == 0.0), "one line");
        for pair in s.chips.windows(2) {
            assert!(pair[1].frame.x >= pair[0].frame.right(), "no overlap: {pair:?}");
        }
        assert!(s.chips.last().unwrap().frame.right() <= inner, "inside the row");
    }

    #[test]
    fn a_row_too_narrow_gives_up_vrr_then_the_refresh_then_the_frame_rate_and_keeps_the_range_and_size_to_the_last() {
        let mut kit = marked(1.0);
        let faces = full_signal();
        let wide = signal_layout(&mut kit, &faces, 4000.0);
        let full = wide.chips.last().unwrap().frame.right();
        let (mut last_len, mut seen) = (faces.len(), Vec::new());
        let mut inner = full;
        while inner > 60.0 {
            let s = signal_layout(&mut kit, &faces, inner);
            let mut kept: Vec<u8> = s.chips.iter().map(|c| c.face.drop_rank()).collect();
            kept.sort_unstable();
            assert_eq!(kept, (0..kept.len() as u8).collect::<Vec<_>>(), "only the least important go, at {inner}: {kept:?}");
            assert!(s.chips.len() <= last_len, "a narrower row never brings one back");
            assert!(s.chips.iter().all(|c| c.frame.y == 0.0), "never a second line");
            assert!(s.chips.last().is_none_or(|c| c.frame.right() <= inner), "inside the row at {inner}");
            for pair in s.chips.windows(2) {
                assert!(pair[1].frame.x >= pair[0].frame.right(), "no overlap at {inner}");
            }
            if seen.last() != Some(&kept.len()) {
                seen.push(kept.len());
            }
            last_len = s.chips.len();
            inner -= 4.0;
        }
        assert_eq!(seen, vec![5, 4, 3, 2, 1], "every step down was a single chip, in the order of the ranks");
        let narrow = signal_layout(&mut kit, &faces, 60.0);
        assert!(matches!(narrow.chips[0].face, ChipFace::Mark("dolby-vision")), "the range is the last to go: {:?}", narrow.chips);
    }

    #[test]
    fn a_refresh_that_is_not_known_has_no_chip_and_a_known_one_is_all_there_is_to_say() {
        let video = VideoInfo { width: Some(1920), height: Some(1080), fps: Some(24.0), range: None, vrr: false };
        assert_eq!(signal_faces(Some(video), DisplayInfo::Unavailable), [ChipFace::Size("1080p".into()), ChipFace::Rate("24 fps".into())]);
        assert_eq!(signal_faces(None, DisplayInfo::Hz(120)), [ChipFace::Sync("120 Hz".into())]);
        assert!(signal_faces(None, DisplayInfo::Unavailable).is_empty());
    }

    #[test]
    fn the_time_stands_at_the_foots_right_edge_on_the_buttons_row_and_never_over_the_button() {
        for scale in [1.0, 1.5, 2.0] {
            let (_h, mut kit) = testkit::kit(scale);
            let inner = SHEET_W - 2.0 * kit.space(6);
            let f = foot_layout(&mut kit, inner, "2:38 PM");
            let Some(clock) = f.clock else {
                assert!(scale > 1.0, "at the shipped size the time always fits");
                assert_eq!(f.button.w, inner, "no room for the time: the button keeps the row");
                continue;
            };
            assert_eq!(clock.right(), inner, "{scale}: aligned to the inner right edge");
            assert!(f.button.right() <= clock.x, "{scale}: the button ends before the time starts");
            assert!(f.button.w >= crate::kit::button::Button::width_for(&mut kit, ALL_SETTINGS, true), "{scale}: the button keeps its label");
            assert!(clock.y >= 0.0 && clock.y + clock.h <= f.button.h, "{scale}: on the button's row");
            assert_eq!(foot_layout(&mut kit, inner, "").button, Frame::new(0.0, 0.0, inner, f.button.h), "no time: the whole row is the button's");
        }
        let (_h, mut kit) = testkit::kit(1.0);
        assert!(foot_layout(&mut kit, SHEET_W - 48.0, "9:52 PM").clock.is_some());
    }

    #[test]
    fn the_strip_centres_its_cells_and_the_pad_has_four_dots_and_twelve_keys_three_by_four() {
        let (_h, kit) = testkit::kit(1.0);
        let s = strip_layout(&kit, 2, 512.0, Density::roomy(&kit));
        assert_eq!(s.cells.len(), 2);
        assert_eq!(s.cells[0].w, 120.0);
        assert_eq!(s.cells[0].x + (s.cells[1].x + s.cells[1].w), 512.0, "centred");
        let six = strip_layout(&kit, 6, 512.0, Density::roomy(&kit));
        assert!(six.cells[5].x + six.cells[5].w <= 512.0 + 0.5);
        let p = pad_layout(&kit, 512.0, 840.0);
        assert_eq!((p.dots.len(), p.cells.len()), (4, 12));
        assert!(p.cells[0].w > 150.0 && p.cells[0].h >= 64.0);
        assert!(p.cells[11].y > p.cells[0].y && p.cells[1].x > p.cells[0].x);
        assert!(p.bottom < 840.0, "the pad fits the sheet: {}", p.bottom);
        let (_h2, big) = testkit::kit(2.0);
        let squeezed = pad_layout(&big, 512.0, 640.0);
        assert!(squeezed.bottom <= 640.0, "and at 200 % in the room the sheet leaves: {}", squeezed.bottom);
        assert!(squeezed.cells[0].h >= big.line(TypeRole::Label), "the keys keep room for their digit");
    }

    #[test]
    fn the_card_sits_48_px_from_the_sheet_and_is_as_tall_as_its_options() {
        let (_h, mut kit) = testkit::kit(1.0);
        let pick = PopupView::Pick {
            title: "Picture mode".into(),
            text: "How the picture looks.".into(),
            options: (0..7)
                .map(|i| super::super::quick::OptionView { label: format!("Mode {i}"), icon: "image".into(), detail: String::new(), current: i == 1, enabled: true })
                .collect(),
            index: 1,
        };
        let q = popup_layout(&mut kit, &pick);
        assert_eq!((q.frame.x, q.frame.y, q.frame.w), (712.0, 137.0, 560.0));
        assert_eq!(q.frame.x + q.frame.w + 48.0, sheet().x, "48 px from the sheet");
        assert_eq!(q.options.len(), 7);
        assert!(q.options[0].h >= 72.0);
        assert!(q.frame.y + q.frame.h < 1080.0 - 48.0, "inside the screen: {}", q.frame.h);
    }

    #[test]
    fn the_pick_card_stays_inside_the_screen_at_200_percent() {
        let (_h, mut kit) = testkit::kit(2.0);
        let pick = PopupView::Pick {
            title: "Picture mode".into(),
            text: "How the picture looks. Each input keeps its own.".into(),
            options: (0..7)
                .map(|i| super::super::quick::OptionView { label: format!("Mode {i}"), icon: "image".into(), detail: String::new(), current: i == 1, enabled: true })
                .collect(),
            index: 1,
        };
        let q = popup_layout(&mut kit, &pick);
        assert!(q.frame.y + q.frame.h <= 1080.0 - 54.0, "inside the screen: {:?}", q.frame);
    }

    #[test]
    fn a_list_that_scrolls_keeps_its_whole_explanation() {
        let (_h, mut kit) = testkit::kit(1.0);
        let text = "How the picture looks. Each input keeps its own.";
        let pick = PopupView::Pick {
            title: "Picture mode".into(),
            text: text.into(),
            options: (0..11)
                .map(|i| super::super::quick::OptionView { label: format!("Mode {i}"), icon: "image".into(), detail: String::new(), current: i == 1, enabled: true })
                .collect(),
            index: 1,
        };
        let q = popup_layout(&mut kit, &pick);
        assert!(q.scroll.is_some(), "eleven modes scroll");
        assert_eq!(q.text.join(" "), text);
    }
}
