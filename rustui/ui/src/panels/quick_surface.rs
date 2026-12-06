//! The quick panel drawn (`docs/mocks/10-quick-panel`, `29-qp-*`): the sheet docked to the right edge on glass, its head, the profiles'
//! strip, the rows of tiles in a window that scrolls by whole rows on the focus's spring, "All settings" under them and the glyphs of what
//! the keys do; the PIN pad in place of the list; the edit list with its move and remove marks; and the card beside the sheet (a value
//! picker, a slider, the tiles to add). The layers hang under one root that slides in from the right edge on a track of the compositor's
//! ([`Root`]); the dim behind them is a layer of its own. Every focusable is registered with the shared engine (its own scope, a modal one
//! while the panel is up), so the focus moves with the flowing lift, the pointer's hover is a cue and its click is the act.
//!
//! The model decides where the focus is; this follows it. What changes without changing the layout (a stepper's value, a switch, the PIN's
//! dots, the card's slider, the clock) is changed in place; what changes the layout builds the panel's content again under the same root.

use super::life::Phase;
use super::quick::tiles::{self, Row};
use super::quick::{EditView, Focus, Hit, PadView, Person, PopupView, Target, View};
use super::quick_layout::{self as lay, ChipFace, PopupLayout, RowLayout, SignalLayout, Trail};
use super::stage::{Stage, Touch};
use super::ui::{Arrive, Line, Scroll, WordLine, Words, hints_width};
use crate::kit::avatar::{self, Who};
use crate::kit::button::{Button, Place, Spec, Tone};
use crate::kit::focus::{Id, Region, Scope};
use crate::kit::hint::{HintRow, RowAt, glyph_side};
use crate::kit::icon;
use crate::kit::lint::Lint;
use crate::kit::pane::{Pane, PaneKind};
use crate::kit::pointer::Sample;
use crate::kit::text::{Text, role_style, width_of};
use crate::kit::widgets::{
    Chip, Hover, Lift, Pill, PillState, Plate, Px, Reading, Slider, Spot, Stepper, Toggle, edge as wash_edge, focus_wash, lit_edge, rotate_cw, selected_wash, tile,
};
use crate::kit::viewport::Reach;
use crate::kit::wrap;
use crate::kit::{Engine, Kit};
use compositor_protocol::{Ease, Fill, GroupPose, Props, Shape};
use lumatv_tokens::{Radius, TypeRole};
use serde_json::{Value, json};
use ui::components::{Align, plate};
use ui::geometry::Frame;
use ui::group::Group;
use ui::lucent::palette::PaletteRole;
use ui::scene::{ImageLayer, ShapeLayer};
use ui::text::Weight;

pub const SCOPE: Scope = Scope(200);
pub const POPUP_SCOPE: Scope = Scope(206);
const REGION_STRIP: Region = Region(2001);
const REGION_LIST: Region = Region(2002);
const REGION_FOOT: Region = Region(2003);
const REGION_POPUP: Region = Region(2004);
const REGION_PAD: Region = Region(2005);

/// How long after a scroll starts the rows that do not fit whole are taken away (the spring has landed).
const SETTLE_MS: u64 = 300;
/// The steps of a wrong PIN's shake: how far the dots go to each side and for how long.
const SHAKE: [f32; 6] = [-14.0, 12.0, -9.0, 6.0, -3.0, 0.0];
const SHAKE_STEP_MS: u64 = 50;

fn other(e: ui::error::UiError) -> std::io::Error {
    std::io::Error::other(format!("{e}"))
}

fn release_scope(engine: &mut Engine, scope: Scope) {
    for id in engine.focus.ids_in_scope(scope) {
        engine.focus.unregister(id);
        engine.flow.drop_lift(id);
    }
}

fn zero() -> Frame {
    Frame::new(0.0, 0.0, 0.0, 0.0)
}

enum Ctrl {
    None,
    Toggle(Toggle),
    Chip(#[allow(dead_code)] Chip),
    Value { _text: Option<Line>, _chevron: Option<ImageLayer> },
    Stepper(Stepper),
    Level(Box<LevelCtrl>),
}

/// A level row's controls: the track and its number, the Auto pill and the room's reading.
struct LevelCtrl {
    slider: Slider,
    value: Text,
    pill: Pill,
    room: Reading,
    shown: String,
}

struct RowArt {
    cell: Group,
    plate: Plate,
    _tile: ImageLayer,
    words: Words,
    ctrl: Ctrl,
    layers: usize,
}

struct RowParts {
    id: Id,
    row_id: String,
    art: Option<RowArt>,
    layout: RowLayout,
    top: f32,
    enabled: bool,
    visible: bool,
}

struct ListParts {
    scroll: Scroll,
    rows: Vec<RowParts>,
    tops: Vec<f32>,
    x0: f32,
    reach: Reach,
    settle_due: Option<u64>,
}

struct EditRow {
    id: Id,
    plate: Plate,
    _tile: ImageLayer,
    words: Words,
    grip: ImageLayer,
    marks: [Id; 3],
    top: f32,
}

struct EditParts {
    rows: Vec<EditRow>,
    add_id: Id,
    add_plate: Plate,
    _add: (ShapeLayer, ImageLayer, Words),
    scroll: Scroll,
    tops: Vec<f32>,
    row_h: f32,
    x0: f32,
    grips: Option<(usize, bool, bool)>,
    /// Where the three marks of a row are inside it.
    mark_rel: [Frame; 3],
}

struct StripCell {
    id: Id,
    plate: Plate,
    _avatar: ImageLayer,
    _name: Words,
}

enum PadFace {
    Words(#[allow(dead_code)] Words),
    Icon(#[allow(dead_code)] ImageLayer),
}

struct PadCell {
    id: Id,
    plate: Plate,
    _base: ShapeLayer,
    _face: PadFace,
    frame: Frame,
}

struct PadParts {
    _avatar: Option<ImageLayer>,
    _name: Words,
    dots: Vec<(ShapeLayer, Frame)>,
    filled: usize,
    note: Words,
    cells: Vec<PadCell>,
    shake: u32,
}

struct Foot {
    button: Button,
    /// The time, at the foot's right on the button's row.
    clock: Option<Words>,
    _hints: Vec<HintRow>,
}

struct Head {
    title: Words,
    _hints: Vec<HintRow>,
}

struct Built {
    sig: String,
    _pane: Pane,
    head: Head,
    strip: Vec<StripCell>,
    list: Option<ListParts>,
    edit: Option<EditParts>,
    pad: Option<PadParts>,
    foot: Option<Foot>,
    signal: Option<Signal>,
}

/// The signal line's chips under the head, made again on their own when what they say changes (the measured refresh, a stream's ramp).
struct Signal {
    at: (f32, f32),
    faces: Vec<ChipFace>,
    chips: Vec<SignalParts>,
}

struct SignalParts {
    _plate: ShapeLayer,
    /// The words and the part of the chip they are centred in (beside the sync glyph).
    words: Option<(Words, Frame)>,
    _art: Option<ImageLayer>,
}

/// The kit's generation, the text size, the width the row has and the chips' faces.
type SignalKey = (u64, u32, u32, Vec<ChipFace>);

struct PickRow {
    plate: Plate,
    _icon: Option<ImageLayer>,
    _words: Words,
    _detail: Option<Words>,
    _tick: Option<ImageLayer>,
}

struct PopupBuilt {
    sig: String,
    _group: Option<Group>,
    _pane: Pane,
    _title: Words,
    _text: Option<Words>,
    rows: Vec<PickRow>,
    layout: PopupLayout,
    /// The options' window, when they are taller than the card can be.
    scroll: Option<Scroll>,
}

/// The rows as they were measured and wrapped, for the data and the kit they were measured with: the rows are laid out again only when one of those changes.
struct RowCache {
    generation: u64,
    text_scale: u32,
    width: u32,
    rows: Vec<Row>,
    /// The sheet's height and whether the rows have it whole at the roomy spacing (else they were laid out compact).
    sheet_h: u32,
    has_strip: bool,
    hints_foot: bool,
    density: lay::Density,
    layouts: Vec<RowLayout>,
    /// The layouts' part of the panel's signature.
    sig: String,
}


pub struct QuickSurface {
    /// The root, the dim, the modal scope, the first focus and the pointer's cue and click.
    stage: Stage,
    built: Option<Built>,
    popup: Option<PopupBuilt>,
    /// The cue over a card's options: the card has a group of its own over the panel's.
    popup_hover: Hover,
    popup_modal: bool,
    shake_due: Option<(u64, usize)>,
    /// A drag on a level row's track: the row and the value last set.
    drag: Option<(usize, f64)>,
    /// The signal line as last laid out, for the kit's generation, the text size and the chips it says: measured again only when one changes.
    signal_layout: Option<(SignalKey, SignalLayout)>,
    row_cache: Option<RowCache>,
}

fn person_who(p: &Person) -> Who {
    Who { initial: p.initial.clone(), colour: p.color.clone(), file: p.avatar_file.clone() }
}

impl QuickSurface {
    /// `z` is the panels' band base.
    pub fn new(z: i32) -> Self {
        Self { stage: Stage::new(z, SCOPE), built: None, popup: None, popup_hover: Hover::new(z + 24), popup_modal: false, shake_due: None, drag: None, signal_layout: None, row_cache: None }
    }

    pub fn is_up(&self) -> bool {
        self.stage.is_up()
    }

    /// The sheet's place while it is built: what the mute mark keeps clear of.
    pub fn sheet(&self) -> Option<Frame> {
        self.built.as_ref().map(|_| lay::sheet())
    }

    // ---- building

    fn signature(kit: &mut Kit, v: &View, rows: &str) -> String {
        let strip: Vec<String> = v.strip.iter().flatten().map(|p| format!("{}/{}/{}/{}/{:?}", p.id, p.name, p.active, p.locked, p.avatar_file)).collect();
        let edit: Vec<String> = v.edit.iter().flat_map(|e| e.rows.iter().map(|r| format!("{}/{}/{}/{}", r.id, r.label, r.detail, r.icon))).collect();
        let head = lay::head_layout(kit, v, lay::SHEET_W - 2.0 * kit.space(6));
        format!(
            "{}|{}|{}|{}|{:?}|{:?}|{}|{}|{:?}|{:?}|{:?}|{}",
            kit.generation(),
            kit.text_scale,
            v.editing,
            v.pad.is_some(),
            strip,
            edit,
            v.hints_foot.len(),
            rows,
            head.title,
            head.below,
            v.pad.as_ref().map(|p| p.pin.name.clone()),
            v.clock.is_empty()
        )
    }

    // the arguments are the places `Spot` names, passed through
    #[allow(clippy::too_many_arguments)]
    fn make_plate(
        kit: &mut Kit,
        engine: &mut Engine,
        parent: &Group,
        id: Id,
        frame: Frame,
        local: Frame,
        region: Region,
        scope: Scope,
        z: i32,
        lift: Lift,
        radius: Radius,
    ) -> std::io::Result<Plate> {
        let r = kit.tokens.radius(radius);
        Plate::new(kit, engine, parent, Spot { id, screen: frame, local, region, scope, z }, lift, r)
    }

    fn level_number(r: &Row) -> f64 {
        r.value.parse().unwrap_or(0.0)
    }

    fn build_level(kit: &mut Kit, r: &Row, lv: &lay::LevelLayout, x: f32, y: f32, z: i32) -> std::io::Result<Ctrl> {
        let at = |f: Frame| Frame::new(x + f.x, y + f.y, f.w, f.h);
        let ink = kit.ui.look.ink();
        let slider = Slider::new(kit, at(lv.slider), z, tiles::LEVEL_FROM, tiles::LEVEL_TO, Self::level_number(r));
        let value = Text::new(kit, at(lv.value), z, role_style(kit, TypeRole::Label, None, ink, Align::Right), &r.value)?;
        let pill = Pill::new(kit, at(lv.auto), z, lay::AUTO, PillState { on: r.on, paused: r.paused, focused: false })?;
        let room = Reading::new(kit, at(lv.room), lv.glyph, z, lay::ROOM_ICON, r.room)?;
        Ok(Ctrl::Level(Box::new(LevelCtrl { slider, value, pill, room, shown: r.value.clone() })))
    }

    fn build_ctrl(kit: &mut Kit, r: &Row, l: &RowLayout, x: f32, y: f32, z: i32) -> std::io::Result<Ctrl> {
        if let Some(lv) = &l.level {
            return Self::build_level(kit, r, lv, x, y, z);
        }
        let ink2 = kit.ui.look.ink2();
        Ok(match &l.trail {
            Trail::None => match &l.below {
                Some(b) => Ctrl::Stepper(Stepper::new(kit, Frame::new(x + b.frame.x, y + b.frame.y, b.frame.w, b.frame.h), z, &b.value, false)?),
                None => Ctrl::None,
            },
            Trail::Toggle => {
                let (w, h) = Toggle::size(kit);
                Ctrl::Toggle(Toggle::new(kit, Frame::new(x + l.trail_at.0, y + l.trail_at.1, w, h), z, r.on))
            }
            Trail::Chip { text, tone, .. } => Ctrl::Chip(Chip::new(kit, x + l.trail_at.0, y + l.trail_at.1, z, text, tone)?),
            Trail::Value { text, text_w, chevron, w, h } => {
                let side = (kit.tokens.target * 0.5).round();
                let line = kit.line(TypeRole::Label);
                let text_line = if *text_w > 0.0 {
                    let style = role_style(kit, TypeRole::Label, None, ink2, Align::Left);
                    Some(Line::new(kit, Frame::new(x + l.trail_at.0, y + l.trail_at.1 + ((h - line) / 2.0).round(), text_w + 2.0, line), z, style, text)?)
                } else {
                    None
                };
                let chev = if *chevron {
                    icon::layer(
                        kit,
                        "chevron-right",
                        side as u32,
                        ink2,
                        z,
                        Props::at(x + l.trail_at.0 + w - side, y + l.trail_at.1 + ((h - side) / 2.0).round()),
                    )?
                } else {
                    None
                };
                Ctrl::Value { _text: text_line, _chevron: chev }
            }
        })
    }

    fn build_list(
        kit: &mut Kit,
        engine: &mut Engine,
        root: &Group,
        rows: &[Row],
        layouts: Vec<RowLayout>,
        window: Frame,
        spacing: f32,
    ) -> std::io::Result<ListParts> {
        let mut tops = Vec::new();
        let mut top = 0.0;
        for l in &layouts {
            tops.push(top);
            top += l.h + spacing;
        }
        let content_h = (top - spacing).max(0.0);
        let reach = Reach::lift(kit, Lift::Row, (window.w, layouts.iter().fold(0.0, |m: f32, l| m.max(l.h))));
        let scroll = Scroll::new(kit, root, window, content_h, reach)?;
        let x0 = window.x;
        let mut parts = Vec::new();
        for (i, (r, l)) in rows.iter().zip(layouts).enumerate() {
            let id = Target::Row(i).id();
            let top = tops[i];
            let local = Frame::new(x0, window.y + top, window.w, l.h);
            let visible = scroll.fits(top, l.h, 0.0);
            engine.focus.register(id, if visible { local } else { zero() }, REGION_LIST, SCOPE);
            engine.focus.set_enabled(id, r.enabled);
            parts.push(RowParts { id, row_id: r.id.clone(), art: None, layout: l, top, enabled: r.enabled, visible });
        }
        Ok(ListParts { scroll, rows: parts, tops, x0, reach, settle_due: None })
    }

    fn build_row(kit: &mut Kit, engine: &mut Engine, scroll: &Scroll, row: &Row, parts: &RowParts, z: i32) -> std::io::Result<RowArt> {
        let scene = kit.ui.scene.clone();
        let before = kit.room().layers;
        let window = scroll.window();
        let (x, y) = (window.x, window.y + parts.top);
        let l = &parts.layout;
        let cell = scene.group(Some(scroll.inner.id()), GroupPose { visible: parts.visible, opacity: if row.enabled { 1.0 } else { kit.tokens.states.disabled_opacity }, ..GroupPose::IDENTITY }).map_err(other)?;
        let ink = kit.ui.look.ink();
        let ink2 = kit.ui.look.ink2();
        let (tile_px, words, ctrl) = scene.adopting(&cell, || -> std::io::Result<_> {
            let tile_px = tile(kit, l.tile.w as u32, &l.icon, false).layer(kit, z + 2, Props::at(x + l.tile.x, y + l.tile.y))?;
            let mut lines: Vec<WordLine> = l.label.iter().map(|t| WordLine::new(t, TypeRole::Label, ink)).collect();
            lines.extend(l.detail.iter().map(|t| WordLine::new(t, TypeRole::Caption, ink2)));
            let words = Words::new(kit, x + l.words.x, y + l.words.y, l.words.w, z + 3, &lines)?;
            let ctrl = Self::build_ctrl(kit, row, l, x, y, z + 3)?;
            Ok((tile_px, words, ctrl))
        })?;
        let local = Frame::new(x, y, window.w, l.h);
        let frame = engine.focus.frame(parts.id).unwrap_or_else(zero);
        let plate = Self::make_plate(kit, engine, &cell, parts.id, frame, local, REGION_LIST, SCOPE, z + 1, Lift::Row, Radius::Row)?;
        engine.focus.set_enabled(parts.id, row.enabled);
        Ok(RowArt { cell, plate, _tile: tile_px, words, ctrl, layers: before.saturating_sub(kit.room().layers) })
    }

    fn build_strip(kit: &mut Kit, engine: &mut Engine, root: &Group, people: &[Person], origin: Frame, d: lay::Density, z: i32) -> std::io::Result<(Vec<StripCell>, f32)> {
        let ink = kit.ui.look.ink();
        let ink2 = kit.ui.look.ink2();
        let sl = lay::strip_layout(kit, people.len(), origin.w, d);
        let mut cells = Vec::new();
        for (i, p) in people.iter().enumerate() {
            let f = Frame::new(origin.x + sl.cells[i].x, origin.y, sl.cells[i].w, sl.h);
            let id = Target::Strip(i).id();
            let plate = Self::make_plate(kit, engine, root, id, f, f, REGION_STRIP, SCOPE, z + 1, Lift::Tile, Radius::Tile)?;
            let who = person_who(p);
            let px = avatar::px(kit, &who, sl.avatar as u32, p.active);
            let ax = f.x + ((f.w - sl.avatar) / 2.0).round();
            let avatar_layer = px.layer(kit, z + 2, Props::at(ax, f.y + sl.pad))?;
            let tint = if p.active { ink } else { ink2 };
            let name = wrap::elide(kit, role_style(kit, TypeRole::Label, None, tint, Align::Centre), &p.name, f.w);
            let words = Words::new(
                kit,
                f.x,
                f.y + sl.pad + sl.avatar + kit.space(1),
                f.w,
                z + 2,
                &[WordLine::new(&name, TypeRole::Label, tint).aligned(Align::Centre)],
            )?;
            cells.push(StripCell { id, plate, _avatar: avatar_layer, _name: words });
        }
        Ok((cells, sl.h))
    }

    fn dot_shape(kit: &Kit, filled: bool, d: f32) -> Shape {
        let look = &kit.ui.look;
        // an empty place is a ring in the muted ink: a hairline of the glass edge is gone on the light material
        let (fill, edge, width) =
            if filled { (look.accent(), look.colour(PaletteRole::Edge), 1.0) } else { (look.colour(PaletteRole::Glass), look.ink2(), 2.0) };
        Shape { corner_radius: d / 2.0, fill: Fill::Solid(fill), border_width: width, border: edge }
    }

    fn build_pad(kit: &mut Kit, engine: &mut Engine, root: &Group, p: &PadView, area: Frame, z: i32) -> std::io::Result<PadParts> {
        let l = lay::pad_layout(kit, area.w, area.h);
        let ink = kit.ui.look.ink();
        let ink2 = kit.ui.look.ink2();
        let (ox, oy) = (area.x, area.y);
        let avatar_layer = match &p.avatar {
            Some(person) if l.avatar.w > 0.0 => {
                Some(avatar::px(kit, &person_who(person), l.avatar.w as u32, false).layer(kit, z + 2, Props::at(ox + l.avatar.x, oy + l.avatar.y))?)
            }
            _ => None,
        };
        let name = Words::new(
            kit,
            ox,
            oy + l.name.y,
            l.name.w,
            z + 2,
            &[WordLine::new(&p.pin.name, TypeRole::Title, ink).weight(Weight::SemiBold).aligned(Align::Centre)],
        )?;
        let dots = l
            .dots
            .iter()
            .enumerate()
            .map(|(i, d)| {
                let f = Frame::new(ox + d.x, oy + d.y, d.w, d.h);
                (plate::shape(&kit.ui, f, z + 2, Self::dot_shape(kit, i < p.pin.filled, d.w)), f)
            })
            .collect();
        let note = Words::new(kit, ox, oy + l.note.y, l.note.w, z + 2, &[WordLine::new(&p.pin.note, TypeRole::Caption, ink2).aligned(Align::Centre)])?;
        let label_line = kit.line(TypeRole::Label);
        let radius = kit.tokens.radius(Radius::Control);
        let mut cells = Vec::new();
        for (i, c) in l.cells.iter().enumerate() {
            let f = Frame::new(ox + c.x, oy + c.y, c.w, c.h);
            let id = Target::Pad(i).id();
            let plate_parts =
                Plate::new(kit, engine, root, Spot { id, screen: f, local: f, region: REGION_PAD, scope: SCOPE, z: z + 1 }, Lift::Button, radius)?;
            let look = &kit.ui.look;
            let base = plate::shape(
                &kit.ui,
                f,
                z,
                Shape { corner_radius: radius, fill: Fill::Solid(look.colour(PaletteRole::Glass)), border_width: 1.0, border: look.colour(PaletteRole::Edge) },
            );
            let face = match super::pin::cell(i) {
                super::pin::Cell::Digit(d) => PadFace::Words(Words::new(
                    kit,
                    f.x,
                    f.y + ((f.h - label_line) / 2.0).round(),
                    f.w,
                    z + 2,
                    &[WordLine::new(&d.to_string(), TypeRole::Label, ink).weight(Weight::SemiBold).aligned(Align::Centre)],
                )?),
                cell => {
                    let name = if matches!(cell, super::pin::Cell::Delete) { "delete" } else { "x" };
                    let side = 32u32;
                    let at = Props::at(f.x + ((f.w - side as f32) / 2.0).round(), f.y + ((f.h - side as f32) / 2.0).round());
                    PadFace::Icon(icon::layer(kit, name, side, ink2, z + 2, at)?.ok_or_else(|| std::io::Error::other("no such icon"))?)
                }
            };
            cells.push(PadCell { id, plate: plate_parts, _base: base, _face: face, frame: f });
        }
        Ok(PadParts { _avatar: avatar_layer, _name: name, dots, filled: p.pin.filled, note, cells, shake: p.pin.shake })
    }

    fn build_edit(kit: &mut Kit, engine: &mut Engine, root: &Group, e: &EditView, area: Frame, z: i32) -> std::io::Result<EditParts> {
        let texts: Vec<(&str, &str)> = e.rows.iter().map(|r| (r.label.as_str(), r.detail.as_str())).collect();
        let m = lay::edit_metrics(kit, area.w, &texts);
        let row_h = m.row_h;
        let spacing = kit.space(1);
        let n = e.rows.len();
        let content_h = (n as f32 + 1.0) * row_h + n as f32 * spacing;
        let scroll = Scroll::new(kit, root, area, content_h, Reach::lift(kit, Lift::Row, (area.w, row_h)))?;
        let scene = kit.ui.scene.clone();
        let ink = kit.ui.look.ink();
        let ink2 = kit.ui.look.ink2();
        let (tile_side, words_x, words_w, mark, grip_w) = (m.tile_side, m.words_x, m.words_w, m.mark, m.grip_w);
        let mut rows = Vec::new();
        let mut tops = Vec::new();
        for (i, r) in e.rows.iter().enumerate() {
            let top = i as f32 * (row_h + spacing);
            tops.push(top);
            let id = Target::EditRow(i).id();
            let f = Frame::new(area.x, area.y + top, area.w, row_h);
            let fits = scroll.fits(top, row_h, 0.0);
            let plate = Self::make_plate(kit, engine, &scroll.inner, id, if fits { f } else { zero() }, f, REGION_LIST, SCOPE, z + 1, Lift::Row, Radius::Row)?;
            let (tile_px, words, grip) = scene.adopting(&scroll.inner, || -> std::io::Result<_> {
                let tile_px =
                    tile(kit, tile_side as u32, &r.icon, false).layer(kit, z + 2, Props::at(f.x + kit.space(3), f.y + ((row_h - tile_side) / 2.0).round()))?;
                let label = wrap::elide(kit, role_style(kit, TypeRole::Label, None, ink, Align::Left), &r.label, words_w);
                let detail_style = role_style(kit, TypeRole::Caption, None, ink2, Align::Left);
                let mut lines = vec![WordLine::new(&label, TypeRole::Label, ink)];
                if !r.detail.is_empty() {
                    for d in wrap::lines(kit, detail_style, &r.detail, words_w, m.detail_lines) {
                        lines.push(WordLine::new(&d, TypeRole::Caption, ink2));
                    }
                }
                let wh = Words::height_of(kit, &lines);
                let words_y = if m.stacked { m.words_y } else { ((row_h - wh) / 2.0).round() };
                let words = Words::new(kit, f.x + words_x, f.y + words_y, words_w, z + 3, &lines)?;
                let grip = Px::new(grip_w as u32, mark as u32).layer(kit, z + 3, Props::at(f.x + m.grip_x, f.y + m.grip_y))?;
                Ok((tile_px, words, grip))
            })?;
            // the marks are pointer targets too: up, down and remove
            let (gx, gy) = (f.x + m.grip_x, f.y + m.grip_y);
            let marks = [Target::EditMove(i, -1).id(), Target::EditMove(i, 1).id(), Target::EditRemove(i).id()];
            for (k, id) in marks.iter().enumerate() {
                let mf = Frame::new(gx + k as f32 * (mark + kit.space(1)), gy, mark, mark);
                engine.focus.register(*id, if fits { mf } else { zero() }, REGION_LIST, SCOPE);
            }
            rows.push(EditRow { id, plate, _tile: tile_px, words, grip, marks, top });
        }
        // the way to put one back
        let add_top = n as f32 * (row_h + spacing);
        tops.push(add_top);
        let add_id = Target::EditAdd.id();
        let f = Frame::new(area.x, area.y + add_top, area.w, row_h);
        let fits = scroll.fits(add_top, row_h, 0.0);
        let add_plate =
            Self::make_plate(kit, engine, &scroll.inner, add_id, if fits { f } else { zero() }, f, REGION_LIST, SCOPE, z + 1, Lift::Row, Radius::Row)?;
        let radius = kit.tokens.radius(Radius::Row);
        let parts = scene.adopting(&scroll.inner, || -> std::io::Result<_> {
            let outline = plate::shape(&kit.ui, f, z, plate::ring(wash_edge(kit), radius, 1.0));
            let plus = icon::layer(kit, "plus", 28, ink2, z + 2, Props::at(f.x + kit.space(4), f.y + ((row_h - 28.0) / 2.0).round()))?
                .ok_or_else(|| std::io::Error::other("no plus icon"))?;
            let lh = kit.line(TypeRole::Label);
            let words = Words::new(
                kit,
                f.x + kit.space(4) + 28.0 + kit.space(3),
                f.y + ((row_h - lh) / 2.0).round(),
                area.w - 80.0,
                z + 2,
                &[WordLine::new("Add a tile", TypeRole::Label, ink)],
            )?;
            Ok((outline, plus, words))
        })?;
        let (gx, gy) = (m.grip_x, m.grip_y);
        let mark_rel = [0, 1, 2].map(|k| Frame::new(gx + k as f32 * (mark + kit.space(1)), gy, mark, mark));
        let mut me = EditParts { rows, add_id, add_plate, _add: parts, scroll, tops, row_h, x0: area.x, grips: None, mark_rel };
        Self::paint_grips(kit, &mut me, e);
        Ok(me)
    }

    /// Paints the marks of every row: the up and down marks light for the tile that is picked up, the cross for the row whose remove button
    /// has the focus.
    fn paint_grips(kit: &mut Kit, p: &mut EditParts, e: &EditView) {
        let state = (e.index, e.grab, e.on_remove);
        if p.grips == Some(state) {
            return;
        }
        p.grips = Some(state);
        let ink2 = kit.ui.look.ink2();
        let accent = kit.ui.look.accent();
        let accent_ink = kit.ui.look.accent_ink();
        let mark = (kit.tokens.target * 0.75).round();
        let radius = kit.tokens.radius(Radius::Control);
        let gap = kit.space(1);
        let side = (mark * 0.5).round() as u32;
        for (i, row) in p.rows.iter_mut().enumerate() {
            let focused = i == e.index;
            let mut px = Px::new(row.grip.width(), row.grip.height());
            for k in 0..3u32 {
                let x = k as f32 * (mark + gap);
                let lit = if k == 2 { focused && e.on_remove } else { focused && e.grab };
                let (fill, edge) = if lit { (accent, None) } else { (selected_wash(kit), Some((wash_edge(kit), 1.0))) };
                px.round_rect(Frame::new(x, 0.0, mark, mark), radius, fill, edge);
                let ink = if lit { accent_ink } else { ink2 };
                let name = if k == 2 { "x" } else { "chevron-left" };
                if let Some(mut g) = kit.icons.draw(name, side, ink) {
                    // chevron-left turned a quarter clockwise points up, three quarters down
                    for _ in 0..[1, 3, 0][k as usize] {
                        g = rotate_cw(&g, side);
                    }
                    px.lay(&g, side, side, (x + (mark - side as f32) / 2.0) as i32, ((mark - side as f32) / 2.0) as i32);
                }
            }
            px.paint(&mut row.grip);
        }
    }

    fn build(kit: &mut Kit, engine: &mut Engine, stage: &Stage, view: &View, laid: &RowCache, sig: String, signal: &SignalLayout) -> std::io::Result<Built> {
        let (rows, density) = (laid.layouts.clone(), laid.density);
        let (root_group, z) = (stage.group(), stage.z());
        let scene = kit.ui.scene.clone();
        let sheet = lay::sheet();
        let pad = kit.space(6);
        let inner = sheet.w - 2.0 * pad;
        let ink = kit.ui.look.ink();
        let ink2 = kit.ui.look.ink2();
        scene.adopting_view(root_group, || -> std::io::Result<Built> {
            // over an app the sheet is reading glass: the app's words under it must not read through the rows
            let pane = if view.over_video { Pane::reading(kit, sheet, z + 1, PaneKind::Sheet) } else { Pane::new(kit, sheet, z + 1, PaneKind::Sheet, false) };
            // ---- the head
            let hl = lay::head_layout(kit, view, inner);
            // the list's header is the signal chips on one row; edit and the PIN pad keep their own head
            let listed = view.pad.is_none() && !(view.editing && view.edit.is_some());
            let head_h = if listed { signal.chip_h } else { hl.h };
            let title_lines: Vec<WordLine> = hl.title.iter().map(|t| WordLine::new(t, TypeRole::Title, ink).weight(Weight::SemiBold)).collect();
            let title = Words::new(kit, sheet.x + pad, sheet.y + pad, hl.title_w, z + 3, &title_lines)?;
            let mut hint_rows = Vec::new();
            let mut hx = sheet.x + pad + hl.hints_at.0;
            let side = glyph_side(kit, TypeRole::Label) as f32;
            for h in &hl.hints {
                let row = HintRow::new(kit, h, TypeRole::Label, RowAt { x: hx, y: sheet.y + pad + hl.hints_at.1, h: side, z: z + 3 }, ink2)?;
                hx += row.width() + kit.space(5);
                hint_rows.push(row);
            }
            let head = Head { title, _hints: hint_rows };
            let mut cursor = sheet.y + pad + head_h + density.section;
            let sheet_bottom = sheet.y + sheet.h - pad;
            let (mut strip, mut list, mut edit, mut pad_parts, mut foot) = (Vec::new(), None, None, None, None);
            let mut signal_parts = None;
            if let Some(p) = &view.pad {
                let parts = Self::build_pad(kit, engine, root_group, p, Frame::new(sheet.x + pad, cursor, inner, sheet_bottom - cursor), z)?;
                pad_parts = Some(parts);
            } else if let Some(e) = view.edit.as_ref().filter(|_| view.editing) {
                edit = Some(Self::build_edit(kit, engine, root_group, e, Frame::new(sheet.x + pad, cursor, inner, sheet_bottom - cursor), z)?);
            } else {
                // the chips on the header's row from the content edge: they are made by `apply_signal`
                let at = (sheet.x + pad, sheet.y + pad);
                signal_parts = Some(Signal { at, faces: Vec::new(), chips: Vec::new() });
                let btn_h = Button::height(kit);
                let hints_h = if view.hints_foot.is_empty() { 0.0 } else { kit.line(TypeRole::Caption) };
                let foot_h = lay::foot_h(kit, hints_h > 0.0);
                let foot_y = sheet_bottom - foot_h;
                // the foot: "All settings" with the time at its right, and what the keys do
                let fl = lay::foot_layout(kit, inner, &view.clock);
                let at = |f: Frame| Frame::new(sheet.x + pad + f.x, foot_y + f.y, f.w, f.h);
                let place = Place { id: Target::Foot.id(), frame: at(fl.button), region: REGION_FOOT, scope: SCOPE, z: z + 3 };
                let mut button = Button::new(kit, engine, place, Spec::new(lay::ALL_SETTINGS, Tone::Plain).with_icon("settings"))?;
                button.show(kit, true);
                let clock = match fl.clock {
                    Some(f) => {
                        let f = at(f);
                        Some(Words::new(kit, f.x, f.y, f.w, z + 3, &[WordLine::new(&view.clock, TypeRole::Caption, ink2).aligned(Align::Right)])?)
                    }
                    None => None,
                };
                let mut hint_rows = Vec::new();
                if hints_h > 0.0 {
                    let gap = kit.space(7);
                    let total = hints_width(kit, &view.hints_foot, TypeRole::Caption, gap);
                    let mut x = sheet.x + pad + ((inner - total) / 2.0).round();
                    let cs = glyph_side(kit, TypeRole::Caption) as f32;
                    for h in &view.hints_foot {
                        let row = HintRow::new(kit, h, TypeRole::Caption, RowAt { x, y: foot_y + btn_h + kit.space(2), h: cs.max(hints_h), z: z + 3 }, ink2)?;
                        x += row.width() + gap;
                        hint_rows.push(row);
                    }
                }
                foot = Some(Foot { button, clock, _hints: hint_rows });
                if let Some(people) = &view.strip {
                    let (cells, h) = Self::build_strip(kit, engine, root_group, people, Frame::new(sheet.x + pad, cursor, inner, 0.0), density, z)?;
                    strip = cells;
                    cursor += h + kit.space(2);
                }
                let window = Frame::new(sheet.x + pad, cursor, inner, (foot_y - density.section - cursor).max(1.0));
                list = Some(Self::build_list(kit, engine, root_group, &view.rows, rows, window, density.gap)?);
            }
            Ok(Built { sig, _pane: pane, head, strip, list, edit, pad: pad_parts, foot, signal: signal_parts })
        })
    }

    fn popup_signature(kit: &Kit, p: &PopupView) -> String {
        let PopupView::Pick { title, text, options, .. } = p;
        format!(
            "pick|{}|{}|{title}|{text}|{:?}",
            kit.generation(),
            kit.text_scale,
            options.iter().map(|o| (&o.label, &o.icon, &o.detail, o.current, o.enabled)).collect::<Vec<_>>()
        )
    }

    fn build_popup(kit: &mut Kit, engine: &mut Engine, root_group: &Group, z: i32, p: &PopupView, sig: String) -> std::io::Result<PopupBuilt> {
        let scene = kit.ui.scene.clone();
        let z = z + 20;
        let layout = lay::popup_layout(kit, p);
        let group = scene.group(Some(root_group.id()), GroupPose::IDENTITY).map_err(other)?;
        let ink = kit.ui.look.ink();
        let ink2 = kit.ui.look.ink2();
        let pad = kit.space(6);
        let f = layout.frame;
        let mut built = scene.adopting_view(&group, || -> std::io::Result<PopupBuilt> {
            let pane = Pane::new(kit, f, z, PaneKind::Card, false);
            let title_lines: Vec<WordLine> = layout.title.iter().map(|t| WordLine::new(t, TypeRole::Title, ink).weight(Weight::SemiBold)).collect();
            let title = Words::new(kit, f.x + pad, f.y + pad, layout.title_w, z + 2, &title_lines)?;
            let text = if layout.text.is_empty() {
                None
            } else {
                let lines: Vec<WordLine> = layout.text.iter().map(|t| WordLine::new(t, TypeRole::Caption, ink2)).collect();
                Some(Words::new(kit, f.x + pad, f.y + pad + kit.line(TypeRole::Title) + kit.space(3), f.w - 2.0 * pad, z + 2, &lines)?)
            };
            let PopupView::Pick { options, .. } = p;
            let (rows, scroll) = {
                // the options move in a window of the card when they are more than it can hold
                let scroll = layout.scroll.as_ref().map(|sc| Scroll::new(kit, &group, sc.window, sc.content_h, Reach::lift(kit, Lift::Row, (sc.window.w, layout.options.iter().fold(0.0, |m: f32, o| m.max(o.h)))))).transpose()?;
                let parent = scroll.as_ref().map_or(&group, |s| &s.inner);
                let mut rows = Vec::new();
                for (i, o) in options.iter().enumerate() {
                    let option_ink = if o.enabled { ink } else { ink2 };
                    let of = layout.options[i];
                    let rf = Frame::new(f.x + of.x, f.y + of.y, of.w, of.h);
                    let fits = match (&scroll, &layout.scroll) {
                        (Some(s), Some(sc)) => s.fits(sc.tops[i], of.h, 0.0),
                        _ => true,
                    };
                    let id = Target::Option(i).id();
                    let plate_parts = Self::make_plate(
                        kit,
                        engine,
                        parent,
                        id,
                        if fits { rf } else { zero() },
                        rf,
                        REGION_POPUP,
                        POPUP_SCOPE,
                        z + 1,
                        Lift::Row,
                        Radius::Row,
                    )?;
                    let x = kit.space(4) + if o.icon.is_empty() { 0.0 } else { 28.0 + kit.space(4) };
                    let (icon_layer, words, detail, tick) = scene.adopting(parent, || -> std::io::Result<_> {
                        let icon_layer = if o.icon.is_empty() {
                            None
                        } else {
                            icon::layer(kit, &o.icon, 28, ink2, z + 2, Props::at(rf.x + kit.space(4), rf.y + ((rf.h - 28.0) / 2.0).round()))?
                        };
                        let option_style = role_style(kit, TypeRole::Label, Some(Weight::SemiBold), option_ink, Align::Left);
                        let lines = wrap::lines(kit, option_style, &o.label, rf.w - x - 120.0, 4);
                        let wl: Vec<WordLine> = lines.iter().map(|t| WordLine::new(t, TypeRole::Label, option_ink).weight(Weight::SemiBold)).collect();
                        let wh = Words::height_of(kit, &wl);
                        let words = Words::new(kit, rf.x + x, rf.y + ((rf.h - wh) / 2.0).round(), rf.w - x - 120.0, z + 2, &wl)?;
                        let (detail, tick) = if o.current {
                            (
                                None,
                                icon::layer(
                                    kit,
                                    "check",
                                    28,
                                    kit.ui.look.accent(),
                                    z + 2,
                                    Props::at(rf.x + rf.w - kit.space(4) - 28.0, rf.y + ((rf.h - 28.0) / 2.0).round()),
                                )?,
                            )
                        } else if !o.enabled || !o.detail.is_empty() {
                            let detail = if o.enabled { o.detail.as_str() } else { "Not available" };
                            let dw = width_of(kit, role_style(kit, TypeRole::Caption, None, ink2, Align::Right), detail) + 2.0;
                            let w = Words::new(
                                kit,
                                rf.x + rf.w - kit.space(4) - dw,
                                rf.y + ((rf.h - kit.line(TypeRole::Caption)) / 2.0).round(),
                                dw,
                                z + 2,
                                &[WordLine::new(detail, TypeRole::Caption, ink2).aligned(Align::Right)],
                            )?;
                            (Some(w), None)
                        } else {
                            (None, None)
                        };
                        Ok((icon_layer, words, detail, tick))
                    })?;
                    rows.push(PickRow { plate: plate_parts, _icon: icon_layer, _words: words, _detail: detail, _tick: tick });
                }
                (rows, scroll)
            };
            Ok(PopupBuilt {
                sig,
                _group: None,
                _pane: pane,
                _title: title,
                _text: text,
                rows,
                layout: layout.clone(),
                scroll,
            })
        })?;
        built._group = Some(group);
        Ok(built)
    }

    // ---- tearing down

    fn drop_popup(&mut self, engine: &mut Engine) {
        if let Some(p) = self.popup.take() {
            for r in p.rows {
                r.plate.destroy(engine);
            }
        }
        self.popup_hover.hide();
        if self.popup_modal {
            engine.focus.close_modal();
            self.popup_modal = false;
        }
    }

    fn drop_built(&mut self, engine: &mut Engine) {
        self.stage.drop_backdrop(engine);
        let Some(b) = self.built.take() else { return };
        for c in b.strip {
            c.plate.destroy(engine);
        }
        if let Some(l) = b.list {
            for r in l.rows {
                if let Some(art) = r.art { art.plate.destroy(engine); } else { engine.focus.unregister(r.id); }
            }
        }
        if let Some(e) = b.edit {
            for r in e.rows {
                r.plate.destroy(engine);
                for m in r.marks {
                    engine.focus.unregister(m);
                }
            }
            e.add_plate.destroy(engine);
        }
        if let Some(p) = b.pad {
            for c in p.cells {
                c.plate.destroy(engine);
            }
        }
        if let Some(f) = b.foot {
            f.button.destroy(engine);
        }
    }

    /// Everything goes: the panel is gone (or its look changed and it is made again).
    pub fn drop_all(&mut self, engine: &mut Engine) {
        self.drop_popup(engine);
        self.drop_built(engine);
        self.stage.drop_all(engine);
        self.popup_hover = Hover::new(self.stage.z() + 24);
        self.shake_due = None;
    }

    pub fn restyle(&mut self, engine: &mut Engine) {
        self.signal_layout = None;
        self.row_cache = None;
        self.drop_all(engine);
    }
}

fn set_cell(cell: &Group, visible: bool, enabled: bool, disabled: f32) {
    cell.set_pose(GroupPose { visible, opacity: if enabled { 1.0 } else { disabled }, ..GroupPose::IDENTITY });
}

impl QuickSurface {
    // ---- applying

    /// Where Home's gear is with the shipped layout until the shell says (every frame, before anything is drawn): the panel's way in and out.
    pub const GEAR: [f32; 4] = [1593.0, 60.0, 48.0, 48.0];

    /// [`QuickSurface::apply_from`] with the gear where the shipped layout has it: what the panel's own tests draw with.
    #[cfg(test)]
    pub fn apply(&mut self, kit: &mut Kit, engine: &mut Engine, view: &View, phase: Phase, now_ms: u64, now_ns: u64) -> std::io::Result<bool> {
        self.apply_from(kit, engine, view, phase, Self::GEAR, now_ms, now_ns)
    }

    /// Fits the panel to the view and to the phase of its life. Returns whether anything of it is on the screen.
    #[allow(clippy::too_many_arguments)]
    pub fn apply_from(&mut self, kit: &mut Kit, engine: &mut Engine, view: &View, phase: Phase, gear: [f32; 4], now_ms: u64, now_ns: u64) -> std::io::Result<bool> {
        if phase == Phase::Gone {
            self.drop_all(engine);
            return Ok(false);
        }
        // On Home the panel grows out of the gear (the status bar says where it is now) and goes back into it; while it is on its way in or out it
        // keeps the rectangles it started with, and at rest it follows the gear. Over an app there is no status bar: the sheet stands against
        // the right edge for the screen's whole height and slides in from there.
        let inset = kit.space(8);
        let mut place = if view.over_video { lay::flush_right(lay::SHEET_W, inset) } else { lay::dropdown_to_foot(gear, lay::SHEET_W, kit.space(2), inset) };
        // (the PIN pad at a large text size needs the sheet's whole height, and keeps the top margin then)
        if !view.over_video && view.pad.is_some() && kit.text_scale > 1.0 {
            place = Frame::new(place.x, lay::EDGE_Y, place.w, lay::SHEET_H);
        }
        lay::set_sheet(place);
        let sheet = lay::sheet();
        let wanted =
            if view.over_video { Arrive::Right(inset + lay::SHEET_W) } else { Arrive::Grow { from: gear, to: [sheet.x, sheet.y, sheet.w, sheet.h] } };
        let arrive = match (phase, self.stage.arrive()) {
            (Phase::Leaving, Some(held)) => held,
            (Phase::Opening, Some(held)) if self.stage.root().is_some_and(super::ui::Root::is_shown) => held,
            _ => wanted,
        };
        if self.stage.needs_root(arrive) {
            self.drop_built(engine);
        }
        if let Err(e) = self.stage.ensure(kit, phase, arrive, true) {
            self.drop_all(engine);
            return Err(e);
        }
        let width = lay::SHEET_W - 2.0 * kit.space(6);
        let faces = lay::signal_faces(view.video_info, view.info);
        let key = (kit.generation(), kit.text_scale.to_bits(), width.to_bits(), faces);
        if self.signal_layout.as_ref().is_none_or(|(cached, _)| *cached != key) {
            let layout = lay::signal_layout(kit, &key.3, width);
            self.signal_layout = Some((key, layout));
        }
        let signal = self.signal_layout.as_ref().expect("signal layout").1.clone();
        let rows: &[Row] = if view.editing || view.pad.is_some() { &[] } else { &view.rows };
        let (generation, text_scale, width_bits) = (kit.generation(), kit.text_scale.to_bits(), width.to_bits());
        let (sheet_h, has_strip, hints_foot) = (sheet.h.to_bits(), view.strip.as_ref().is_some_and(|s| !s.is_empty()), !view.hints_foot.is_empty());
        let current = |c: &RowCache| {
            (c.generation, c.text_scale, c.width, c.sheet_h, c.has_strip, c.hints_foot) == (generation, text_scale, width_bits, sheet_h, has_strip, hints_foot) && c.rows == rows
        };
        if !self.row_cache.as_ref().is_some_and(current) {
            // The panel never scrolls: rows at the roomy spacing when they fit the sheet with everything else, else compact
            let head_h = signal.chip_h;
            let strip_n = view.strip.as_ref().map_or(0, Vec::len);
            let foot = lay::foot_h(kit, hints_foot);
            let fits = |kit: &Kit, layouts: &[RowLayout], d: lay::Density| {
                let strip_h = if has_strip { lay::strip_layout(kit, strip_n, width, d).h } else { 0.0 };
                lay::stack_h(kit, d, head_h, strip_h, lay::content_h(layouts, d.gap), foot) <= sheet.h
            };
            let roomy = lay::Density::roomy(kit);
            let mut density = roomy;
            let mut layouts: Vec<RowLayout> = rows.iter().map(|r| lay::row_layout(kit, r, width, roomy)).collect();
            if !fits(kit, &layouts, roomy) {
                density = lay::Density::compact(kit);
                layouts = rows.iter().map(|r| lay::row_layout(kit, r, width, density)).collect();
            }
            let sig = layouts.iter().map(RowLayout::signature).collect::<Vec<_>>().join("\n");
            self.row_cache = Some(RowCache { generation, text_scale, width: width_bits, sheet_h, has_strip, hints_foot, density, rows: rows.to_vec(), layouts, sig });
        }
        let sig = format!("{}|{:?}", Self::signature(kit, view, &self.row_cache.as_ref().expect("row cache").sig), lay::sheet());
        if self.built.as_ref().is_none_or(|b| b.sig != sig) {
            self.drop_built(engine);
            // a click on nothing is Back: the whole screen is a focusable under everything else, absent from the keys
            self.stage.backdrop(engine, Target::Backdrop.id(), REGION_LIST);
            let built = match Self::build(kit, engine, &self.stage, view, self.row_cache.as_ref().expect("row cache"), sig, &signal) {
                Ok(built) if !kit.ui.scene.take_overflow() => built,
                result => {
                    let error = result.err().unwrap_or_else(|| std::io::Error::other("the scene is full: the quick panel could not be drawn whole"));
                    let _ = kit.ui.scene.take_overflow();
                    // no sheet without its rows: what was made goes with it, and the next try starts from nothing
                    self.drop_all(engine);
                    release_scope(engine, SCOPE);
                    return Err(error);
                }
            };
            self.built = Some(built);
            // the focused row of what was just made is lifted at once, not flown to
            self.stage.refocus();
        }
        // the chips follow the readings while the panel is up; a panel on its way out or parked keeps what it showed
        if let Some(b) = self.built.as_mut().filter(|_| matches!(phase, Phase::Opening | Phase::Open)) {
            Self::apply_signal(kit, self.stage.group(), self.stage.z(), b, &signal)?;
        }
        self.apply_popup(kit, engine, view, phase)?;
        if phase == Phase::Parked {
            self.drop_popup(engine);
        }
        if self.stage.phase(kit, engine, phase) {
            self.update(kit, engine, view, now_ms, now_ns)?;
        }
        Ok(true)
    }

    fn apply_popup(&mut self, kit: &mut Kit, engine: &mut Engine, view: &View, phase: Phase) -> std::io::Result<()> {
        let up = matches!(phase, Phase::Opening | Phase::Open);
        let Some(p) = view.popup.as_ref().filter(|_| up) else {
            if self.popup.is_some() {
                self.drop_popup(engine);
            }
            return Ok(());
        };
        let sig = Self::popup_signature(kit, p);
        if self.popup.as_ref().is_none_or(|c| c.sig != sig) {
            self.drop_popup(engine);
            let built = match Self::build_popup(kit, engine, self.stage.group(), self.stage.z(), p, sig) {
                Ok(built) if !kit.ui.scene.take_overflow() => built,
                result => {
                    let error = result.err().unwrap_or_else(|| std::io::Error::other("the scene is full: the card could not be drawn whole"));
                    let _ = kit.ui.scene.take_overflow();
                    release_scope(engine, POPUP_SCOPE);
                    return Err(error);
                }
            };
            self.popup = Some(built);
            engine.focus.open_modal(POPUP_SCOPE);
            self.popup_modal = true;
            self.stage.refocus();
        }
        Ok(())
    }

    /// The signal line's chips, made again when what they say changes.
    fn apply_signal(kit: &mut Kit, root_group: &Group, z: i32, b: &mut Built, layout: &SignalLayout) -> std::io::Result<()> {
        let Some(s) = b.signal.as_mut() else { return Ok(()) };
        let faces: Vec<ChipFace> = layout.chips.iter().map(|c| c.face.clone()).collect();
        if s.faces == faces {
            return Ok(());
        }
        s.chips.clear();
        let scene = kit.ui.scene.clone();
        let (ink, at, pad) = (kit.ui.look.ink(), s.at, layout.pad_x);
        let text_y = |kit: &Kit, f: Frame| f.y + ((f.h - kit.line(TypeRole::Caption)) / 2.0).round();
        s.chips = scene.adopting_view(root_group, || -> std::io::Result<Vec<SignalParts>> {
            let mut out = Vec::with_capacity(layout.chips.len());
            for c in &layout.chips {
                let frame = Frame::new(at.0 + c.frame.x, at.1 + c.frame.y, c.frame.w, c.frame.h);
                let shape = Shape { corner_radius: frame.h / 2.0, fill: Fill::Solid(focus_wash(kit)), border_width: 0.0, border: lit_edge(kit) };
                let plate = plate::shape(&kit.ui, frame, z + 2, shape);
                let caption = |kit: &mut Kit, x: f32, t: &str| -> std::io::Result<(Words, Frame)> {
                    let words = Words::new(kit, x, text_y(kit, frame), frame.right() - pad - x, z + 3, &[WordLine::new(t, TypeRole::Caption, ink)])?;
                    Ok((words, Frame::new(x - pad, frame.y, frame.right() - x + pad, frame.h)))
                };
                let (words, art) = match &c.face {
                    ChipFace::Size(t) | ChipFace::Rate(t) => (Some(caption(kit, frame.x + pad, t)?), None),
                    ChipFace::Vrr => (Some(caption(kit, frame.x + pad, "VRR")?), None),
                    ChipFace::Sync(t) => {
                        let g = layout.glyph;
                        let icon = icon::layer(kit, lay::SYNC_ICON, g, ink, z + 3, Props::at(frame.x + pad, frame.y + ((frame.h - g as f32) / 2.0).round()))?;
                        let x = frame.x + pad + if icon.is_some() { g as f32 + kit.space(1) } else { 0.0 };
                        (Some(caption(kit, x, t)?), icon)
                    }
                    ChipFace::Mark(m) => {
                        let art = match kit.marks.iter().find(|a| a.name == *m) {
                            Some(a) if layout.mark_h > 0 => {
                                let (w, h, pixels) = a.render(layout.mark_h, f32::MAX, ink);
                                let props = Props::at(frame.x + pad, frame.y + ((frame.h - h as f32) / 2.0).round());
                                let mut layer = kit.ui.scene.image(w, h, z + 3, props)?;
                                layer.pixels_mut().copy_from_slice(&pixels);
                                layer.damage(None);
                                Some(layer)
                            }
                            _ => None,
                        };
                        (None, art)
                    }
                };
                out.push(SignalParts { _plate: plate, words, _art: art });
            }
            Ok(out)
        })?;
        s.faces = faces;
        Ok(())
    }

    fn focus_id(view: &View) -> Option<Id> {
        match view.focus.as_ref()? {
            Focus::Strip(i) => Some(Target::Strip(*i).id()),
            Focus::Row(i) | Focus::Auto(i) => Some(Target::Row(*i).id()),
            Focus::Foot => Some(Target::Foot.id()),
            Focus::EditRow(i) => Some(Target::EditRow(*i).id()),
            Focus::EditAdd => Some(Target::EditAdd.id()),
            Focus::Option(i) => Some(Target::Option(*i).id()),
            Focus::Pad(i) => Some(Target::Pad(*i).id()),
        }
    }

    /// What changes without changing the layout, and the focus.
    fn update(&mut self, kit: &mut Kit, engine: &mut Engine, view: &View, now_ms: u64, now_ns: u64) -> std::io::Result<()> {
        let focus_row = if let Some(Focus::Row(i) | Focus::Auto(i)) = view.focus { Some(i) } else { None };
        let auto_focus = if let Some(Focus::Auto(i)) = view.focus { Some(i) } else { None };
        let disabled = kit.tokens.states.disabled_opacity;
        let z = self.stage.z();
        let mut shake = None;
        if let Some(i) = focus_row { self.reveal_row(engine, i, now_ms); }
        if let Some(b) = self.built.as_mut() {
            if let Some(c) = b.foot.as_mut().and_then(|f| f.clock.as_mut())
                && !view.clock.is_empty()
            {
                c.set(kit, 0, &view.clock);
            }
            if let Some(list) = b.list.as_mut() {
                let (low, high) = list.scroll.swept(engine, now_ns);
                let window = list.scroll.window();
                for (i, (row, parts)) in view.rows.iter().zip(list.rows.iter_mut()).enumerate() {
                    let needed = parts.top + parts.layout.h >= low - list.reach.top
                        && parts.top <= high + window.h + list.reach.bottom || focus_row == Some(i);
                    if !needed && parts.art.is_some() && engine.flow.resting(parts.id, now_ns) {
                        parts.art = None;
                        engine.flow.drop_lift(parts.id);
                    }
                    if needed && parts.art.is_none() {
                        parts.visible = true;
                        let art = Self::build_row(kit, engine, &list.scroll, row, parts, z)?;
                        if kit.ui.scene.take_overflow() {
                            engine.flow.drop_lift(parts.id);
                            return Err(std::io::Error::other("the scene is full: a quick row could not be drawn"));
                        }
                        parts.art = Some(art);
                    }
                    if parts.enabled != row.enabled {
                        parts.enabled = row.enabled;
                        if let Some(art) = &parts.art { set_cell(&art.cell, parts.visible, row.enabled, disabled); }
                        engine.focus.set_enabled(parts.id, row.enabled);
                    }
                    let Some(art) = parts.art.as_mut() else { continue };
                    match &mut art.ctrl {
                        Ctrl::Toggle(t) => t.set(kit, row.on),
                        Ctrl::Stepper(s) => {
                            if let Some(v) = lay::below_text(row) { s.set_value(kit, &v); }
                            s.set_focused(kit, focus_row == Some(i));
                        }
                        Ctrl::Level(c) => {
                            if c.shown != row.value {
                                c.shown.clone_from(&row.value);
                                c.slider.set(kit, Self::level_number(row));
                                c.value.set(kit, &row.value);
                            }
                            c.slider.set_focused(kit, focus_row == Some(i) && auto_focus != Some(i));
                            c.pill.set(kit, PillState { on: row.on, paused: row.paused, focused: auto_focus == Some(i) });
                            c.room.set(kit, row.room);
                        }
                        _ => {}
                    }
                }
            }
            if let (Some(edit), Some(e)) = (b.edit.as_mut(), view.edit.as_ref()) {
                Self::paint_grips(kit, edit, e);
            }
            if let (Some(pad), Some(p)) = (b.pad.as_mut(), view.pad.as_ref()) {
                if p.pin.filled != pad.filled {
                    pad.filled = p.pin.filled;
                    for (i, (dot, f)) in pad.dots.iter().enumerate() {
                        dot.reshape(Self::dot_shape(kit, i < p.pin.filled, f.w));
                    }
                }
                pad.note.set(kit, 0, &p.pin.note);
                if p.pin.shake != pad.shake {
                    pad.shake = p.pin.shake;
                    shake = Some(0);
                }
            }
        }
        if let Some(step) = shake {
            self.shake_step(kit, step, now_ms);
        }
        // the focus follows the model's; the first one after the panel comes up is lifted at once
        self.stage.focus(engine, Self::focus_id(view), now_ns);
        // the list moves to show the focused row whole
        match &view.focus {
            Some(Focus::Row(_)) => {}
            Some(Focus::EditRow(i)) => self.reveal_edit(engine, *i),
            Some(Focus::Option(i)) => self.reveal_option(engine, *i),
            Some(Focus::EditAdd) => {
                let n = self.built.as_ref().and_then(|b| b.edit.as_ref()).map_or(0, |e| e.rows.len());
                self.reveal_edit(engine, n);
            }
            _ => {}
        }
        Ok(())
    }

    fn shake_step(&mut self, kit: &Kit, step: usize, now_ms: u64) {
        let Some(pad) = self.built.as_mut().and_then(|b| b.pad.as_mut()) else { return };
        let off = SHAKE[step.min(SHAKE.len() - 1)];
        let ms = if kit.ui.look.reduced_motion { 0 } else { SHAKE_STEP_MS as u32 };
        for (dot, f) in &pad.dots {
            let to = Props::at(f.x + if kit.ui.look.reduced_motion { 0.0 } else { off }, f.y);
            if ms == 0 { dot.set(to) } else { dot.animate(to, ms, Ease::Out) }
        }
        self.shake_due = (step + 1 < SHAKE.len() && !kit.ui.look.reduced_motion).then_some((now_ms + SHAKE_STEP_MS, step + 1));
    }

    /// Moves the list so that the focused row shows whole, on the focus's spring, and puts the registry's frames where the rows will be.
    fn reveal_row(&mut self, engine: &mut Engine, i: usize, now_ms: u64) {
        let Some(list) = self.built.as_mut().and_then(|b| b.list.as_mut()) else { return };
        let Some(r) = list.rows.get(i) else { return };
        let target = list.scroll.reveal(r.top, r.layout.h, &list.tops);
        if (target - list.scroll.offset()).abs() < 0.5 {
            return;
        }
        list.scroll.to(engine, target, false);
        let window = list.scroll.window();
        for r in &mut list.rows {
            let will = list.scroll.fits(r.top, r.layout.h, target);
            engine.focus.place(r.id, if will { Frame::new(list.x0, window.y + r.top - target, window.w, r.layout.h) } else { zero() });
        }
        list.settle_due = Some(now_ms + SETTLE_MS);
    }

    /// Moves the card's options so that the focused one shows whole, and puts the registry's frames where the options will be.
    fn reveal_option(&mut self, engine: &mut Engine, i: usize) {
        let Some(p) = self.popup.as_mut() else { return };
        let (Some(scroll), Some(sc)) = (p.scroll.as_mut(), p.layout.scroll.as_ref()) else { return };
        let (Some(top), Some(of)) = (sc.tops.get(i).copied(), p.layout.options.get(i)) else { return };
        let target = scroll.reveal(top, of.h, &sc.tops);
        if (target - scroll.offset()).abs() < 0.5 {
            return;
        }
        scroll.to(engine, target, false);
        for (k, of) in p.layout.options.iter().enumerate() {
            let will = scroll.fits(sc.tops[k], of.h, target);
            let f = Frame::new(p.layout.frame.x + of.x, sc.window.y + sc.tops[k] - target, of.w, of.h);
            engine.focus.place(Target::Option(k).id(), if will { f } else { zero() });
        }
    }

    fn reveal_edit(&mut self, engine: &mut Engine, i: usize) {
        let Some(edit) = self.built.as_mut().and_then(|b| b.edit.as_mut()) else { return };
        let Some(top) = edit.tops.get(i).copied() else { return };
        let target = edit.scroll.reveal(top, edit.row_h, &edit.tops);
        if (target - edit.scroll.offset()).abs() < 0.5 {
            return;
        }
        edit.scroll.to(engine, target, false);
        let window = edit.scroll.window();
        for r in &edit.rows {
            let will = edit.scroll.fits(r.top, edit.row_h, target);
            let f = Frame::new(edit.x0, window.y + r.top - target, window.w, edit.row_h);
            engine.focus.place(r.id, if will { f } else { zero() });
            for (k, id) in r.marks.iter().enumerate() {
                let m = edit.mark_rel[k];
                engine.focus.place(*id, if will { Frame::new(f.x + m.x, f.y + m.y, m.w, m.h) } else { zero() });
            }
        }
        let top = edit.tops[edit.tops.len() - 1];
        let will = edit.scroll.fits(top, edit.row_h, target);
        engine.focus.place(edit.add_id, if will { Frame::new(edit.x0, window.y + top - target, window.w, edit.row_h) } else { zero() });
    }

    // ---- time

    /// Schedules resource cleanup once the scroll motion has actually settled.
    pub fn tick(&mut self, kit: &Kit, now_ms: u64) -> bool {
        let mut changed = false;
        if let Some(list) = self.built.as_mut().and_then(|b| b.list.as_mut())
            && list.settle_due.is_some_and(|d| now_ms >= d)
        {
            if list.scroll.settling_at(now_ms.saturating_mul(1_000_000)) {
                list.settle_due = Some(now_ms + SETTLE_MS);
            } else {
                list.settle_due = None;
                changed = true;
            }
        }
        if let Some((due, step)) = self.shake_due
            && now_ms >= due
        {
            self.shake_step(kit, step, now_ms);
            changed = true;
        }
        changed
    }

    pub fn due_at(&self) -> Option<u64> {
        let settle = self.built.as_ref().and_then(|b| b.list.as_ref()).and_then(|l| l.settle_due);
        [settle, self.shake_due.map(|(d, _)| d)].into_iter().flatten().min()
    }

    // ---- the pointer

    /// A key of the remote: the pointer's cue goes.
    pub fn on_key(&mut self, kit: &Kit, engine: &mut Engine) {
        self.stage.key(engine);
        self.popup_hover.hide();
        if let Some(f) = self.built.as_mut().and_then(|b| b.foot.as_mut()) {
            f.button.set_hover(kit, false);
        }
    }

    /// The radius of the cue over a target.
    fn cue_radius(kit: &Kit, t: Target) -> Option<f32> {
        match t {
            Target::Row(_) | Target::EditRow(_) | Target::EditAdd | Target::Option(_) => Some(kit.tokens.radius(Radius::Row)),
            Target::Strip(_) => Some(kit.tokens.radius(Radius::Tile)),
            Target::Pad(_) => Some(kit.tokens.radius(Radius::Control)),
            Target::Foot | Target::EditMove(..) | Target::EditRemove(_) | Target::Backdrop => None,
        }
    }

    /// What the cue under the pointer does besides the stage's: "All settings" shows its hover, and the cue over a card's options is the card's own.
    fn hover_cue(&mut self, kit: &Kit, engine: &Engine, from: Option<Id>, to: Option<Id>) {
        let foot_id = Target::Foot.id();
        if let Some(f) = self.built.as_mut().and_then(|b| b.foot.as_mut()) {
            if from == Some(foot_id) {
                f.button.set_hover(kit, false);
            }
            if to == Some(foot_id) && engine.focus.current() != Some(foot_id) {
                f.button.set_hover(kit, true);
            }
        }
        let target = to.and_then(Target::from_id).filter(|_| to != engine.focus.current());
        let shown = match (target, to.and_then(|id| engine.focus.frame(id))) {
            (Some(t @ Target::Option(_)), Some(f)) => Self::cue_radius(kit, t).map(|r| (f, r)),
            _ => None,
        };
        match (shown, self.stage.root()) {
            (Some(shown), Some(root)) => {
                let group: &Group = self.popup.as_ref().and_then(|p| p._group.as_ref()).unwrap_or(&root.group);
                self.popup_hover.show(kit, group, Some(shown));
            }
            _ => self.popup_hover.hide(),
        }
    }

    /// What of a row the pointer is on: the left or right half of a stepper's or a nudge's control (they step the value), a level row's Auto
    /// pill or its track (the value at the pointer).
    fn hit_of(&self, kit: &Kit, engine: &Engine, t: Target, x: f32, y: f32) -> Option<Hit> {
        let Target::Row(i) = t else { return None };
        let part = self.built.as_ref()?.list.as_ref()?.rows.get(i)?;
        let at = engine.focus.frame(part.id)?;
        let inside = |f: Frame, grow: f32| x >= at.x + f.x && x < at.x + f.x + f.w && y >= at.y + f.y - grow && y < at.y + f.y + f.h + grow;
        if let Some(lv) = &part.layout.level {
            if inside(lv.auto, 0.0) {
                return Some(Hit::Auto);
            }
            // a finger-sized band round the track, the thumb's height and a little more
            return inside(lv.slider, kit.space(2)).then(|| Hit::Track(Self::track_value(kit, at, lv, x)));
        }
        let b = part.layout.below.as_ref()?;
        if !inside(b.frame, 0.0) {
            return None;
        }
        Some(Hit::Step(if x < at.x + b.frame.x + b.frame.w / 2.0 { -1 } else { 1 }))
    }

    fn track_value(kit: &Kit, at: Frame, lv: &lay::LevelLayout, x: f32) -> f64 {
        let track = Frame::new(at.x + lv.slider.x, at.y + lv.slider.y, lv.slider.w, lv.slider.h);
        Slider::value_at(kit, track, x, tiles::LEVEL_FROM, tiles::LEVEL_TO, tiles::LEVEL_STEP)
    }

    /// A sample of the pointer: the hover cue follows it, a press shrinks "All settings", a click is the target to act on (with what of the
    /// row it was on). A press on a level row's track sets the value there and dragging it goes on setting it, each change once; the
    /// click that ends the drag is not another.
    pub fn pointer(&mut self, kit: &Kit, engine: &mut Engine, now_ns: u64, s: Sample) -> Option<(Target, Option<Hit>)> {
        if !self.stage.is_up() {
            return None;
        }
        let foot_id = Target::Foot.id();
        let mut touches = Vec::new();
        // the stage's cue is over a control of the panel itself; a card's options have a cue of their own
        let click = self.stage.pointer(kit, engine, now_ns, s, |touch| {
            touches.push(touch);
            match touch {
                Touch::Hover { to, .. } => to.and_then(Target::from_id).filter(|t| !matches!(t, Target::Option(_))).and_then(|t| Self::cue_radius(kit, t)),
                Touch::Press { .. } => None,
            }
        });
        let mut set = None;
        for t in touches {
            match t {
                Touch::Hover { from, to } => self.hover_cue(kit, engine, from, to),
                Touch::Press { id, down } if id == foot_id => {
                    if let Some(f) = self.built.as_mut().and_then(|b| b.foot.as_mut()) {
                        f.button.set_pressed(kit, down);
                    }
                }
                Touch::Press { id, down: true } => {
                    if let Some(t @ Target::Row(i)) = Target::from_id(id)
                        && let Some(Hit::Track(v)) = self.hit_of(kit, engine, t, s.x, s.y)
                    {
                        self.drag = Some((i, v));
                        set = Some((t, Some(Hit::Track(v))));
                    }
                }
                Touch::Press { .. } => {}
            }
        }
        if s.buttons & 1 == 0 || !s.visible {
            let ended = self.drag.take().is_some();
            return click.and_then(Target::from_id).filter(|_| !ended).map(|t| (t, self.hit_of(kit, engine, t, s.x, s.y)));
        }
        if set.is_none()
            && let Some((i, last)) = self.drag
            && let Some(lv) = self.built.as_ref().and_then(|b| b.list.as_ref()).and_then(|l| l.rows.get(i)).and_then(|r| r.layout.level.as_ref().zip(engine.focus.frame(r.id)))
        {
            let v = Self::track_value(kit, lv.1, lv.0, s.x);
            if v != last {
                self.drag = Some((i, v));
                set = Some((Target::Row(i), Some(Hit::Track(v))));
            }
        }
        set
    }

    // ---- what the tests, the lint and the harness read

    /// How many layers the panel holds (the scene's budget).
    pub fn layers(&self) -> usize {
        let Some(b) = &self.built else { return usize::from(self.stage.has_scrim()) };
        let rows = b.list.as_ref().map_or(0, |l| l.rows.iter().filter_map(|r| r.art.as_ref()).map(|art| art.layers).sum());
        let edit = b.edit.as_ref().map_or(0, |e| e.rows.len() * 5 + 5);
        let strip = b.strip.len() * 3;
        let pad = b.pad.as_ref().map_or(0, |p| 5 + p.cells.len() * 3);
        let foot = b.foot.as_ref().map_or(0, |f| f.button.layers() + usize::from(f.clock.is_some()) + f._hints.len() * 3);
        1 + b.head.title.layers()
            + b.head._hints.len() * 3
            + rows
            + edit
            + strip
            + pad
            + foot
            + b.signal.as_ref().map_or(0, |s| {
                s.chips.iter().map(|c| 1 + c.words.as_ref().map_or(0, |(w, _)| w.layers()) + usize::from(c._art.is_some())).sum::<usize>()
            })
            + usize::from(self.stage.has_scrim())
    }

    pub fn geometry(&self, engine: &Engine) -> Value {
        let Some(b) = &self.built else { return Value::Null };
        let f = |fr: Frame| json!({"x": fr.x, "y": fr.y, "w": fr.w, "h": fr.h});
        let rows: Vec<Value> = b
            .list
            .iter()
            .flat_map(|l| l.rows.iter())
            .map(|r| {
                let fr = engine.focus.frame(r.id).unwrap_or_else(zero);
                json!({"id": r.row_id, "frame": f(fr), "h": r.layout.h, "stacked": r.layout.stacked, "beside": r.layout.beside, "label": r.layout.label.join(" "), "visible": fr.w > 0.0 && fr.h > 0.0})
            })
            .collect();
        let foot = b.foot.as_ref().map(|x| f(x.button.frame()));
        let strip: Vec<Value> = b.strip.iter().filter_map(|c| engine.focus.frame(c.id)).map(f).collect();
        let edit: Vec<Value> = b.edit.iter().flat_map(|e| e.rows.iter()).filter_map(|r| engine.focus.frame(r.id)).map(f).collect();
        let pad: Vec<Value> = b.pad.iter().flat_map(|p| p.cells.iter()).filter_map(|c| engine.focus.frame(c.id)).map(f).collect();
        json!({
            "sheet": f(lay::sheet()),
            "rows": rows,
            "foot": foot,
            "strip": strip,
            "edit": edit,
            "pad": pad,
            "popup": self.popup.as_ref().map(|p| f(p.layout.frame)),
            "origin": self.stage.arrive().and_then(|a| a.origin()),
            // the options as the pointer and the keys see them (the ones the window does not show are nowhere), and how far they have moved
            "popupOptions": self.popup.as_ref().map(|p| (0..p.layout.options.len()).map(|k| engine.focus.frame(Target::Option(k).id()).map(f)).collect::<Vec<_>>()),
            "popupOffset": self.popup.as_ref().and_then(|p| p.scroll.as_ref()).map(Scroll::offset),
            "offset": b.list.as_ref().map_or(0.0, |l| l.scroll.offset()),
            "window": b.list.as_ref().map(|l| f(l.scroll.window())),
            "focus": engine.focus.current().map(|i| i.0),
            "layers": self.layers(),
            "scope": SCOPE.0,
        })
    }

    /// Describes what is on the screen to a lint: the sheet and the card are panels, the words in them are theirs.
    pub fn feed_lint(&self, kit: &mut Kit, lint: &mut Lint) {
        let Some(b) = &self.built else { return };
        let paint = kit.ui.look.colour(PaletteRole::Sheet);
        let sheet = lint.panel("quick sheet", lay::sheet(), paint, false);
        b.head.title.feed_lint(kit, lint, "quick title", Some(sheet), (0.0, 0.0));
        if let Some(c) = b.foot.as_ref().and_then(|f| f.clock.as_ref()) {
            c.feed_lint(kit, lint, "quick clock", Some(sheet), (0.0, 0.0));
        }
        for c in b.signal.iter().flat_map(|s| &s.chips) {
            if let Some((words, well)) = &c.words {
                let chip = lint.panel("quick signal chip", *well, paint, false);
                words.feed_lint(kit, lint, "quick signal", Some(chip), (0.0, 0.0));
            }
        }
        if let Some(list) = &b.list {
            let offset = list.scroll.offset();
            for r in &list.rows {
                if !list.scroll.fits(r.top, r.layout.h, offset) {
                    continue;
                }
                let shift = (0.0, -offset);
                let Some(art) = &r.art else { continue };
                art.words.feed_lint(kit, lint, &format!("row {}", r.row_id), Some(sheet), shift);
                match &art.ctrl {
                    Ctrl::Stepper(s) => s.feed_lint(kit, lint, &format!("row {} value", r.row_id), Some(sheet), shift),
                    Ctrl::Chip(c) => c.feed_lint(kit, lint, &format!("row {}", r.row_id), shift, sheet),
                    Ctrl::Level(c) => {
                        let name = format!("row {}", r.row_id);
                        let f = c.value.frame();
                        let style = role_style(kit, TypeRole::Label, None, kit.ui.look.ink(), Align::Right);
                        lint.word(kit, &format!("{name} value"), c.value.text(), Frame::new(f.x + shift.0, f.y + shift.1, f.w, f.h), style, Some(sheet));
                        c.pill.feed_lint(kit, lint, &name, shift, sheet);
                        c.room.feed_lint(kit, lint, &format!("{name} room"), shift, Some(sheet));
                    }
                    Ctrl::Value { _text: Some(t), .. } => t.feed_lint(kit, lint, &format!("row {} value", r.row_id), Some(sheet), shift),
                    _ => {}
                }
            }
        }
        for (i, c) in b.strip.iter().enumerate() {
            c._name.feed_lint(kit, lint, &format!("profile {i}"), Some(sheet), (0.0, 0.0));
        }
        if let Some(e) = &b.edit {
            let offset = e.scroll.offset();
            for (i, r) in e.rows.iter().enumerate() {
                if e.scroll.fits(r.top, e.row_h, offset) {
                    r.words.feed_lint(kit, lint, &format!("edit row {i}"), Some(sheet), (0.0, -offset));
                }
            }
            if e.scroll.fits(e.tops[e.tops.len() - 1], e.row_h, offset) {
                e._add.2.feed_lint(kit, lint, "add a tile", Some(sheet), (0.0, -offset));
            }
        }
        if let Some(p) = &b.pad {
            p._name.feed_lint(kit, lint, "pad name", Some(sheet), (0.0, 0.0));
            p.note.feed_lint(kit, lint, "pad note", Some(sheet), (0.0, 0.0));
            for (i, c) in p.cells.iter().enumerate() {
                if let PadFace::Words(w) = &c._face {
                    let key = lint.panel_on(&format!("pad key {i}"), c.frame, kit.ui.look.colour(PaletteRole::Glass), false, sheet);
                    w.feed_lint(kit, lint, &format!("pad key {i}"), Some(key), (0.0, 0.0));
                }
            }
        }
        if let Some(f) = &b.foot {
            f.button.feed_lint(kit, lint, sheet);
        }
        if let Some(p) = &self.popup {
            let card = lint.panel("quick card", p.layout.frame, paint, false);
            p._title.feed_lint(kit, lint, "card title", Some(card), (0.0, 0.0));
            if let Some(t) = &p._text {
                t.feed_lint(kit, lint, "card text", Some(card), (0.0, 0.0));
            }
            let offset = p.scroll.as_ref().map_or(0.0, Scroll::offset);
            for (i, r) in p.rows.iter().enumerate() {
                // an option the window shows only in part is cut, not crammed: only the ones it shows whole are read
                if let (Some(s), Some(sc)) = (&p.scroll, &p.layout.scroll)
                    && !s.fits(sc.tops[i], p.layout.options[i].h, offset)
                {
                    continue;
                }
                r._words.feed_lint(kit, lint, &format!("card option {i}"), Some(card), (0.0, -offset));
                if let Some(d) = &r._detail {
                    d.feed_lint(kit, lint, &format!("card option {i} detail"), Some(card), (0.0, -offset));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kit::screen::Input;
    use crate::kit::hint::{Action, Hint, Key};
    use crate::kit::testkit;
    use crate::panels::K;
    use crate::panels::env::Env;
    use crate::panels::quick::{DisplayInfo, Quick, VideoInfo};
    use crate::panels::quick::tests::{feed, press, rig, two_people};
    use ui::lucent::palette::Mode;

    struct Up {
        _h: ui::testing::Harness,
        kit: Kit,
        engine: Engine,
        s: QuickSurface,
        q: Quick,
        env: Env,
        t: u64,
    }

    impl Up {
        fn new(mode: Mode, scale: f32, popups: bool) -> Self {
            let (h, kit) = testkit::kit_in(mode, scale);
            let engine = Engine::new(&kit).expect("an engine");
            let (q, env) = rig(popups);
            let mut me = Self { _h: h, kit, engine, s: QuickSurface::new(crate::kit::z::PANELS), q, env, t: 1000 };
            me.apply();
            me
        }

        fn apply(&mut self) -> bool {
            let view = self.q.view(&self.env, self.t);
            let phase = self.q.life.phase();
            self.s.apply(&mut self.kit, &mut self.engine, &view, phase, self.t, self.t * 1_000_000).expect("the panel is drawn")
        }

        fn key(&mut self, k: K) {
            press(&mut self.q, &mut self.env, k);
            self.t += 40;
            self.apply();
        }

        fn lint(&mut self) -> Vec<String> {
            let mut lint = Lint::new();
            self.s.feed_lint(&mut self.kit, &mut lint);
            lint.findings().iter().map(ToString::to_string).collect()
        }

        fn focused_row(&self) -> Option<usize> {
            (0..64).find(|i| self.engine.focus.current() == Some(Target::Row(*i).id()))
        }
    }

    #[test]
    fn failed_build_leaves_no_empty_sheet_and_releases_focus_resources_before_retry() {
        let (_h, mut kit) = testkit::kit_in(Mode::Dark, 1.0);
        let mut engine = Engine::new(&kit).unwrap();
        let (q, env) = rig(false);
        let mut surface = QuickSurface::new(crate::kit::z::PANELS);
        let scene = kit.ui.scene.clone();
        let held: Vec<_> = (0..kit.room().groups.saturating_sub(3))
            .map(|_| scene.group(None, GroupPose::IDENTITY).unwrap()).collect();
        let view = q.view(&env, 1000);
        let phase = q.life.phase();
        assert!(surface.apply(&mut kit, &mut engine, &view, phase, 1000, 1_000_000_000).is_err());
        let room = kit.room().groups;
        for _ in 0..3 {
            assert!(surface.apply(&mut kit, &mut engine, &view, phase, 1000, 1_000_000_000).is_err());
            assert!(!surface.is_up(), "no sheet is left without its rows");
            assert_eq!(kit.room().groups, room);
            assert!(engine.focus.ids_in_scope(SCOPE).is_empty());
        }
        drop(held);
        assert!(surface.apply(&mut kit, &mut engine, &view, phase, 1000, 1_000_000_000).is_ok());
    }

    #[test]
    fn visible_row_plates_are_reused_between_focus_moves() {
        let mut u = Up::new(Mode::Dark, 1.0, false);
        let first = Target::Row(0).id();
        let group = u.engine.flow.group(first).unwrap().id();
        u.key(K::Down);
        u.key(K::Up);
        assert_eq!(u.engine.flow.group(first).unwrap().id(), group);
    }

    #[test]
    fn scrolling_and_reversal_keep_the_swept_viewport_drawn() {
        let mut u = Up::new(Mode::Dark, 2.0, false);
        for key in [K::Down, K::Down, K::Down, K::Down, K::Down, K::Down, K::Up, K::Up, K::Down] {
            press(&mut u.q, &mut u.env, key);
            u.t = u.kit.ui.scene.now_ns() / 1_000_000;
            u.apply();
            let list = u.s.built.as_ref().unwrap().list.as_ref().unwrap();
            let now_ns = u.t * 1_000_000;
            let (low, high) = list.scroll.swept(&u.engine, now_ns);
            for row in &list.rows {
                let crosses_clip = row.top + row.layout.h >= low - list.reach.top
                    && row.top <= high + list.scroll.window().h + list.reach.bottom;
                if crosses_clip {
                    let art = row.art.as_ref().expect("a swept row has retained drawing");
                    assert!(art.cell.world_at(now_ns).visible, "the retained row is visible through its parents");
                } else if u.engine.focus.current() != Some(row.id) && u.engine.flow.resting(row.id, now_ns) {
                    assert!(row.art.is_none(), "off-trajectory rows release their drawing");
                }
            }
        }
    }

    #[test]
    fn over_an_app_the_sheet_stands_flush_right_and_on_home_it_drops_from_the_gear() {
        let mut u = Up::new(Mode::Dark, 1.0, false);
        let g = u.s.geometry(&u.engine);
        let inset = u.kit.space(8);
        assert_eq!(g["sheet"], json!({"x": 1920.0 - inset - lay::SHEET_W, "y": inset, "w": lay::SHEET_W, "h": 1080.0 - 2.0 * inset}), "over an app");
        let rows = g["rows"].as_array().expect("rows");
        assert_eq!(rows.len(), u.q.rows(&u.env).len());
        for r in rows.iter().filter(|r| r["visible"] == true) {
            let f = &r["frame"];
            assert!(f["x"].as_f64().unwrap() >= 1320.0 + 24.0 - 0.5 && f["x"].as_f64().unwrap() + f["w"].as_f64().unwrap() <= 1880.0 - 24.0 + 0.5, "{r}");
        }
        assert!(g["foot"]["y"].as_f64().unwrap() > rows[0]["frame"]["y"].as_f64().unwrap(), "All settings is under the rows");
        assert_eq!(g["scope"], 200);
        assert_eq!(u.engine.focus.modal(), Some(SCOPE), "the panel takes the keys while it is up");
        u.env.fg.home = true;
        u.apply();
        let want = lay::dropdown_to_foot(QuickSurface::GEAR, lay::SHEET_W, u.kit.space(2), inset);
        assert_eq!(u.s.geometry(&u.engine)["sheet"], json!({"x": want.x, "y": want.y, "w": want.w, "h": want.h}), "on Home, under the gear");
    }

    #[test]
    fn the_first_focus_is_lifted_at_once_and_the_next_flies_on_the_spring() {
        let mut u = Up::new(Mode::Dark, 1.0, false);
        let first = u.engine.focus.current().expect("a focus");
        assert_eq!(first, Target::Row(0).id());
        assert_eq!(u.engine.flow.in_flight(), 1, "the one lifted tile");
        assert!(!u.engine.flow.settling_at(u.t * 1_000_000), "snapped, not flown");
        assert!(u.engine.flow.lift_at(first, u.t * 1_000_000) > 0.99);
        u.key(K::Down);
        assert_eq!(u.focused_row(), Some(1));
        assert!(u.engine.flow.settling_at(u.t * 1_000_000), "the lift moves on the spring");
        assert_eq!(u.engine.flow.in_flight(), 2, "the one leaving and the one coming");
    }

    #[test]
    fn the_panel_reads_clean_in_both_materials_at_100_and_200_percent_text_down_the_whole_list() {
        for mode in [Mode::Dark, Mode::Light] {
            for scale in [1.0, 2.0] {
                let mut u = Up::new(mode, scale, true);
                let f = u.lint();
                assert!(f.is_empty(), "{mode:?} {scale}: {f:#?}");
                for step in 0..14 {
                    u.key(K::Down);
                    let f = u.lint();
                    assert!(f.is_empty(), "{mode:?} {scale} after {step} downs: {f:#?}");
                }
            }
        }
    }

    #[test]
    fn the_signal_chips_sit_under_the_head_above_the_rows_at_both_text_sizes() {
        for mode in [Mode::Dark, Mode::Light] {
            for scale in [1.0, 2.0] {
                let mut u = Up::new(mode, scale, false);
                let mut view = u.q.view(&u.env, u.t);
                view.info = DisplayInfo::Hz(120);
                view.video_info = Some(VideoInfo { width: Some(3840), height: Some(2160), fps: Some(59.94), range: Some("hdr10"), vrr: false });
                u.s.apply(&mut u.kit, &mut u.engine, &view, u.q.life.phase(), u.t, u.t * 1_000_000).unwrap();
                let b = u.s.built.as_ref().unwrap();
                let s = b.signal.as_ref().unwrap();
                if scale == 1.0 {
                    assert_eq!(&s.faces[..3], &[ChipFace::Size("4K".into()), ChipFace::Rate("59.94 fps".into()), ChipFace::Sync("120 Hz".into())]);
                    assert!(matches!(&s.faces[3], ChipFace::Mark("hdr10") | ChipFace::Size(_)), "{:?}", s.faces);
                } else {
                    // at 200 % text the row gives up its least important chips and keeps the range and the size
                    assert!(s.faces.len() < 4 && matches!(&s.faces[..], [ChipFace::Size(_), ..]), "{:?}", s.faces);
                }
                let (sheet, list) = (lay::sheet(), b.list.as_ref().unwrap().scroll.window());
                for c in &u.s.signal_layout.as_ref().unwrap().1.chips {
                    let f = Frame::new(s.at.0 + c.frame.x, s.at.1 + c.frame.y, c.frame.w, c.frame.h);
                    assert!(f.x >= sheet.x && f.right() <= sheet.right() && f.y > sheet.y && f.y + f.h <= list.y, "{mode:?} {scale}: {f:?}");
                }
                assert!(u.lint().is_empty(), "{mode:?} {scale}: {:?}", u.lint());
            }
        }
    }


    #[test]
    fn the_header_is_the_badges_on_one_row_and_the_time_is_in_the_foot_at_the_inner_right_edge() {
        for scale in [1.0, 2.0] {
            let mut u = Up::new(Mode::Dark, scale, true);
            u.kit.marks = crate::kit::logo::load_all(&testkit::module_dir().join("icons/video"), &crate::kit::logo::VIDEO_MARKS);
            let mut view = u.q.view(&u.env, u.t);
            view.clock = "2:38 PM".into();
            view.info = DisplayInfo::Hz(120);
            view.video_info = Some(VideoInfo { width: Some(3840), height: Some(2160), fps: Some(23.976), range: Some("dolby-vision"), vrr: false });
            u.s.apply(&mut u.kit, &mut u.engine, &view, u.q.life.phase(), u.t, u.t * 1_000_000).unwrap();
            let b = u.s.built.as_ref().unwrap();
            let (sheet, window) = (lay::sheet(), b.list.as_ref().unwrap().scroll.window());
            let inner_right = sheet.right() - u.kit.space(6);
            let (s, chips) = (b.signal.as_ref().unwrap(), &u.s.signal_layout.as_ref().unwrap().1.chips);
            assert!(chips.iter().all(|c| c.frame.y == 0.0 && s.at.0 + c.frame.right() <= inner_right && s.at.1 + c.frame.h <= window.y), "{scale}: one row inside the sheet");
            assert!(chips.iter().any(|c| matches!(c.face, ChipFace::Mark("dolby-vision"))), "{scale}: the range is on the row, not under it: {chips:?}");
            let foot = b.foot.as_ref().unwrap();
            match &foot.clock {
                Some(c) => {
                    let f = c.frame();
                    assert_eq!(c.text(0), "2:38 PM");
                    assert_eq!(f.right(), inner_right, "{scale}: the inner right edge");
                    assert!(f.y >= window.y + window.h && f.y + f.h <= sheet.y + sheet.h, "{scale}: in the foot, under the list: {f:?}");
                    assert!(foot.button.frame().right() <= f.x, "{scale}: beside the button");
                }
                None => assert!(scale > 1.0, "the time fits the foot at the shipped size"),
            }
            assert!(u.lint().is_empty(), "{scale}: {:?}", u.lint());
        }
    }

    #[test]
    fn a_new_reading_redraws_the_chips_and_not_the_sheet() {
        let mut u = Up::new(Mode::Dark, 1.0, false);
        let mut view = u.q.view(&u.env, u.t);
        view.info = DisplayInfo::Hz(120);
        view.video_info = Some(VideoInfo { width: Some(1920), height: Some(1080), fps: Some(23.976), ..VideoInfo::default() });
        u.s.apply(&mut u.kit, &mut u.engine, &view, u.q.life.phase(), u.t, u.t * 1_000_000).unwrap();
        let sig = u.s.built.as_ref().unwrap().sig.clone();
        view.info = DisplayInfo::Hz(60);
        u.s.apply(&mut u.kit, &mut u.engine, &view, u.q.life.phase(), u.t + 1, (u.t + 1) * 1_000_000).unwrap();
        let b = u.s.built.as_ref().unwrap();
        assert_eq!(b.sig, sig, "the sheet is kept");
        assert_eq!(
            b.signal.as_ref().unwrap().faces,
            [ChipFace::Size("1080p".into()), ChipFace::Rate("23.976 fps".into()), ChipFace::Sync("60 Hz".into())]
        );
    }

    #[test]
    fn the_list_moves_to_show_the_focused_row_whole_at_200_percent() {
        let mut u = Up::new(Mode::Dark, 2.0, false);
        let window = u.s.built.as_ref().and_then(|b| b.list.as_ref()).map(|l| l.scroll.window()).expect("a list");
        let n = u.q.rows(&u.env).len();
        for _ in 0..n {
            u.key(K::Down);
            let id = u.engine.focus.current().expect("a focus");
            let f = u.engine.focus.frame(id).expect("a frame");
            if u.focused_row().is_some() {
                assert!(f.y >= window.y - 0.5 && f.bottom() <= window.bottom() + 0.5, "the focused row shows whole: {f:?} in {window:?}");
            }
        }
        assert!(u.s.built.as_ref().and_then(|b| b.list.as_ref()).map_or(0.0, |l| l.scroll.offset()) > 0.0, "the list moved");
        u.t += 400;
        u.s.tick(&u.kit, u.t);
    }

    #[test]
    fn what_changes_without_changing_the_layout_is_changed_in_place() {
        let mut u = Up::new(Mode::Dark, 1.0, false);
        u.key(K::Down);
        let before = (u.s.built.as_ref().map(|b| b.sig.clone()), u.s.layers(), u.kit.room().layers);
        u.key(K::Right);
        u.key(K::Right);
        u.key(K::Left);
        let after = (u.s.built.as_ref().map(|b| b.sig.clone()), u.s.layers(), u.kit.room().layers);
        assert_eq!(before, after, "a stepper's value is text in a layer that is already there");
    }

    #[test]
    fn the_card_opens_beside_the_panel_in_its_own_scope_and_goes_with_back() {
        let mut u = Up::new(Mode::Dark, 1.0, true);
        u.key(K::Ok);
        let g = u.s.geometry(&u.engine);
        assert_eq!(g["popup"]["x"], 712.0);
        assert_eq!(g["popup"]["w"], 560.0);
        assert_eq!(u.engine.focus.modal(), Some(POPUP_SCOPE));
        assert_eq!(u.engine.focus.current(), Some(Target::Option(1).id()), "on the current choice");
        assert!(u.lint().is_empty(), "{:?}", u.lint());
        u.key(K::Down);
        assert_eq!(u.engine.focus.current(), Some(Target::Option(2).id()));
        u.key(K::Back);
        assert!(u.s.popup.is_none() && u.engine.focus.modal() == Some(SCOPE));
        assert_eq!(u.focused_row(), Some(0), "the focus is back on the tile it came from");
    }

    #[test]
    fn a_card_with_more_options_than_the_screen_holds_scrolls_them_in_a_window_and_keeps_the_focused_one_whole() {
        let mut u = Up::new(Mode::Dark, 2.0, true);
        u.key(K::Ok);
        let n = u.s.popup.as_ref().map_or(0, |p| p.layout.options.len());
        assert!(n >= 4, "a card of choices");
        // more choices than the card has room for at this text size
        let many: Vec<crate::panels::quick::OptionView> = (0..14)
            .map(|i| crate::panels::quick::OptionView { label: format!("Choice number {i}"), icon: "image".into(), detail: String::new(), current: i == 0, enabled: true })
            .collect();
        let mut view = u.q.view(&u.env, u.t);
        view.popup = Some(PopupView::Pick { title: "Picture mode".into(), text: "How the picture looks.".into(), options: many, index: 0 });
        view.focus = Some(Focus::Option(0));
        let phase = u.q.life.phase();
        u.s.apply(&mut u.kit, &mut u.engine, &view, phase, u.t, u.t * 1_000_000).expect("drawn");
        let popup = u.s.popup.as_ref().unwrap();
        let (card, sheet) = (popup.layout.frame, lay::sheet());
        let at = u.kit.ui.scene.now_ns() + 2_000_000_000;
        let sheet_world = u.s.stage.group().world_at(at).props(&Props::at(sheet.x, sheet.y), (sheet.w, sheet.h));
        let card_world = popup._group.as_ref().unwrap().world_at(at).props(&Props::at(card.x, card.y), (card.w, card.h));
        assert!(card_world.x >= 0.0 && card_world.x + card.w <= sheet_world.x, "the card is beside the sheet, whole");
        let g = u.s.geometry(&u.engine);
        let (top, bottom) = (g["popup"]["y"].as_f64().unwrap(), g["popup"]["y"].as_f64().unwrap() + g["popup"]["h"].as_f64().unwrap());
        assert!(top >= 54.0 - 0.5 && bottom <= 1080.0 - 54.0 + 0.5, "the card stays inside the safe area: {top}..{bottom}");
        let shown = |g: &Value| g["popupOptions"].as_array().unwrap().iter().filter(|o| o.as_object().is_some_and(|f| f["h"].as_f64().unwrap() > 0.0)).count();
        assert!(shown(&g) > 0 && shown(&g) < 14, "some of the options are in the window: {}", shown(&g));
        assert_eq!(g["popupOffset"], 0.0);
        assert!(u.lint().is_empty(), "{:?}", u.lint());
        // down through all of them: the window follows and the focused one is always whole inside it
        for i in 1..14 {
            view.focus = Some(Focus::Option(i));
            if let Some(PopupView::Pick { index, .. }) = view.popup.as_mut() {
                *index = i;
            }
            u.s.apply(&mut u.kit, &mut u.engine, &view, phase, u.t, u.t * 1_000_000).expect("drawn");
            let g = u.s.geometry(&u.engine);
            let f = &g["popupOptions"][i];
            let window = u.s.popup.as_ref().and_then(|p| p.layout.scroll.as_ref()).map(|s| s.window).expect("a window");
            let (y, h) = (f["y"].as_f64().unwrap() as f32, f["h"].as_f64().unwrap() as f32);
            assert!(h > 0.0 && y >= window.y - 0.5 && y + h <= window.y + window.h + 0.5, "option {i} is whole inside the window: {f} in {window:?}");
        }
        assert!(g["popupOffset"].as_f64().is_some() && u.s.geometry(&u.engine)["popupOffset"].as_f64().unwrap() > 0.0);
        assert!(u.lint().is_empty(), "{:?}", u.lint());
        // a card that fits has no window
        u.key(K::Back);
    }

    #[test]
    fn the_edit_list_keeps_every_tile_name_whole_at_200_percent_by_putting_the_marks_under_the_words() {
        let mut heights = Vec::new();
        for scale in [1.0, 2.0] {
            for mode in [Mode::Dark, Mode::Light] {
                let mut u = Up::new(mode, scale, true);
                u.key(K::Down);
                u.q.held(&u.env);
                u.apply();
                let e = u.s.built.as_ref().and_then(|b| b.edit.as_ref()).expect("the edit list");
                for (i, r) in e.rows.iter().enumerate() {
                    for l in 0..r.words.len() {
                        assert!(!r.words.text(l).contains('\u{2026}'), "{mode:?} {scale}: row {i} line {l} is cut: {}", r.words.text(l));
                    }
                }
                if mode == Mode::Dark {
                    heights.push(e.row_h);
                }
                assert!(u.lint().is_empty(), "{mode:?} {scale}: {:?}", u.lint());
                // the marks stay targets inside their row
                let g = u.s.geometry(&u.engine);
                assert!(g["edit"].as_array().is_some_and(|rows| !rows.is_empty()), "{g}");
            }
        }
        assert!(heights[1] > heights[0], "a row grows with the text, as every row alike: {heights:?}");
    }

    fn level_up(mode: Mode, scale: f32, auto: bool, paused: bool) -> Up {
        let mut u = Up::new(mode, scale, true);
        u.env.theme = json!({"remote": {"quickPanelEdit": true}, "quickPanel": {"tiles": ["oled", "picture"]}, "system": {"autoBrightness": auto}});
        let temporary = paused.then(|| json!({"level": 10, "until": 1}));
        let data = json!({"on": auto, "active": auto, "level": 33, "lux": 7.0, "darkLux": 1.0, "brightLux": 150.0, "temporary": temporary});
        u.env.update(&Input::Helper { topic: crate::autobright::TOPIC.into(), data }, 0);
        u.q.open(&mut u.env, 10);
        u.apply();
        u
    }

    #[test]
    fn the_oled_row_follows_the_value_and_the_room_in_place_and_reads_clean_at_both_sizes_and_materials() {
        for mode in [Mode::Dark, Mode::Light] {
            for scale in [1.0, 2.0] {
                for (auto, paused) in [(false, false), (true, false), (true, true)] {
                    let mut u = level_up(mode, scale, auto, paused);
                    let layers = u.kit.room().layers;
                    u.key(K::Right);
                    u.key(K::Up);
                    u.key(K::Down);
                    assert_eq!(u.kit.room().layers, layers, "{mode:?} {scale} {auto} {paused}: the thumb, the fill, the figures and the pill change; nothing is made");
                    assert!(u.lint().is_empty(), "{mode:?} {scale} {auto} {paused}: {:?}", u.lint());
                }
            }
        }
    }

    #[test]
    fn a_press_on_the_track_sets_the_value_a_drag_goes_on_setting_it_once_per_step_and_a_click_on_auto_switches_it() {
        let mut u = level_up(Mode::Dark, 1.0, false, false);
        let row = u.engine.focus.frame(Target::Row(0).id()).expect("the oled row");
        let lv = u.s.built.as_ref().and_then(|b| b.list.as_ref()).and_then(|l| l.rows[0].layout.level.clone()).expect("a level row");
        let at = |x: f32, y: f32, b: u32| Sample { x, y, buttons: b, visible: true };
        let t = |n: u64| (6000 + n) * 1_000_000;
        let (track_y, th) = (row.y + lv.slider.y + lv.slider.h / 2.0, Slider::thumb_size(&u.kit));
        let x_at = |f: f32| row.x + lv.slider.x + th / 2.0 + f * (lv.slider.w - th);
        assert!(u.s.pointer(&u.kit, &mut u.engine, t(0), at(x_at(0.5), track_y, 0)).is_none());
        assert_eq!(u.s.pointer(&u.kit, &mut u.engine, t(10), at(x_at(0.5), track_y, 1)), Some((Target::Row(0), Some(Hit::Track(50.0)))));
        assert_eq!(u.s.pointer(&u.kit, &mut u.engine, t(20), at(x_at(0.501), track_y + 12.0, 1)), None, "the same step is not set again, and the pointer may stray off the track");
        assert_eq!(u.s.pointer(&u.kit, &mut u.engine, t(30), at(x_at(2.0), track_y, 1)), Some((Target::Row(0), Some(Hit::Track(100.0)))), "past the end is the end");
        assert_eq!(u.s.pointer(&u.kit, &mut u.engine, t(40), at(x_at(2.0), track_y, 0)), None, "the click that ends a drag is not another");
        // Auto
        let (ax, ay) = (row.x + lv.auto.x + lv.auto.w / 2.0, row.y + lv.auto.y + lv.auto.h / 2.0);
        u.s.pointer(&u.kit, &mut u.engine, t(50), at(ax, ay, 0));
        assert_eq!(u.s.pointer(&u.kit, &mut u.engine, t(60), at(ax, ay, 1)), None);
        assert_eq!(u.s.pointer(&u.kit, &mut u.engine, t(70), at(ax, ay, 0)), Some((Target::Row(0), Some(Hit::Auto))));
    }

    #[test]
    fn the_pin_pad_fits_the_sheet_and_reads_clean_at_200_percent_in_both_materials() {
        for mode in [Mode::Dark, Mode::Light] {
            for scale in [1.0, 2.0] {
                let mut u = Up::new(mode, scale, false);
                feed(&mut u.env, "profiles", two_people("isabel", &["nitin"]), 10);
                u.apply();
                u.key(K::Up);
                u.key(K::Left);
                u.key(K::Ok);
                let g = u.s.geometry(&u.engine);
                let sheet_bottom = g["sheet"]["y"].as_f64().unwrap() + g["sheet"]["h"].as_f64().unwrap();
                let low = g["pad"].as_array().unwrap().iter().map(|c| c["y"].as_f64().unwrap() + c["h"].as_f64().unwrap()).fold(0.0, f64::max);
                assert!(low <= sheet_bottom, "{mode:?} {scale}: the last row of keys ({low}) is inside the sheet ({sheet_bottom})");
                assert!(u.lint().is_empty(), "{mode:?} {scale}: {:?}", u.lint());
            }
        }
    }

    #[test]
    fn the_pin_pad_shows_the_glyphs_of_the_keys_in_its_head_in_place_of_the_clock_at_both_sizes() {
        for scale in [1.0, 2.0] {
            let mut u = Up::new(Mode::Dark, scale, false);
            feed(&mut u.env, "profiles", two_people("isabel", &["nitin"]), 10);
            u.apply();
            assert_eq!(u.q.view(&u.env, u.t).hints_head, Vec::new(), "none on the list");
            u.key(K::Up);
            u.key(K::Left);
            u.key(K::Ok);
            let v = u.q.view(&u.env, u.t);
            assert_eq!(v.hints_head, vec![Hint::key(Key::Ok, Action::Confirm), Hint::key(Key::Back, Action::Close)]);
            assert!(v.clock.is_empty(), "the clock gives way");
            let head = u.s.built.as_ref().map(|b| b.head._hints.len());
            assert_eq!(head, Some(2), "OK and Back, as glyphs");
            assert!(u.lint().is_empty(), "{scale}: {:?}", u.lint());
            u.key(K::Back);
            assert_eq!(u.s.built.as_ref().map(|b| b.head._hints.len()), Some(0), "the list has its own foot hints");
        }
    }

    #[test]
    fn the_pin_pad_takes_the_place_of_the_list_and_shakes_on_a_wrong_pin() {
        let mut u = Up::new(Mode::Dark, 1.0, false);
        feed(&mut u.env, "profiles", two_people("isabel", &["nitin"]), 10);
        u.apply();
        assert_eq!(u.s.geometry(&u.engine)["strip"].as_array().map(Vec::len), Some(2));
        u.key(K::Up);
        u.key(K::Left);
        u.key(K::Ok);
        let g = u.s.geometry(&u.engine);
        assert_eq!(g["pad"].as_array().map(Vec::len), Some(12), "3 by 4 keys");
        assert!(g["strip"].as_array().is_some_and(Vec::is_empty) && g["rows"].as_array().is_some_and(Vec::is_empty));
        assert!(u.lint().is_empty(), "{:?}", u.lint());
        for d in 1..=3u8 {
            u.key(K::Digit(d));
        }
        assert_eq!(u.s.built.as_ref().and_then(|b| b.pad.as_ref()).map(|p| p.filled), Some(3));
        u.key(K::Digit(4));
        let wrong = crate::kit::screen::Input::Fetched {
            tag: crate::panels::env::tags::PROFILE_SWITCH,
            status: 403,
            data: json!({"error": {"code": "wrong_pin", "triesLeft": 4}}),
        };
        u.q.answer(&wrong, &mut u.env, u.t);
        u.apply();
        assert_eq!(u.s.built.as_ref().and_then(|b| b.pad.as_ref()).map(|p| p.filled), Some(0), "the dots are cleared");
        assert!(u.s.due_at().is_some(), "the shake goes on in steps");
        let mut steps = 0;
        while let Some(due) = u.s.due_at() {
            u.t = due;
            assert!(u.s.tick(&u.kit, u.t));
            steps += 1;
            assert!(steps < 20);
        }
        assert!(steps >= 3);
    }

    #[test]
    fn the_edit_list_lifts_its_rows_the_marks_are_targets_and_the_list_follows_the_focus() {
        let mut u = Up::new(Mode::Dark, 2.0, true);
        u.key(K::Down);
        u.q.held(&u.env);
        u.apply();
        let g = u.s.geometry(&u.engine);
        assert!(g["edit"].as_array().is_some_and(|e| e.len() > 3), "{g}");
        assert!(u.q.is_editing());
        assert!(u.lint().is_empty(), "{:?}", u.lint());
        for _ in 0..12 {
            u.key(K::Down);
        }
        assert!(u.s.built.as_ref().and_then(|b| b.edit.as_ref()).is_some_and(|e| e.scroll.offset() > 0.0));
        assert!(u.lint().is_empty(), "{:?}", u.lint());
        u.key(K::Back); // puts the picked-up tile back
        u.key(K::Back);
        assert!(!u.q.is_editing() && u.s.built.as_ref().is_some_and(|b| b.edit.is_none() && b.list.is_some()));
    }

    #[test]
    fn leaving_hides_in_place_parking_frees_the_keys_and_gone_frees_the_layers() {
        let mut u = Up::new(Mode::Dark, 1.0, false);
        let with = u.kit.room().layers;
        u.q.close(&mut u.env, 2000);
        u.q.life.hide(2000);
        assert_eq!(u.q.life.phase(), Phase::Leaving);
        assert!(u.apply());
        assert_eq!(u.engine.focus.modal(), Some(SCOPE), "the keys stay with the panel while it slides out");
        u.q.life.tick(2200);
        assert_eq!(u.q.life.phase(), Phase::Parked);
        assert!(u.apply());
        assert_eq!(u.engine.focus.modal(), None);
        assert_eq!(u.kit.room().layers, with, "the layers are kept hidden for the next opening");
        assert!(u.s.stage.root().is_some_and(|r| r.group.is_inert()));
        u.q.life.tick(7000);
        assert_eq!(u.q.life.phase(), Phase::Gone);
        assert!(!u.apply());
        assert!(u.kit.room().layers > with, "the parked panel gives its layers back");
    }

    #[test]
    fn the_pointer_cues_on_hover_and_a_click_names_the_target_and_the_side_of_a_stepper() {
        let mut u = Up::new(Mode::Dark, 1.0, false);
        let f = u.engine.focus.frame(Target::Row(1).id()).expect("the picture row");
        let at = |x: f32, y: f32, b: u32| Sample { x, y, buttons: b, visible: true };
        let t = |n: u64| (2000 + n) * 1_000_000;
        assert!(u.s.pointer(&u.kit, &mut u.engine, t(0), at(f.x + 40.0, f.y + 10.0, 0)).is_none());
        assert!(u.s.stage.hover.is_shown(), "a cue under the pointer");
        assert!(u.s.pointer(&u.kit, &mut u.engine, t(10), at(f.x + 40.0, f.y + 10.0, 1)).is_none());
        let click = u.s.pointer(&u.kit, &mut u.engine, t(20), at(f.x + 40.0, f.y + 10.0, 0));
        assert_eq!(click, Some((Target::Row(1), None)));
        // over the foot button
        let foot = u.s.geometry(&u.engine)["foot"].clone();
        let (x, y) = (foot["x"].as_f64().unwrap() as f32 + 20.0, foot["y"].as_f64().unwrap() as f32 + 10.0);
        u.s.pointer(&u.kit, &mut u.engine, t(30), at(x, y, 0));
        u.s.pointer(&u.kit, &mut u.engine, t(40), at(x, y, 1));
        let click = u.s.pointer(&u.kit, &mut u.engine, t(50), at(x, y, 0));
        assert_eq!(click, Some((Target::Foot, None)));
        // a key hides the cue
        u.s.on_key(&u.kit, &mut u.engine);
        assert!(!u.s.stage.hover.is_shown());
    }

    #[test]
    fn a_click_on_the_dim_beside_the_panel_is_the_backdrop() {
        let mut u = Up::new(Mode::Dark, 1.0, false);
        let at = |x: f32, y: f32, b: u32| Sample { x, y, buttons: b, visible: true };
        let t = |n: u64| (4000 + n) * 1_000_000;
        assert_eq!(u.s.pointer(&u.kit, &mut u.engine, t(0), at(300.0, 300.0, 0)), None);
        assert_eq!(u.s.pointer(&u.kit, &mut u.engine, t(10), at(300.0, 300.0, 1)), None);
        assert_eq!(u.s.pointer(&u.kit, &mut u.engine, t(20), at(300.0, 300.0, 0)), Some((Target::Backdrop, None)));
        // a press that began on the sheet and ended on the dim is no click
        let f = u.engine.focus.frame(Target::Row(1).id()).expect("a row");
        u.s.pointer(&u.kit, &mut u.engine, t(30), at(f.x + 20.0, f.y + 10.0, 1));
        assert_eq!(u.s.pointer(&u.kit, &mut u.engine, t(40), at(300.0, 300.0, 0)), None);
    }

    #[test]
    fn the_panel_fits_the_scene_budget_with_every_tile_at_200_percent() {
        let u = Up::new(Mode::Light, 2.0, true);
        let room = u.kit.room();
        assert!(u.s.layers() < 120, "{} layers", u.s.layers());
        assert!(room.layers > 40, "the testkit starts with some room: {room:?}");
    }

    #[test]
    fn rows_are_laid_out_again_only_when_they_change() {
        let mut u = Up::new(Mode::Dark, 1.0, false);
        let laid = |u: &Up| u.s.row_cache.as_ref().expect("laid out rows").layouts.as_ptr();
        let first = laid(&u);
        u.t += 16;
        u.apply();
        assert_eq!(laid(&u), first, "the same rows");
        let mut view = u.q.view(&u.env, u.t);
        let id = view.rows[0].id.clone();
        view.rows[0].label.push_str(" and more");
        u.s.apply(&mut u.kit, &mut u.engine, &view, u.q.life.phase(), u.t, u.t * 1_000_000).unwrap();
        assert_ne!(laid(&u), first, "a row's words changed");
        let cache = u.s.row_cache.as_ref().unwrap();
        assert_eq!(cache.layouts[0].id, id);
        assert!(cache.layouts[0].label.iter().any(|line| line.contains("and more")), "{:?}", cache.layouts[0].label);
    }
}
