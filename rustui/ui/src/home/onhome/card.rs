//! The card drawn: the room row, and under it the cards as raised glass in the grid the card's room makes ([`super::layout`]).
//!
//! **The room row** is the glass slider (`kit::segmented`, hug mode) along the top; the cards scroll under it and fade under it and at the
//! foot when more follow (a feathered clip, never a hard cut). A room switch cross-fades the old cards into the new ones.
//!
//! **Each card** is a layer of glass at rest with the glyph, its words (one text layer: the room as a caption, the name on up to two lines,
//! the state, and the words of its read-outs) and, painted into one picture of the card's own, the read-outs the size offers: a brightness
//! bar, colour swatches, a row of speeds or modes, a trend line or a chart. A switch graphic is the one control that moves on its own. The
//! card in front (and those still settling back) has a [`Lift`] in place of its glass at rest: the glass at rest and the lit glass that
//! comes up with the focus, both on groups that the flowing focus scales and fades. A lift is two of the scene's groups (Home's dock and bars
//! took most of the 96 it had), so lifts are made when a card comes to the front and go once it has settled back, never more than
//! [`MAX_LIFTS`]. The glass grows with the focus, the type does not, so every word stays on whole pixels at rest and lifted; a camera's
//! picture is the exception: its picture, glyph and words all zoom together and nothing is around them.
//!
//! **What is not drawn.** Home at rest draws nothing: every layer here is retained, every motion is the compositor's (the lift's spring,
//! the scroll's track, a layer's `animate`), and a frame costs this process nothing until a key or a topic changes what is shown. Cards
//! are made only for the rows that are in view or about to be.

use super::arrange::ALL;
use super::items::{self, Item, Kind};
use super::layout::{Metrics, Plan};
use super::paint::{self, Keep};
use super::parts::{self, Line, Readout};
use super::smart::{Smart, Swatch, swatches};
use crate::home::stills::Stills;
use crate::home::surface::{HIDDEN, Lift, Z_CARDS};
use crate::kit::pane::glass_of;
use crate::kit::reflow::Reflow;
use crate::home::widgets::{Canvas, PAD_SIDE, PAD_TOP, Pictures, Words};
use crate::kit::focus::{Id, Region};
use crate::kit::motion::Beat;
use crate::kit::pane::{self, PaneKind};
use crate::kit::picture::{Fit, Picture};
use crate::kit::segmented::{self, Ask, Label, Segmented};
use crate::kit::text::role_style;
use crate::kit::button::faded;
use crate::kit::widgets::{Hover, Toggle};
use crate::kit::{Engine, Kit};
use compositor_protocol::{Backdrop, Ease, Edges, Glass, GroupPose, PoseBinding, PoseProperties, Props, Rect, Rgba, TintGradient};
use lumatv_tokens::{Radius, TypeRole};
use serde_json::Value;
use ui::components::text::{ellipsise, wrap_to};
use ui::components::{Align, Style, plate};
use ui::geometry::Frame;
use ui::group::Group;
use ui::lucent::palette::{Mode, PaletteRole};
use ui::motion::{Motion, MotionBounds, MotionToken, Settle, Units};
use ui::scene::{GlassLayer, ImageLayer, ShapeLayer};
use ui::text::Weight;

/// The first focus id of the items: one for each, in the order of the list.
pub const ITEM_ID: u32 = 20_000;
/// The most items made at once: the window of the view and, while the view moves, the one it came from.
const MAX_BUILT: usize = 24;
/// How long the cards of the window the view has left stay after it moved: the spring settles in about 300 ms.
const LINGER_MS: u64 = 500;

const Z_PANE: i32 = Z_CARDS + 3;
const Z_ART: i32 = Z_CARDS + 6;
const Z_READ: i32 = Z_CARDS + 8;
const Z_SWITCH: i32 = Z_CARDS + 9;
const Z_WORDS: i32 = Z_CARDS + 10;
const Z_CUE: i32 = Z_CARDS + 12;
const Z_ROW: i32 = Z_CARDS + 24;


/// How far the glass of the item in front grows past its cell, at each side of its longer side, and how far it rises: together they stay
/// inside the gutter, so that a lifted item never covers its neighbour and the clip at the end of a row never cuts it.
const LIFT_GROW: f32 = 9.0;
const LIFT_RISE: f32 = 4.0;

/// The scale the glass of an item in a cell of `w` by `h` lifts to: [`LIFT_GROW`] on its longer side (a small item grows by a tenth, a large one
/// by less, as a card's lift is less than a tile's).
fn lift_scale(w: f32, h: f32) -> f32 {
    1.0 + 2.0 * LIFT_GROW / w.max(h).max(1.0)
}

/// The look of the glass of an item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Glassy {
    Rest,
    /// In front: raised.
    Lit,
    /// In front and under the finger: it sinks back a little.
    Pressed,
}

/// The lit glass of an item that is in front, which is drawn over its glass at rest: the focus raises the item a clear step, so that it reads
/// from across a room. It is the theme's raised glass with the focused edge, the raised lip, sheen and shadow of the theme's field tokens;
/// under the finger the light dims and the shadow draws in to the pressed one.
fn raised(kit: &Kit, rest: Glass, pressed: bool) -> Glass {
    let fields = kit.ui.look.theme.fields;
    let dim = if pressed { 0.6 } else { 1.0 };
    Glass {
        tint: faded(kit.ui.look.colour(PaletteRole::GlassRaised), dim),
        // In the dark the raised glass alone sits within a few levels of the items at rest (host render); a wash of the theme's ink lifts it
        // clear. In the light the raised glass already clears them.
        tint_gradient: (kit.mode == Mode::Dark).then(|| {
            let ink = kit.ui.look.colour(PaletteRole::Ink);
            TintGradient { top: faded(ink, 0.24 * dim), bottom: faded(ink, 0.12 * dim) }
        }),
        edge: kit.tokens.extra(kit.mode).glass_focus_edge,
        edge_width: fields.edge_width,
        highlight: faded(fields.highlight_raised, dim),
        sheen: Some(fields.sheen),
        shadows: if pressed { fields.shadow_pressed } else { fields.shadow_raised },
        ..rest
    }
}

/// How much of the card glass's veil an item keeps at rest in the light theme: the same veil on the card's own would read as a lighter card in
/// a card. At 0.6 the items sit a step above the card (host render: 214 on 210) and the lit item clears them by about 20.
const LIGHT_REST_VEIL: f32 = 0.6;

fn thinned(c: Rgba, k: f32) -> Rgba {
    let by = |v: u8| (v as f32 * k).round() as u8;
    Rgba(by(c.0), by(c.1), by(c.2), by(c.3))
}

/// The glass of an item: a mini card, nested on the card's own glass (it has no backdrop of its own: the card's is behind it), in the
/// Lucent card material at the tile radius; raised when it is in front ([`raised`]).
pub fn item_glass(kit: &Kit, h: f32, look: Glassy, gone: bool) -> Glass {
    let mut g = glass_of(kit, PaneKind::Card, h, false, false);
    g.corner_radius = kit.tokens.radius(Radius::Tile).min(h / 2.0);
    g.backdrop = Backdrop::None;
    if kit.mode == Mode::Light {
        g.tint = thinned(g.tint, LIGHT_REST_VEIL);
        if let Some(t) = &mut g.tint_gradient {
            *t = TintGradient { top: thinned(t.top, LIGHT_REST_VEIL), bottom: thinned(t.bottom, LIGHT_REST_VEIL) };
        }
    }
    if look != Glassy::Rest {
        g = pane::decorate(kit, PaneKind::Card, raised(kit, g, look == Glassy::Pressed), false);
    }
    if gone {
        // a thing that cannot be reached lies flatter: no shadow
        g.shadows = [None, None];
    }
    g
}

fn rgb_of(c: Rgba) -> [u8; 3] {
    [c.0, c.1, c.2]
}

/// What the kit measures of the type: the card's metrics.
pub fn metrics_of(kit: &Kit) -> Metrics {
    let lines = [kit.line(TypeRole::Label), kit.line(TypeRole::Caption), kit.line(TypeRole::Title), kit.line(TypeRole::Body), kit.line(TypeRole::Display)];
    Metrics::new(kit.space(4), kit.space(4), kit.space(3), lines, kit.text_scale)
}

fn tone_colour(kit: &Kit, tone: &str) -> Rgba {
    let look = &kit.ui.look;
    match tone {
        "on" => look.accent(),
        "warn" => look.colour(PaletteRole::Warning),
        "alert" => look.colour(PaletteRole::Danger),
        "ok" => look.colour(PaletteRole::Positive),
        "info" | "warning" => look.colour(PaletteRole::Info),
        _ => look.ink2(),
    }
}

// ---- the parts of one card

/// What is drawn of a card, to tell what a change of the topic changes.
#[derive(Clone, Debug, PartialEq)]
struct Drawn {
    name: String,
    area: String,
    words: String,
    icon: String,
    gone: bool,
    on: bool,
    tone: String,
    still: u64,
    lamp: Option<([u8; 3], u8)>,
    pinned: bool,
    /// The numbers the read-outs show.
    readout: String,
    /// A notice said on the card itself.
    said: Option<String>,
}

/// One colour of a lit lamp: the picture, and where it rests when it is fully in.
struct Lit {
    layer: ImageLayer,
    at: Props,
}

struct ItemView {
    id: Id,
    key: String,
    /// What the layers were made for: the box, the words' places and the read-outs the card has. A change makes the view again.
    sig: String,
    /// The glass at rest: one layer and no group, so that a card costs the scene its layers and none of its groups (it holds 96, and
    /// Home's dock and bars take most of them). The lift stands in its place while the card is in front and until it has settled back.
    flat: GlassLayer,
    lift: Option<Lift>,
    /// When the card stopped being in front: its lift goes once it has settled.
    left_ms: Option<u64>,
    /// The box, in the scroller's space.
    rect: Frame,
    /// The box in the space of the card's holder, whose origin is the box's centre.
    local: Frame,
    /// The key of the card in the structure's reflow.
    key_n: u32,
    /// The card is dimmed (another is lifted): the reflow fades its holder.
    dim: bool,
    cell: parts::Cell,
    drawn: Option<Drawn>,
    glyph: Option<ImageLayer>,
    glyph_px: Vec<u8>,
    /// The read-outs painted into one picture of the card's own size.
    art: Option<ImageLayer>,
    still: Option<ImageLayer>,
    lit: Vec<Lit>,
    /// Layers that were crossfaded out: dropped once they are gone.
    retired: Vec<(ImageLayer, u64)>,
    words: Words,
    /// What `words` says, to make the same lines again for a camera's zoom.
    specs: Vec<(Frame, Style, String)>,
    toggle: Option<Toggle>,
    pressed: bool,
    cue: Option<ShapeLayer>,
    /// A camera's picture, glyph and words copied into the lift's group while it is lifted, so that they grow with it.
    zoomed: Option<ImageLayer>,
    zoomed_glyph: Option<ImageLayer>,
    zoomed_words: Option<Words>,
}

struct Built {
    viewport: Group,
    scroller: Group,
    region: Region,
    /// Drives `viewport`'s opacity while a room switch fades the cards in.
    _fade: Option<Motion>,
    hover: Hover,
    views: Vec<ItemView>,
    /// The structure these were made for: the grid and the room. A change of the places the cards stand at is not one: they glide.
    frame_key: String,
    /// The cards glide to their places (a pin, a resize, a hide, the sorted order taken up).
    reflow: Reflow,
    next_key: u32,
    /// How far the scroller runs.
    extent: f32,
    /// The room these cards are of.
    view: String,
    /// The first row of the view the scroller was last sent to.
    off: usize,
    /// Whether the cards fade at the top and at the foot now.
    feather: (bool, bool),
    moved_ms: u64,
    /// The previous offset, whose cards are kept while the view settles.
    from: usize,
    focus: Option<Id>,
    pressed: Option<usize>,
    hovered: (Option<usize>, Option<Frame>),
}

/// Cards of the room just left, fading out.
struct Fading {
    built: Built,
    _fade: Motion,
    until_ms: u64,
}

/// The note a card with no item makes: why there is none.
struct NoteView {
    _pane: GlassLayer,
    _art: ImageLayer,
    words: Words,
    key: String,
}

struct RoomRow {
    seg: Segmented,
    labels: Vec<Label>,
}

pub struct Card {
    w: f32,
    h: f32,
    row: Option<RoomRow>,
    built: Option<Built>,
    fading: Vec<Fading>,
    note: Option<NoteView>,
    /// Counts the structures made, to give each its own scroller region.
    epoch: u32,
    /// What the scene refused when a lift was made (the surface logs it once).
    refused: Option<String>,
}

/// What the card is told each time it is drawn.
pub struct View<'a> {
    pub smart: &'a Smart,
    pub topic: &'a Value,
    pub entered: bool,
    pub notice: Option<&'a str>,
    pub hold_ms: u64,
}

pub struct Cx<'a> {
    pub kit: &'a mut Kit,
    pub engine: &'a mut Engine,
    pub lift: &'a Lift,
    pub pictures: &'a mut Pictures,
    pub stills: &'a Stills,
    pub now_ms: u64,
    pub now_ns: u64,
    /// Added to every layer's z and to the ids the card registers with the flow: 0 for a card on Home, other where a copy is drawn over a sheet
    /// (the Add widget gallery), so that the two never share a layer order or an id.
    pub dz: i32,
    pub ids: u32,
}

fn other(e: ui::error::UiError) -> std::io::Error {
    std::io::Error::other(format!("{e}"))
}

/// The top of the row `off` in the scroller: how far the cards have moved up.
fn top_of(plan: &Plan, off: usize) -> f32 {
    plan.tops.get(off).copied().unwrap_or(0.0)
}

impl Card {
    pub fn new(_kit: &mut Kit, w: f32, h: f32, _z: i32, _entry: &Value) -> std::io::Result<Self> {
        Ok(Self { w, h, row: None, built: None, fading: Vec::new(), note: None, epoch: 0, refused: None })
    }

    /// Whether the card's text is drawn as glyph runs (the words of its first card, or true while it has none).
    pub fn is_glyph_run(&self) -> bool {
        self.built.as_ref().and_then(|b| b.views.first()).is_none_or(|v| v.words.is_glyph_run())
    }

    /// How many cards are in view.
    /// The room pills as drawn, in the card's space.
    pub fn pills(&self) -> Vec<Frame> {
        self.row.as_ref().map(|r| (0..r.seg.count()).filter_map(|i| r.seg.segment(i)).collect()).unwrap_or_default()
    }

    pub fn visible(&self) -> usize {
        self.built.as_ref().map_or(0, |b| b.views.len())
    }

    /// The cameras the card draws, with the size of the still each needs: `(id, w, h, online)`, for the stills the model asks for.
    pub fn camera_rows(&self, smart: &Smart) -> Vec<(String, u32, u32, bool)> {
        let plan = smart.plan();
        smart
            .items()
            .iter()
            .enumerate()
            .filter(|(_, i)| i.kind == Kind::Camera)
            .filter_map(|(n, i)| {
                let r = plan.rect(n, 0)?;
                Some((items::camera_of(&i.id)?.to_owned(), r.w as u32, r.h as u32, !i.gone))
            })
            .collect()
    }

    // ---- drawing

    /// Draws what the model says: the room row, the cards in view and the one in front, or the note when there is no card.
    pub fn sync(&mut self, cx: &mut Cx, v: &View) -> std::io::Result<()> {
        if let Some(i) = self.fading.iter().position(|f| cx.now_ms >= f.until_ms) {
            let gone = self.fading.remove(i);
            cx.engine.flow.drop_scroller(gone.built.region);
        }
        let items = v.smart.items();
        let plan = v.smart.plan();
        self.room(cx, v)?;
        if items.is_empty() || plan.grid.cols == 0 {
            self.drop_built(cx);
            self.draw_note(cx, v)?;
            return Ok(());
        }
        self.note = None;
        let shape = frame_key_of(v.smart);
        if self.built.as_ref().is_none_or(|b| b.frame_key != shape) {
            self.rebuild(cx, v, shape)?;
        }
        self.items(cx, v)?;
        self.focus(cx, v)?;
        Ok(())
    }

    fn drop_built(&mut self, cx: &mut Cx) {
        self.release(cx.engine);
    }

    /// The card is taken down: its lifts and scroller leave the flow.
    pub fn release(&mut self, engine: &mut Engine) {
        if let Some(b) = self.built.take() {
            for view in b.views {
                engine.flow.drop_lift(view.id);
            }
            engine.flow.drop_scroller(b.region);
        }
        for f in self.fading.drain(..) {
            engine.flow.drop_scroller(f.built.region);
        }
    }

    /// The cards' lifts go at once (two groups each), but the one under a finger: Home is hidden or a panel over it needs the room. The card in
    /// front lifts again when the card is next drawn.
    pub fn shed(&mut self, engine: &mut Engine) {
        let Some(b) = self.built.as_mut() else { return };
        for view in b.views.iter_mut().filter(|v| !v.pressed) {
            lower(engine, view);
        }
        b.focus = None;
    }

    // ---- the room row

    /// The glass slider of the rooms, at the top of the card: made again when the rooms change, its pill on the room shown and, while the
    /// focus is on the row, lit.
    fn room(&mut self, cx: &mut Cx, v: &View) -> std::io::Result<()> {
        let rooms = v.smart.rooms();
        if rooms.is_empty() || v.smart.plan().grid.heading.is_none() {
            self.row = None;
            return Ok(());
        }
        let kit = &mut *cx.kit;
        // the "+" that lists the hidden rooms ends the row, as quiet as a pill can be: an icon, never chosen
        let mut labels = Label::words(&v.smart.room_labels());
        let plus = v.smart.has_plus().then_some(labels.len());
        if plus.is_some() {
            labels.push(Label::Icon("plus".into()));
        }
        let fresh = self.row.as_ref().is_none_or(|r| r.labels != labels);
        if fresh {
            let kept = cx.engine.flow.kept(cx.lift.id).ok_or_else(|| std::io::Error::other("the card's kept group"))?;
            let seg = Segmented::new(kit, Some(kept), (PAD_SIDE, PAD_TOP), Z_ROW + cx.dz, segmented::Spec { labels: labels.clone(), ask: Ask::Hug(self.w), role: TypeRole::Label, dimmed: false })?;
            self.row = Some(RoomRow { seg, labels });
        }
        let Some(row) = self.row.as_mut() else { return Ok(()) };
        let chosen = v.smart.room_index();
        let cursor = if v.entered && v.smart.room_focused() { if v.smart.plus_focused() { plus } else { chosen } } else { None };
        row.seg.set(kit, segmented::State { chosen, cursor, hover: v.smart.hovered_room() }, fresh)?;
        Ok(())
    }

    // ---- the structure

    /// The structure: the viewport that clips, feathers and cross-fades a room switch, the scroller that moves under it and the
    /// track that moves it. The views are made by [`Self::items`]. A room that was left fades out as the new one fades in.
    fn rebuild(&mut self, cx: &mut Cx, v: &View, frame_key: String) -> std::io::Result<()> {
        let fade_ms = cx.kit.beat_ms(Beat::Card);
        let switched = self.built.as_ref().is_some_and(|b| b.view != v.smart.view()) && fade_ms > 0;
        for f in self.fading.drain(..) {
            cx.engine.flow.drop_scroller(f.built.region);
        }
        if let Some(mut old) = self.built.take() {
            if switched {
                for view in &mut old.views {
                    lower(cx.engine, view);
                    cx.engine.flow.drop_lift(view.id);
                }
                let track = fade(cx.kit, &old.viewport, 1.0, 0.0, fade_ms).map_err(other)?;
                self.fading.push(Fading { built: old, _fade: track, until_ms: cx.now_ms + u64::from(fade_ms) + 100 });
            } else {
                for view in old.views {
                    cx.engine.flow.drop_lift(view.id);
                }
                cx.engine.flow.drop_scroller(old.region);
            }
        }
        let plan = v.smart.plan();
        let kept = cx.engine.flow.kept(cx.lift.id).ok_or_else(|| std::io::Error::other("the card's kept group"))?.id();
        let scene = cx.kit.ui.scene.clone();
        let viewport = scene.group(Some(kept), GroupPose::at(PAD_SIDE, PAD_TOP)).map_err(other)?;
        let track = if switched { Some(fade(cx.kit, &viewport, 0.0, 1.0, fade_ms).map_err(other)?) } else { None };
        let off = v.smart.offset();
        let feather = (off > 0, off < plan.max_offset());
        let (clip, edges) = viewport_clip(plan, off, feather, self.w);
        viewport.set_clip_feathered(Some(clip), edges);
        let scroller = scene.group(Some(viewport.id()), GroupPose::IDENTITY).map_err(other)?;
        self.epoch += 1;
        let region = Region(ITEM_ID + cx.ids + (self.epoch & 1));
        let extent = top_of(plan, plan.max_offset());
        cx.engine.flow.scroller(&scene, region, &scroller, GroupPose::IDENTITY, false, extent).map_err(other)?;
        let _ = cx.engine.flow.scroll_snap(region, top_of(plan, off));
        self.built = Some(Built { viewport, scroller, region, _fade: track, hover: Hover::new(Z_CUE + cx.dz), views: Vec::new(), frame_key, reflow: Reflow::new(&scene, cx.engine.flow.spec, GLIDES), next_key: 0, extent, view: v.smart.view().to_owned(), off, feather, moved_ms: 0, from: off, focus: None, pressed: None, hovered: (None, None) });
        Ok(())
    }

    /// The views of the cards in the window, made when they come into it and dropped when they have gone from it, and what they say.
    fn items(&mut self, cx: &mut Cx, v: &View) -> std::io::Result<()> {
        let plan = v.smart.plan();
        let Some(built) = self.built.as_mut() else { return Ok(()) };
        let off = v.smart.offset();
        // the places changed (a pin, a resize, a hide): the scroller runs as far as the new rows go
        let extent = top_of(plan, plan.max_offset());
        if extent != built.extent {
            built.extent = extent;
            let scene = cx.kit.ui.scene.clone();
            cx.engine.flow.scroller(&scene, built.region, &built.scroller, GroupPose::IDENTITY, false, extent).map_err(other)?;
            let _ = cx.engine.flow.scroll_snap(built.region, top_of(plan, off));
        }
        let feather = (off > 0, off < plan.max_offset());
        if off != built.off || feather != built.feather {
            if off != built.off {
                built.from = built.off;
                built.off = off;
                built.moved_ms = cx.now_ms;
                let _ = cx.engine.flow.scroll_to(built.region, top_of(plan, off));
            }
            built.feather = feather;
            let (clip, edges) = viewport_clip(plan, off, feather, self.w);
            built.viewport.set_clip_feathered(Some(clip), edges);
        }
        let mut want = plan.window(off);
        if cx.now_ms < built.moved_ms + LINGER_MS {
            for i in plan.window(built.from) {
                if !want.contains(&i) {
                    want.push(i);
                }
            }
        }
        want.truncate(MAX_BUILT);
        // views for cards that are not wanted, or whose layers were made for something else, go
        let sigs: Vec<(String, String)> = want.iter().filter_map(|&i| Some((v.smart.items()[i].id.clone(), sig_of(v.smart, i)?))).collect();
        let (keep, gone): (Vec<ItemView>, Vec<ItemView>) = std::mem::take(&mut built.views).into_iter().partition(|view| sigs.iter().any(|(k, s)| *k == view.key && *s == view.sig));
        // a card whose layers are made again for its new box starts from the old one
        let mut again: Vec<(String, u32, Frame)> = Vec::new();
        for view in gone {
            cx.engine.flow.drop_lift(view.id);
            if sigs.iter().any(|(k, _)| *k == view.key) {
                again.push((view.key.clone(), view.key_n, view.rect));
            } else {
                built.reflow.remove(view.key_n);
            }
        }
        built.views = keep;
        built.reflow.spec = cx.engine.flow.spec;
        let scene = cx.kit.ui.scene.clone();
        let Built { scroller, views, hover, hovered: was_hovered, pressed: was_pressed, focus: front, reflow, next_key, .. } = built;
        for &i in &want {
            let item = &v.smart.items()[i];
            if views.iter().any(|view| view.key == item.id) {
                continue;
            }
            let (Some(rect), Some(cell)) = (plan.rect(i, 0), v.smart.cell(i)) else { continue };
            let Some(sig) = sig_of(v.smart, i) else { continue };
            let (key_n, start) = match again.iter().position(|(k, ..)| *k == item.id) {
                Some(p) => {
                    let (_, k, from) = again.remove(p);
                    (k, from)
                }
                None => {
                    *next_key += 1;
                    (*next_key, rect)
                }
            };
            let holder = scene.group(Some(scroller.id()), GroupPose::IDENTITY).map_err(other)?;
            reflow.add(key_n, holder, Some(scroller.id()), start);
            let Some(holder) = reflow.holder(key_n) else { continue };
            let view = make_view(cx, holder, &scene, v, item, rect, cell, sig, key_n)?;
            views.push(view);
        }
        for (_, k, _) in again {
            reflow.remove(k);
        }
        let mut glides: Vec<(u32, Frame)> = Vec::new();
        for view in views.iter_mut() {
            let Some(i) = v.smart.items().iter().position(|it| it.id == view.key) else { continue };
            let item = v.smart.items()[i].clone();
            let Some(rect) = plan.rect(i, 0) else { continue };
            // a card that moved (the grid was made again for the same items): its glass goes there
            view.rect = rect;
            glides.push((view.key_n, rect));
            let Some(holder) = reflow.holder(view.key_n) else { continue };
            let done = update_view(cx, holder, view, &item, i, v);
            let dim = v.smart.dimmed(i);
            if dim != view.dim {
                view.dim = dim;
                reflow.set_opacity(view.key_n, if dim { DIMMED } else { 1.0 });
            }
            done?;
        }
        reflow.retarget(&glides);
        reflow.tidy();
        // the lift of a card that has settled back goes: the glass at rest looks the same
        for view in views.iter_mut() {
            if view.lift.is_some() && Some(view.id) != *front && !view.pressed && view.left_ms.is_some_and(|at| cx.now_ms >= at + SETTLE_MS) {
                lower(cx.engine, view);
            }
        }
        // the pointer's cue and the press
        let hovered = v.smart.hovered();
        let spot = v.smart.hovered_control();
        if *was_hovered != (hovered, spot) {
            *was_hovered = (hovered, spot);
            let target = hovered.and_then(|h| plan.rect(h, 0)).map(|r| {
                let r = spot.map_or(r, |f| Frame::new(r.x + f.x, r.y + f.y, f.w, f.h));
                (r, cx.kit.tokens.radius(Radius::Tile).min(r.h / 2.0))
            });
            hover.show(cx.kit, scroller, target);
        }
        let pressed = v.smart.pressed().map(|(i, _)| i);
        if *was_pressed != pressed {
            for view in views.iter_mut() {
                let is = pressed.is_some_and(|p| v.smart.items().get(p).is_some_and(|it| it.id == view.key));
                if is != view.pressed {
                    let holds = v.smart.items().iter().find(|it| it.id == view.key).is_some_and(|it| it.hold != items::Hold::Nothing);
                    let Some(holder) = reflow.holder(view.key_n) else { continue };
                    press_view(cx, holder, view, is, holds, v.hold_ms)?;
                }
            }
            *was_pressed = pressed;
        }
        Ok(())
    }

    /// The card in front lifts, the one that was lifts back: the flowing focus, from wherever each is. The lift of the one that comes to the
    /// front is made now, and the one that was in front keeps its own until it has settled back.
    pub fn take_refused(&mut self) -> Option<String> {
        self.refused.take()
    }

    fn focus(&mut self, cx: &mut Cx, v: &View) -> std::io::Result<()> {
        let Some(built) = self.built.as_mut() else { return Ok(()) };
        let want = (v.entered && !v.smart.room_focused()).then(|| v.smart.focused()).flatten().and_then(|i| built.views.iter().find(|view| view.key == v.smart.items()[i].id).map(|view| view.id));
        // a card whose view was made again keeps its id, so the lift is also owed when the one in front has none
        let bare = want.is_some_and(|id| built.views.iter().any(|view| view.id == id && view.lift.is_none()));
        if want != built.focus || bare {
            let Built { views, focus, reflow, .. } = built;
            if let Some(at) = want.and_then(|id| views.iter().position(|view| view.id == id))
                && views[at].lift.is_none()
            {
                let Some(holder) = reflow.holder(views[at].key_n) else { return Ok(()) };
                if let Err(first) = raise(cx, holder, &mut views[at]) {
                    // the scene is full: the lifts of the cards that have left the front go at once (they are the optional ones), then it is tried again
                    for other in views.iter_mut().enumerate().filter(|(i, v)| *i != at && !v.pressed).map(|(_, v)| v) {
                        lower(cx.engine, other);
                    }
                    let Some(holder) = reflow.holder(views[at].key_n) else { return Ok(()) };
                    if let Err(e) = raise(cx, holder, &mut views[at]) {
                        self.refused = Some(format!("the lift of {} was refused: {first}, then {e}", views[at].key));
                        return Err(e);
                    }
                }
            }
            if let Some(view) = focus.and_then(|id| views.iter_mut().find(|view| view.id == id)) {
                view.left_ms = Some(cx.now_ms);
            }
            trim(cx, views, want);
            let _ = cx.engine.flow.go(*focus, want, cx.now_ns);
            *focus = want;
        }
        Ok(())
    }

    // ---- the note

    /// The card with no item: one plate that says why, with its glyph (the helper's own words).
    fn draw_note(&mut self, cx: &mut Cx, v: &View) -> std::io::Result<()> {
        let (title, sub, tone) = super::note_of(v.topic);
        let key = format!("{title}|{sub}|{tone}");
        if self.note.as_ref().is_some_and(|n| n.key == key) {
            return Ok(());
        }
        let kit = &mut *cx.kit;
        let m = metrics_of(kit);
        let height = self.h.min(m.compact_h().max(m.mini_h())).floor();
        let top = ((self.h - height) / 2.0).max(0.0).floor();
        let frame = Frame::new(0.0, top, self.w.floor(), height);
        let colour = tone_colour(kit, tone);
        let (ink, ink2) = (kit.ui.look.ink(), kit.ui.look.ink2());
        let kept = cx.engine.flow.kept(cx.lift.id).ok_or_else(|| std::io::Error::other("the card's kept group"))?;
        let scene = kit.ui.scene.clone();
        let pane = scene.adopting(kept, || kit.ui.scene.glass(frame.w as u32, frame.h as u32, Z_PANE + cx.dz, item_glass(kit, frame.h, Glassy::Rest, false), Props::at(PAD_SIDE + frame.x, PAD_TOP + frame.y)));
        let g = m.glyph.min(frame.h - 2.0 * m.pad_y);
        let glyph_x = m.pad_x;
        let mut art = scene.adopting(kept, || kit.ui.scene.image(frame.w as u32, frame.h as u32, Z_ART + cx.dz, Props::at(PAD_SIDE + frame.x, PAD_TOP + frame.y)))?;
        art.clear();
        let (aw, ah) = (art.width(), art.height());
        {
            let chevron_side = (m.caption * 0.8).round() as u32;
            let mut canvas = Canvas { px: art.pixels_mut(), w: aw, h: ah };
            if let Some(px) = kit.icons.draw("house-wifi", g as u32, colour).or_else(|| cx.pictures.get("base/house-wifi").map(|p| p.fitted(g as u32, g as u32, Fit::Contain).rgba)) {
                let pic = Picture { width: g as u32, height: g as u32, rgba: px };
                canvas.picture(&pic, glyph_x as i32, ((frame.h - g) / 2.0).round() as i32, g as u32, g as u32);
            }
            if let Some(px) = kit.icons.draw("chevron-right", chevron_side, ink2) {
                let pic = Picture { width: chevron_side, height: chevron_side, rgba: px };
                canvas.picture(&pic, (frame.w - m.pad_x) as i32 - chevron_side as i32, ((frame.h - chevron_side as f32) / 2.0).round() as i32, chevron_side, chevron_side);
            }
        }
        art.damage(None);
        let label = role_style(kit, TypeRole::Label, Some(Weight::SemiBold), ink, Align::Left);
        let caption = role_style(kit, TypeRole::Caption, None, ink2, Align::Left);
        let x = glyph_x + g + 12.0;
        let tw = (frame.w - x - m.pad_x - 28.0).max(20.0);
        let y = ((frame.h - m.label - m.caption) / 2.0).floor();
        let lines = vec![(Frame::new(x, y, tw, m.label), label, ellipsise(&mut kit.ui.fonts, &title, label.ty, tw)), (Frame::new(x, y + m.label, tw, m.caption), caption, ellipsise(&mut kit.ui.fonts, &sub, caption.ty, tw))];
        let mut words = scene.adopting(kept, || Words::new(kit, Frame::new(0.0, 0.0, frame.w, frame.h), Z_WORDS + cx.dz, lines))?;
        words.set_props(Props::at(PAD_SIDE + frame.x, PAD_TOP + frame.y));
        self.note = Some(NoteView { _pane: pane, _art: art, words, key });
        Ok(())
    }

    /// The lint's view of the card: the room row, and the words of each card in view, in its box.
    #[allow(clippy::too_many_arguments)]
    pub fn lint(&self, kit: &mut Kit, lint: &mut crate::kit::lint::Lint, name: &str, card: Frame, off: (f32, f32), bounds: Frame, paint: Rgba) {
        let origin = (card.x + PAD_SIDE, card.y + PAD_TOP);
        if let Some(row) = &self.row {
            let rows = lint.panel(&format!("{name}.rooms"), Frame::new(origin.0, origin.1, self.w, row.seg.frame().h), paint, true);
            row.seg.feed_lint(kit, lint, &format!("{name}.rooms"), rows);
        }
        for view in self.built.iter().flat_map(|b| &b.views) {
            let cell = Frame::new(origin.0 + view.rect.x - off.0, origin.1 + view.rect.y - off.1, view.rect.w, view.rect.h);
            // a card scrolled out, or faded at an edge of the view, is not read
            if cell.x < origin.0 + bounds.x - 1.0 || cell.y < origin.1 + bounds.y - 1.0 || cell.right() > origin.0 + bounds.right() + 1.0 || cell.bottom() > origin.1 + bounds.bottom() + 1.0 {
                continue;
            }
            // a camera's picture is under its words: they are read on the plate, whatever the picture is
            let shown = if view.still.is_some() && view.drawn.as_ref().is_some_and(|d| d.still != 0) { plate_for(kit) } else { paint };
            let panel = lint.panel(&format!("{name}.{}", view.key), cell, shown, true);
            let g = view.cell.header.glyph;
            // what is seen of the glyph is its drawing, which stands in from its box ([`parts::optical`])
            let o = parts::optical(g.w);
            lint.word_at(&format!("{name}.{}.glyph", view.key), Frame::new(cell.x + g.x + o, cell.y + g.y + o, g.w - 2.0 * o, g.h - 2.0 * o), kit.ui.look.ink2(), g.h as u32, true, Some(panel));
            view.words.lint(kit, lint, &format!("{name}.{}", view.key), (origin.0 - off.0 + view.rect.x - view.local.x, origin.1 - off.1 + view.rect.y - view.local.y), Some(panel));
        }
        if let Some(n) = &self.note {
            n.words.lint(kit, lint, &format!("{name}.note"), (card.x, card.y), None);
        }
    }

    /// The cards' lifted plates, for the lint's check that no clip squares one off.
    pub fn plates(&self, engine: &Engine, at_ns: u64) -> Vec<(String, Frame, Option<Frame>)> {
        let Some(b) = &self.built else { return Vec::new() };
        b.views.iter().filter_map(|view| engine.flow.lifted_plate(view.id, at_ns).map(|(f, c)| (view.key.clone(), f, c))).collect()
    }


    /// What each card in the window says of its state, for the tests of what the screen shows.
    #[cfg(test)]
    pub fn words_drawn(&self) -> Vec<(String, String)> {
        let Some(b) = &self.built else { return Vec::new() };
        b.views.iter().filter_map(|v| v.drawn.as_ref().map(|d| (v.key.clone(), d.words.clone()))).collect()
    }

    /// The cards in front whose lift is made and on the screen.
    pub fn focus_shown(&self, engine: &Engine, at_ns: u64) -> Vec<String> {
        let Some(b) = &self.built else { return Vec::new() };
        b.views.iter().filter(|view| Some(view.id) == b.focus && view.lift.is_some() && engine.flow.lifted_plate(view.id, at_ns).is_some_and(|(f, _)| f.w > 0.0)).map(|view| view.key.clone()).collect()
    }

    /// The holders the cards hang under, for the depth test.
    #[cfg(test)]
    pub fn holders(&self) -> Vec<&Group> {
        let Some(b) = &self.built else { return Vec::new() };
        b.views.iter().filter_map(|view| b.reflow.holder(view.key_n)).collect()
    }

    pub fn view_count(&self) -> usize {
        self.built.as_ref().map_or(0, |b| b.views.len())
    }
}

/// A track that takes `group`'s opacity from `from` to `to` over `ms`, on the compositor's clock. Dropping it frees the group's binding.
fn fade(kit: &Kit, group: &Group, from: f32, to: f32, ms: u32) -> Result<Motion, ui::error::UiError> {
    let track = kit.ui.scene.motion(0.0, MotionBounds::range(0.0, 1.0, Units::Progress))?;
    let pose = |opacity: f32| GroupPose { opacity, ..GroupPose::IDENTITY };
    group.bind(&track, PoseBinding { values: [0.0, 1.0], from: pose(from), to: pose(to), properties: PoseProperties::OPACITY })?;
    track.settle(Some(1.0), Some(0.0), Settle::Timed(MotionToken { duration_ms: ms, ease: Ease::Out }))?;
    Ok(track)
}

/// The clip of the viewport the cards scroll under, in the content box, and how it fades. Across the scroll it leaves a margin for a lifted
/// card's growth and its shadow. Along it the view is the grid's own: the foot fades by a third of a card where more follow, and the top
/// never does, for the view moves by whole rows and the row at the top is whole, a gutter under the room row. An end with nothing beyond it is
/// as tight as a gutter, so that a card at the end is never cut or faded.
fn viewport_clip(plan: &Plan, _off: usize, feather: (bool, bool), w: f32) -> (Rect, Edges) {
    let g = &plan.grid;
    let mx = PAD_SIDE - 8.0;
    let near = g.gap - 1.0;
    let fade = (g.cell.1 / 3.0).round();
    let top = g.origin.1;
    let view = plan.view_h();
    // the top never fades: the view moves by whole rows, so the row at the top is whole and a gutter under the room row
    let (y0, t) = (top - near, 0.0);
    let (y1, b) = if feather.1 { (top + view, fade) } else { (top + view + near, 0.0) };
    (Rect { x: -mx, y: y0, w: w + 2.0 * mx, h: y1 - y0 }, Edges::new(0.0, 0.0, t, b))
}

/// The structure the views are made for: the grid, the room, and every card's id, size and place.
fn frame_key_of(smart: &Smart) -> String {
    let g = &smart.plan().grid;
    format!("{} {:?}/{:?} {:?}|{}|{}", g.cols, g.cell, g.origin, g.heading, smart.view(), smart.items().is_empty())
}

/// What a card's layers are made for: its box, where its words and read-outs stand, and how many words the read-outs have.
fn sig_of(smart: &Smart, i: usize) -> Option<String> {
    let item = smart.items().get(i)?;
    let rect = smart.plan().rect(i, 0)?;
    let cell = smart.cell(i)?;
    Some(format!("{}x{}|{:?}|{}|{}|{}|{}", rect.w, rect.h, cell, item.ctl.steps.len(), item.ctl.modes.len(), swatches(item).len(), smart.view() == ALL))
}

// ---- one card

fn grey(kit: &Kit) -> Rgba {
    kit.ui.look.theme.materials.track_off
}

/// The words of a card as lines: the room (up to two, in capitals), the name (up to two), the state, and the words of the read-outs; each
/// with its box in the card, its style and its text. A part with no place has an empty box and says nothing.
fn line_specs(kit: &mut Kit, item: &Item, cell: &parts::Cell, caption: Option<&str>, said: Option<&str>, m: &Metrics) -> Vec<(Frame, Style, String)> {
    let (ink, ink2) = (kit.ui.look.ink(), kit.ui.look.ink2());
    let h = &cell.header;
    let none = Frame::new(h.name.x, h.name.y, 0.0, 0.0);
    let mut out = Vec::new();
    let cap = text_style(kit, Line::Caption, ink2, false);
    let caps = match (h.caption, caption) {
        (Some(f), Some(t)) => wrap_to(&mut kit.ui.fonts, t, cap.ty, f.w, usize::from(h.caption_lines)).into_iter().map(|l| ellipsise(&mut kit.ui.fonts, &l, cap.ty, f.w)).collect(),
        _ => Vec::new(),
    };
    for k in 0..2 {
        match (h.caption, caps.get(k)) {
            (Some(f), Some(t)) => out.push((Frame::new(f.x, f.y + k as f32 * m.caption, f.w, m.caption), cap, t.clone())),
            _ => out.push((none, cap, String::new())),
        }
    }
    let name = text_style(kit, h.name_line, ink, true);
    let names: Vec<String> = wrap_to(&mut kit.ui.fonts, &item.title(), name.ty, h.name.w, usize::from(h.name_lines)).into_iter().map(|l| ellipsise(&mut kit.ui.fonts, &l, name.ty, h.name.w)).collect();
    for k in 0..2 {
        match names.get(k) {
            Some(t) => out.push((Frame::new(h.name.x, h.name.y + k as f32 * h.name_line.height(m), h.name.w, h.name_line.height(m)), name, t.clone())),
            None => out.push((none, name, String::new())),
        }
    }
    match h.state {
        Some(f) => out.push((f, cap, ellipsise(&mut kit.ui.fonts, said.unwrap_or(&item.words), cap.ty, f.w))),
        None => out.push((none, cap, String::new())),
    }
    for s in &cell.spots {
        let shape = s.shape;
        match s.kind {
            Readout::Target => {
                if let Some(t) = item.ctl.target {
                    out.push((shape, role_style(kit, TypeRole::Title, Some(Weight::SemiBold), ink, Align::Right), degrees(t)));
                }
            }
            Readout::Current => {
                let mut said = item.ctl.current.map_or_else(String::new, |c| format!("Now {}", degrees(c)));
                if let Some(hum) = item.ctl.humidity {
                    said.push_str(&format!(" \u{b7} {}% humidity", hum.round()));
                }
                out.push((shape, text_style(kit, Line::Body, ink2, false), said));
            }
            Readout::Speed | Readout::Modes => {
                let (labels, chosen) = segments_of(item, s.kind);
                let n = labels.len().max(1) as f32;
                let line = m.label;
                for (k, label) in labels.iter().enumerate() {
                    let f = Frame::new(shape.x + k as f32 * shape.w / n, (shape.y + (shape.h - line) / 2.0).round(), shape.w / n, line);
                    let on = chosen == Some(k);
                    let style = role_style(kit, TypeRole::Label, on.then_some(Weight::SemiBold), if on { ink } else { ink2 }, Align::Centre);
                    out.push((f, style, ellipsise(&mut kit.ui.fonts, label, style.ty, f.w - 8.0)));
                }
            }
            _ => {}
        }
    }
    out
}

/// A temperature as the card writes it: whole when it is, else to the tenth.
fn degrees(v: f64) -> String {
    if (v - v.round()).abs() < 0.05 { format!("{:.0}\u{b0}", v) } else { format!("{v:.1}\u{b0}") }
}

/// The words of the segments of a fan's speeds or a thermostat's modes, and the one it is at.
fn segments_of(item: &Item, kind: Readout) -> (Vec<String>, Option<usize>) {
    if kind == Readout::Modes {
        let words = item.ctl.modes.iter().map(|m| title_case(m)).collect();
        return (words, item.ctl.modes.iter().position(|m| *m == item.ctl.mode));
    }
    let steps = &item.ctl.steps;
    let words = match steps.len() {
        2 => vec!["Low".to_owned(), "High".to_owned()],
        3 => vec!["Low".to_owned(), "Medium".to_owned(), "High".to_owned()],
        _ => steps.iter().map(|p| format!("{p}%")).collect(),
    };
    (words, (item.ctl.speed > 0).then(|| (item.ctl.speed as usize - 1).min(steps.len().saturating_sub(1))))
}

fn title_case(word: &str) -> String {
    let mut chars = word.replace('_', " ").chars().collect::<Vec<_>>();
    if let Some(c) = chars.first_mut() {
        *c = c.to_ascii_uppercase();
    }
    chars.into_iter().collect()
}

#[allow(clippy::too_many_arguments)]
fn make_view(cx: &mut Cx, scroller: &Group, scene: &ui::scene::Scene, v: &View, item: &Item, rect: Frame, cell: &parts::Cell, sig: String, key_n: u32) -> std::io::Result<ItemView> {
    // the card's layers are drawn around its holder's origin, its centre, which is what lets the box glide
    let local = Frame::new(-rect.w / 2.0, -rect.h / 2.0, rect.w, rect.h);
    // the thing's own number, not its place: a card kept when others move would otherwise share the id of the card that takes its old place, and each would drop the other's lift
    let id = Id(ITEM_ID + cx.ids + key_n);
    let kit = &mut *cx.kit;
    let flat = scene.adopting(scroller, || kit.ui.scene.glass(rect.w as u32, rect.h as u32, Z_PANE + cx.dz, item_glass(kit, rect.h, Glassy::Rest, item.gone), Props::at(local.x, local.y)));
    let m = metrics_of(kit);
    let caption = (v.smart.view() == ALL && !item.area.is_empty()).then_some(item.area.as_str());
    let specs = line_specs(kit, item, cell, caption, None, &m);
    let mut words = scene.adopting(scroller, || Words::new(kit, Frame::new(0.0, 0.0, rect.w, rect.h), Z_WORDS + cx.dz, specs.clone()))?;
    words.set_props(Props::at(local.x, local.y));
    let toggle = cell.spots.iter().find(|s| s.kind == Readout::Switch).map(|s| {
        let at = Frame::new(local.x + s.shape.x, local.y + s.shape.y, s.shape.w, s.shape.h);
        scene.adopting(scroller, || Toggle::new(kit, at, Z_SWITCH + cx.dz, item.on))
    });
    Ok(ItemView { id, key: item.id.clone(), sig, flat, lift: None, left_ms: None, rect, local, key_n, dim: false, cell: cell.clone(), drawn: None, glyph: None, glyph_px: Vec::new(), art: None, still: None, zoomed: None, zoomed_glyph: None, zoomed_words: None, lit: Vec::new(), retired: Vec::new(), words, specs, toggle, pressed: false, cue: None })
}

/// How long after a card left the front its lift is kept: the spring that puts it back settles in about 300 ms.
const SETTLE_MS: u64 = 600;
/// The most lifts the cards keep at once (each is two of the scene's groups): the card in front, those settling back, and one more.
const MAX_LIFTS: usize = 5;
/// The most cards that glide at once in a structure (each takes a group and two tracks of the engine's 64).
const GLIDES: usize = 12;
/// How much of a card shows while another is lifted and it cannot be a target.
const DIMMED: f32 = 0.45;

/// The look of the lit glass of a card in front: the raised glass of a card, but none for a picture (a camera's still), whose focus is its zoom
/// alone, with no lighter plate or edge behind it.
fn lit_look(view: &ItemView) -> Glassy {
    if view.still.is_some() {
        Glassy::Rest
    } else if view.pressed {
        Glassy::Pressed
    } else {
        Glassy::Lit
    }
}

/// A camera's picture, glyph and words copied into its lift's group, so that they grow with the lift in the shape they are drawn in. They
/// stand in for the ones at rest until the lift goes.
fn zoom_still(kit: &mut Kit, engine: &Engine, view: &mut ItemView, pic: &Picture, dz: i32) {
    let (w, h) = (view.rect.w as u32, view.rect.h as u32);
    let radius = kit.tokens.radius(Radius::Tile).min(view.rect.h / 2.0);
    let scene = kit.ui.scene.clone();
    let made = view.lift.as_ref().and_then(|l| l.adopting(engine, &scene, || kit.ui.scene.image(w, h, Z_ART + dz - 1, Props::at(0.0, 0.0))));
    let Some(Ok(mut layer)) = made else { return };
    paint_still(kit, &mut layer, pic, radius, label_top(&view.cell));
    if let Some(still) = &view.still {
        still.set(HIDDEN);
    }
    view.zoomed = Some(layer);
    let g = view.cell.header.glyph;
    let side = g.w as u32;
    let glyph = view.lift.as_ref().and_then(|l| {
        l.adopting(engine, &scene, || {
            let mut img = kit.ui.scene.image(side, side, Z_ART + dz, Props::at(g.x, g.y)).ok()?;
            paint_glyph(&mut img, &view.glyph_px);
            Some(img)
        })
    });
    if let Some(Some(img)) = glyph {
        if let Some(own) = &view.glyph {
            own.set(HIDDEN);
        }
        view.zoomed_glyph = Some(img);
    }
    let specs = view.specs.clone();
    let words = view.lift.as_ref().and_then(|l| l.adopting(engine, &scene, || Words::new(kit, Frame::new(0.0, 0.0, w as f32, h as f32), Z_WORDS + dz, specs)));
    if let Some(Ok(mut words)) = words {
        words.set_props(Props::at(0.0, 0.0));
        view.words.set_props(HIDDEN);
        view.zoomed_words = Some(words);
    }
    if let Some(lift) = &view.lift {
        // a still that came after the lift was made: no lit plate behind it either
        lift.lit.restyle(item_glass(kit, view.rect.h, Glassy::Rest, false));
    }
}

/// The top of a card's words (the caption, else the name): where the plate under a camera's label starts.
fn label_top(cell: &parts::Cell) -> f32 {
    cell.header.caption.map_or(cell.header.name.y, |c| c.y)
}

/// The lift of a card that is to come to the front (or is pressed): made now, its glass standing in the place of the glass at rest.
fn raise(cx: &mut Cx, scroller: &Group, view: &mut ItemView) -> std::io::Result<()> {
    view.left_ms = None;
    if view.lift.is_some() {
        return Ok(());
    }
    let kit = &mut *cx.kit;
    let gone = view.drawn.as_ref().is_some_and(|d| d.gone);
    let lift = Lift::nested(kit, cx.engine, scroller, view.id, view.local, Z_PANE + cx.dz, PaneKind::Card, lift_scale(view.rect.w, view.rect.h), LIFT_RISE)?;
    lift.pane.restyle(item_glass(kit, view.rect.h, Glassy::Rest, gone));
    lift.lit.restyle(item_glass(kit, view.rect.h, lit_look(view), gone));
    view.flat.set(HIDDEN);
    view.lift = Some(lift);
    if let Some(pic) = items::camera_of(&view.key).and_then(|c| cx.stills.picture(c)) {
        zoom_still(kit, &*cx.engine, view, pic, cx.dz);
    }
    Ok(())
}

/// The lift of a card that is at rest goes, and the glass at rest is shown again where it was: the two look the same at rest.
fn lower(engine: &mut Engine, view: &mut ItemView) {
    if view.lift.take().is_some() {
        engine.flow.drop_lift(view.id);
    }
    let at = Props::at(view.local.x, view.local.y);
    if view.zoomed.take().is_some()
        && let Some(still) = &view.still
    {
        still.set(at);
    }
    if view.zoomed_glyph.take().is_some()
        && let Some(own) = &view.glyph
    {
        let g = view.cell.header.glyph;
        own.set(Props::at(view.local.x + g.x, view.local.y + g.y));
    }
    if view.zoomed_words.take().is_some() {
        view.words.set_props(at);
    }
    view.left_ms = None;
    view.flat.set(at);
}

/// Keeps the lifts to [`MAX_LIFTS`]: the one that left the front longest ago goes first, never the one in front or under the finger.
fn trim(cx: &mut Cx, views: &mut [ItemView], front: Option<Id>) {
    while views.iter().filter(|v| v.lift.is_some()).count() > MAX_LIFTS {
        let oldest = views.iter().enumerate().filter(|(_, v)| v.lift.is_some() && Some(v.id) != front && !v.pressed).min_by_key(|(_, v)| v.left_ms.unwrap_or(u64::MAX)).map(|(i, _)| i);
        match oldest {
            Some(i) => lower(cx.engine, &mut views[i]),
            None => break,
        }
    }
}

/// The measure `Smart::fit_words` lays the words out by: the width of a line of text as the card sets it, for each of the lines and weights.
pub fn measure_with(kit: &mut Kit) -> impl Fn(Line, bool, &str) -> f32 + '_ {
    let lines = [Line::Display, Line::Title, Line::Body, Line::Label, Line::Caption];
    let ink = kit.ui.look.ink();
    let tys: Vec<(Line, bool, ui::text::Type)> = lines.iter().flat_map(|&l| [false, true].map(|b| (l, b, text_style(kit, l, ink, b).ty))).collect();
    let fonts = std::cell::RefCell::new(&mut kit.ui.fonts);
    move |line, strong, text| {
        let ty = tys.iter().find(|(l, b, _)| *l == line && *b == strong).map(|t| t.2).unwrap_or(tys[0].2);
        fonts.borrow_mut().measure(text, ty).width
    }
}

fn text_style(kit: &Kit, line: parts::Line, colour: Rgba, strong: bool) -> ui::components::Style {
    let (role, weight) = match line {
        parts::Line::Display => (TypeRole::Display, None),
        parts::Line::Title => (TypeRole::Title, Some(Weight::SemiBold)),
        parts::Line::Body => (TypeRole::Body, None),
        parts::Line::Label => (TypeRole::Label, strong.then_some(Weight::SemiBold)),
        parts::Line::Caption => (TypeRole::Caption, None),
    };
    role_style(kit, role, weight, colour, Align::Left)
}

/// A lamp that is on: its glow and its glyph in the colour it shows, one picture the size of what the glow reaches inside the cell.
struct LitImage {
    px: Vec<u8>,
    w: u32,
    h: u32,
    /// Where it starts in the cell.
    x: f32,
    y: f32,
}

#[allow(clippy::too_many_arguments)]
fn lit_image(kit: &mut Kit, icon: &str, glyph: Frame, cell: (f32, f32), g: u32, rgb: [u8; 3], level: f32, radius: f32) -> Option<LitImage> {
    let ground = rgb_of(kit.ui.look.canvas());
    // the glyph is the lamp's colour made as light as it needs to be to read on the glass; the glow is the colour itself
    let ink = paint::legible(rgb, ground, 3.0);
    let glyph_px = kit.icons.draw(icon, g, Rgba(ink[0], ink[1], ink[2], 255))?;
    let r = g as f32 * 1.7;
    let (cx, cy) = (glyph.x + glyph.w / 2.0, glyph.y + glyph.h / 2.0);
    let (x0, y0) = ((cx - r).floor().max(0.0), (cy - r).floor().max(0.0));
    let (x1, y1) = ((cx + r).ceil().min(cell.0), (cy + r).ceil().min(cell.1));
    let (w, h) = ((x1 - x0).max(1.0) as u32, (y1 - y0).max(1.0) as u32);
    let mut px = vec![0u8; (w * h * 4) as usize];
    // the glow follows the theme: a light on a dark glass is brighter than a light on a pale one
    let peak = if kit.mode == Mode::Dark { 0.55 } else { 0.38 };
    let strength = peak * (0.35 + 0.65 * level.clamp(0.0, 1.0));
    // the glow dies out before the edge of the cell: the glass under a lifted item grows past it, and a glow that ended at the old edge would show it
    paint::glow(&mut px, w, h, cx - x0, cy - y0, r, rgb, strength, Keep { x: -x0, y: -y0, w: cell.0, h: cell.1, radius, soft: 16.0 });
    paint::lay(&mut px, w, h, &glyph_px, g, g, (glyph.x - x0) as i32, (glyph.y - y0) as i32);
    Some(LitImage { px, w, h, x: x0, y: y0 })
}

/// The alpha of the theme's canvas colour that keeps both lines of a label readable over any picture (the lint's worst of black, white and
/// mid grey): the least step that passes, so a dark picture in the light look is not veiled more than it needs.
fn plate_alpha(kit: &Kit) -> f32 {
    use crate::kit::lint::{CONTRAST_MUTED, CONTRAST_TEXT, worst_contrast};
    let c = kit.ui.look.canvas();
    let (ink, ink2) = (kit.ui.look.ink(), kit.ui.look.ink2());
    (25..=48)
        .map(|n| n as f32 * 0.02)
        .find(|&a| {
            let paint = plate_paint(c, a);
            worst_contrast(ink, paint) >= CONTRAST_TEXT && worst_contrast(ink2, paint) >= CONTRAST_MUTED
        })
        .unwrap_or(0.96)
}

/// The canvas colour at `a`, premultiplied as the lint composites it.
fn plate_paint(c: Rgba, a: f32) -> Rgba {
    let m = |v: u8| (f32::from(v) * a).round() as u8;
    Rgba(m(c.0), m(c.1), m(c.2), (a * 255.0).round() as u8)
}

/// What the words of a camera item with a still are read against, for the lint: the plate of the theme's canvas colour over the picture.
fn plate_for(kit: &Kit) -> Rgba {
    plate_paint(kit.ui.look.canvas(), plate_alpha(kit))
}

/// How far above the first line the plate fades in.
const PLATE_FEATHER: f32 = 28.0;

/// A camera's still across the cell, with a plate of the theme's canvas colour under the words (from `label_top`, the top of the first line,
/// down) and a scrim that deepens to the foot; the plate is as strong as the lint needs the words to be over any picture.
fn paint_still(kit: &Kit, layer: &mut ImageLayer, pic: &Picture, radius: f32, label_top: f32) {
    let (w, h) = (layer.width(), layer.height());
    let mut fitted = pic.fitted(w, h, Fit::Cover);
    fitted.round_corners(radius);
    // laid over a cleared layer, a premultiplied picture of the layer's own size is the layer's pixels
    layer.pixels_mut().copy_from_slice(&fitted.rgba);
    let scrim = kit.ui.look.canvas();
    let rows = (h as f32 * 0.55) as u32;
    let plate = plate_alpha(kit);
    let start = (label_top - PLATE_FEATHER).max(0.0);
    let px = layer.pixels_mut();
    for y in (h - rows).min(start as u32)..h {
        let t = if y >= h - rows { (y - (h - rows)) as f32 / rows as f32 } else { 0.0 };
        let ramp = ((y as f32 - start) / PLATE_FEATHER).clamp(0.0, 1.0);
        let a = (0.86 * t * t).max(plate * ramp * ramp * (3.0 - 2.0 * ramp));
        if a <= 0.0 {
            continue;
        }
        let (keep, add) = (1.0 - a, [f32::from(scrim.0) * a, f32::from(scrim.1) * a, f32::from(scrim.2) * a]);
        // (v + 0.5) cut to a byte is v.round() for these never-negative sums, without a libm call for each channel
        for p in px[(y * w * 4) as usize..((y + 1) * w * 4) as usize].chunks_exact_mut(4) {
            let cover = f32::from(p[3]) / 255.0;
            p[0] = (f32::from(p[0]) * keep + add[0] * cover + 0.5) as u8;
            p[1] = (f32::from(p[1]) * keep + add[1] * cover + 0.5) as u8;
            p[2] = (f32::from(p[2]) * keep + add[2] * cover + 0.5) as u8;
        }
    }
    layer.damage(None);
}

fn paint_glyph(layer: &mut ImageLayer, px: &[u8]) {
    layer.clear();
    let n = layer.pixels_mut().len().min(px.len());
    layer.pixels_mut()[..n].copy_from_slice(&px[..n]);
    layer.damage(None);
}

/// Lays `src` (premultiplied, `sw` by `sh`) over `dst` (`dw` wide) with its corner at (`x`, `y`).
fn lay(dst: &mut [u8], dw: u32, src: &[u8], sw: u32, sh: u32, x: u32, y: u32) {
    for row in 0..sh {
        for col in 0..sw {
            let (si, di) = (((row * sw + col) * 4) as usize, (((y + row) * dw + x + col) * 4) as usize);
            if di + 3 >= dst.len() {
                continue;
            }
            let inv = 1.0 - f32::from(src[si + 3]) / 255.0;
            for k in 0..4 {
                dst[di + k] = (f32::from(src[si + k]) + f32::from(dst[di + k]) * inv).round().min(255.0) as u8;
            }
        }
    }
}

/// The read-outs of a card, painted into its one picture: the brightness bar, the swatches, the tray of speeds or modes, the trend or the chart,
/// and the dot of a pinned card. What they say in words is in the card's text layer.
fn paint_art(kit: &Kit, art: &mut ImageLayer, item: &Item, cell: &parts::Cell, series: Option<&super::sensor::Doc>, pinned: bool, m: &Metrics) {
    art.clear();
    let (w, h) = (art.width(), art.height());
    let (ink, accent, track) = (kit.ui.look.ink(), kit.ui.look.accent(), grey(kit));
    let mut canvas = Canvas { px: art.pixels_mut(), w, h };
    for s in &cell.spots {
        let f = s.shape;
        match s.kind {
            Readout::Brightness => {
                canvas.rounded(f, f.h / 2.0, track);
                let level = if item.on { item.level.clamp(0.0, 1.0) } else { 0.0 };
                if level > 0.0 {
                    let fill = item.rgb.filter(|_| item.is_lamp()).map_or(accent, |c| Rgba(c[0], c[1], c[2], 255));
                    canvas.rounded(Frame::new(f.x, f.y, (f.w * level).max(f.h), f.h), f.h / 2.0, fill);
                }
            }
            Readout::Swatches => {
                let list = swatches(item);
                let n = list.len().max(1) as f32;
                let chosen = list.iter().position(|s| match s {
                    Swatch::White(k) => item.on && item.ctl.kelvin.is_some_and(|c| (c as i64 - i64::from(*k)).abs() < 400) && item.rgb.is_none_or(|c| c == paint::kelvin_rgb(*k as f32)),
                    Swatch::Colour(c) => item.on && item.rgb == Some(*c),
                });
                let r = (f.h / 2.0).min(f.w / n / 2.0);
                for (k, s) in list.iter().enumerate() {
                    let rgb = match s {
                        Swatch::White(t) => paint::kelvin_rgb(*t as f32),
                        Swatch::Colour(c) => *c,
                    };
                    let (cx, cy) = (f.x + (k as f32 + 0.5) * f.w / n, f.y + f.h / 2.0);
                    let c = Rgba(rgb[0], rgb[1], rgb[2], 255);
                    if chosen == Some(k) {
                        canvas.disc(cx, cy, r, Rgba(rgb[0], rgb[1], rgb[2], 90));
                        canvas.disc(cx, cy, r * 0.82, c);
                    } else {
                        canvas.disc(cx, cy, r * 0.62, c);
                    }
                }
            }
            Readout::Speed | Readout::Modes => {
                let (labels, chosen) = segments_of(item, s.kind);
                let n = labels.len().max(1) as f32;
                canvas.rounded(f, f.h / 2.0, track);
                if let Some(k) = chosen {
                    let inset = 3.0;
                    canvas.rounded(Frame::new(f.x + k as f32 * f.w / n + inset, f.y + inset, f.w / n - 2.0 * inset, f.h - 2.0 * inset), (f.h - 2.0 * inset) / 2.0, faded(ink, 0.2));
                }
            }
            Readout::Trend | Readout::Chart => {
                let Some(super::sensor::Doc::Number { from, to, unit, class, points, stats: Some(st), .. }) = series else { continue };
                let (pw, ph) = (f.w as u32, f.h as u32);
                if pw < 8 || ph < 8 || points.is_empty() {
                    continue;
                }
                let percent = super::chart::is_percent(class, unit, st.min, st.max);
                let axis = super::chart::axis(st.min, st.max, percent, 2);
                let inset = if s.kind == Readout::Chart { 10.0 } else { 4.0 };
                let mut buf = vec![0u8; (pw * ph * 4) as usize];
                let colours = super::chart::Colours { line: accent, fill: faded(accent, 0.3), grid: faded(ink, if s.kind == Readout::Chart { 0.12 } else { 0.0 }), mark: accent, halo: Rgba(0, 0, 0, 0) };
                let plot = super::chart::Plot { w: pw, h: ph, inset, from: *from, to: *to, axis: &axis, points };
                let marks: Vec<(f64, f64)> = if s.kind == Readout::Chart { vec![(st.min_at, st.min), (st.max_at, st.max)] } else { Vec::new() };
                super::chart::paint(&mut buf, &plot, &colours, (3.0 * m.scale.min(1.5)).round().max(2.0), &marks);
                lay(canvas.px, w, &buf, pw, ph, f.x.max(0.0) as u32, f.y.max(0.0) as u32);
            }
            _ => {}
        }
    }
    if pinned {
        let r = (m.caption * 0.2).round().max(3.0);
        canvas.disc(w as f32 - m.pad_x * 0.7 - r, m.pad_y * 0.7 + r, r, accent);
    }
    art.damage(None);
}

fn update_view(cx: &mut Cx, scroller: &Group, view: &mut ItemView, item: &Item, index: usize, v: &View) -> std::io::Result<()> {
    let now = cx.now_ms;
    view.retired.retain(|(_, until)| now < *until);
    let (w, h) = (view.rect.w as u32, view.rect.h as u32);
    let level = (item.level * 100.0).round() as u8;
    let camera = items::camera_of(&item.id);
    // (borrowed: a copy of the picture, some 0.7 MB for a camera, made for every apply that found the item as it was, was most of its time)
    let still = camera.and_then(|c| cx.stills.picture(c));
    let said = v.notice.filter(|_| v.smart.focus_id() == Some(item.id.as_str())).map(str::to_owned);
    let lamp = (item.is_lamp() && item.on && !item.gone).then_some(item.rgb).flatten().map(|c| (c, level));
    let series = v.smart.series(&item.id);
    let c = &item.ctl;
    let readout = format!("{:?}", (c.brightness, c.kelvin, item.rgb, c.speed, &c.mode, c.target, c.current, c.humidity, &c.value, item.on, series.map(|d| format!("{d:?}").len())));
    let pinned = v.smart.is_pinned(item);
    let drawn = Drawn { name: item.name.clone(), area: item.area.clone(), words: item.words.clone(), icon: item.icon.clone(), gone: item.gone, on: item.on, tone: item.tone.clone(), still: camera.filter(|_| still.is_some()).map_or(0, |c| cx.stills.revision_of(c)), lamp, pinned, readout, said: said.clone() };
    if view.drawn.as_ref() == Some(&drawn) {
        return Ok(());
    }
    let before = view.drawn.take();
    let first = before.is_none();
    let scene = cx.kit.ui.scene.clone();
    let kit = &mut *cx.kit;
    let m = metrics_of(kit);
    let radius = kit.tokens.radius(Radius::Tile).min(view.rect.h / 2.0);
    let _ = index;
    // the words: the room, the name over the state, and the words of the read-outs
    let caption = (v.smart.view() == ALL && !item.area.is_empty()).then_some(item.area.as_str());
    let specs = line_specs(kit, item, &view.cell, caption, said.as_deref(), &m);
    let changes: Vec<(usize, &str, Rgba)> = specs.iter().enumerate().map(|(i, (_, s, t))| (i, t.as_str(), s.colour)).collect();
    view.words.set_many(kit, &changes);
    if let Some(z) = view.zoomed_words.as_mut() {
        z.set_many(kit, &changes);
    }
    view.specs = specs;
    // the glass of a thing that cannot be reached lies flat
    if before.as_ref().is_some_and(|b| b.gone != drawn.gone) {
        view.flat.restyle(item_glass(kit, view.rect.h, Glassy::Rest, drawn.gone));
        if let Some(lift) = &view.lift {
            lift.pane.restyle(item_glass(kit, view.rect.h, Glassy::Rest, drawn.gone));
            lift.lit.restyle(item_glass(kit, view.rect.h, lit_look(view), drawn.gone));
        }
    }
    // the glyph: dim and neutral for a lamp that is off (the lit one is laid over it), the tone's colour for what is on, dimmer when gone
    let gl = view.cell.header.glyph;
    let g = gl.w as u32;
    let glyph_at = Props::at(view.local.x + gl.x, view.local.y + gl.y);
    let with_still = camera.is_some() && still.is_some();
    if before.as_ref().is_none_or(|b| (&b.icon, b.gone, b.on, &b.tone) != (&drawn.icon, drawn.gone, drawn.on, &drawn.tone)) || view.glyph.is_none() {
        let colour = if item.gone {
            kit.ui.look.ink3()
        } else if item.is_lamp() {
            kit.ui.look.ink2()
        } else {
            tone_colour(kit, &item.tone)
        };
        let px = kit.icons.draw(&item.icon, g, colour).or_else(|| cx.pictures.get(&format!("base/{}", item.icon)).map(|p| p.fitted(g, g, Fit::Contain).rgba));
        if let Some(px) = px {
            if view.glyph.is_none() {
                view.glyph = Some(scene.adopting(scroller, || kit.ui.scene.image(g, g, Z_ART + cx.dz, glyph_at))?);
            }
            if let Some(layer) = view.glyph.as_mut() {
                paint_glyph(layer, &px);
            }
            view.glyph_px = px;
        }
    }
    if let Some(layer) = &view.glyph {
        layer.set(if with_still || view.zoomed_glyph.is_some() { HIDDEN } else { glyph_at });
    }
    // the camera's still
    if let (Some(pic), true) = (&still, camera.is_some()) {
        if view.still.is_none() {
            view.still = Some(scene.adopting(scroller, || kit.ui.scene.image(w, h, Z_ART + cx.dz - 1, Props::at(view.local.x, view.local.y)))?);
        }
        if let Some(layer) = view.still.as_mut() {
            paint_still(kit, layer, pic, radius, label_top(&view.cell));
        }
        if let Some(layer) = view.zoomed.as_mut() {
            paint_still(kit, layer, pic, radius, label_top(&view.cell));
        } else if view.lift.is_some() {
            zoom_still(kit, &*cx.engine, view, pic, cx.dz);
        }
    }
    // the read-outs, in one picture
    let needs_art = pinned || view.cell.spots.iter().any(|s| matches!(s.kind, Readout::Brightness | Readout::Swatches | Readout::Speed | Readout::Modes | Readout::Trend | Readout::Chart));
    if needs_art {
        if view.art.is_none() {
            view.art = Some(scene.adopting(scroller, || kit.ui.scene.image(w, h, Z_READ + cx.dz, Props::at(view.local.x, view.local.y)))?);
        }
        if let Some(art) = view.art.as_mut() {
            paint_art(kit, art, item, &view.cell, series, pinned, &m);
        }
    }
    // the lamp: lit in its own colour, with a glow that follows its level; the change is a fade, and a change of colour goes by the way the
    // eye mixes (a midpoint in OKLab under the new colour), never through a muddy sRGB middle
    let prev = before.as_ref().and_then(|b| b.lamp);
    if first || prev != lamp {
        set_lit(cx, scroller, &scene, view, item, lamp, prev, first, g, radius)?;
    }
    if let Some(t) = view.toggle.as_mut() {
        t.set(cx.kit, item.on);
    }
    view.drawn = Some(drawn);
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn set_lit(cx: &mut Cx, scroller: &Group, scene: &ui::scene::Scene, view: &mut ItemView, item: &Item, lamp: Option<([u8; 3], u8)>, prev: Option<([u8; 3], u8)>, first: bool, g: u32, radius: f32) -> std::io::Result<()> {
    let kit = &mut *cx.kit;
    let now = cx.now_ms;
    let (fade_on, fade_colour) = (kit.beat_ms(Beat::Label), kit.beat_ms(Beat::Card));
    let cell = (view.rect.w, view.rect.h);
    let origin = (view.local.x, view.local.y);
    let glyph = view.cell.header.glyph;
    // the lit layers fade out and are dropped once they are gone
    let retire = |view: &mut ItemView, ms: u32| {
        for l in std::mem::take(&mut view.lit) {
            if ms == 0 {
                l.layer.set(HIDDEN);
            } else {
                l.layer.animate(Props { opacity: 0.0, ..l.at }, ms, Ease::Out);
            }
            view.retired.push((l.layer, now + u64::from(ms) + 120));
        }
    };
    let Some((rgb, level)) = lamp else {
        retire(view, fade_on);
        return Ok(());
    };
    let make = |kit: &mut Kit, view: &mut ItemView, colour: [u8; 3], opaque: bool| -> std::io::Result<()> {
        let Some(img) = lit_image(kit, &item.icon, glyph, cell, g, colour, f32::from(level) / 100.0, radius) else { return Ok(()) };
        let at = Props::at(origin.0 + img.x, origin.1 + img.y);
        let mut layer = scene.adopting(scroller, || kit.ui.scene.image(img.w, img.h, Z_ART + cx.dz + 1, if opaque { at } else { Props { opacity: 0.0, ..at } }))?;
        paint_glyph(&mut layer, &img.px);
        view.lit.push(Lit { layer, at });
        Ok(())
    };
    if first || prev.is_none() {
        // from nothing: off to on is one fade in (none at all for a card that is just drawn)
        make(kit, view, rgb, first)?;
        if !first && let Some(l) = view.lit.last() {
            if fade_on == 0 { l.layer.set(l.at) } else { l.layer.animate(l.at, fade_on, Ease::Out) }
        }
        return Ok(());
    }
    // from one colour to another: the old one fades out as the new one comes in; a far one goes by a midpoint
    let from = prev.map_or(rgb, |p| p.0);
    let far = paint::distance(from, rgb) > 0.12;
    let old = std::mem::take(&mut view.lit);
    if far {
        make(kit, view, paint::mix(from, rgb, 0.5), false)?;
    }
    make(kit, view, rgb, false)?;
    let n = view.lit.len();
    for (i, l) in view.lit.iter().enumerate() {
        // the midpoint is in for the first half, the new colour for the whole of it, over the old
        let ms = if far && i + 1 < n { fade_colour / 2 } else { fade_colour };
        if ms == 0 { l.layer.set(l.at) } else { l.layer.animate(l.at, ms, Ease::Out) }
    }
    let half = if far { fade_colour / 2 } else { fade_colour };
    for l in old {
        if half == 0 {
            l.layer.set(HIDDEN);
        } else {
            l.layer.animate(Props { opacity: 0.0, ..l.at }, half, Ease::Out);
        }
        view.retired.push((l.layer, now + u64::from(fade_colour) + 120));
    }
    Ok(())
}

/// The press: the glass shrinks a little under the finger and takes the pressed material, the type stays; a held press that opens a sheet
/// shows a bar filling along the foot of the cell over the hold's time, which the compositor runs.
fn press_view(cx: &mut Cx, scroller: &Group, view: &mut ItemView, pressed: bool, holds: bool, hold_ms: u64) -> std::io::Result<()> {
    view.pressed = pressed;
    // the item under the finger has its lift, in front or not (a click lands before the focus is drawn there)
    if pressed {
        raise(cx, scroller, view)?;
    }
    let kit = &mut *cx.kit;
    let gone = view.drawn.as_ref().is_some_and(|d| d.gone);
    let ms = kit.beat_ms(Beat::Press);
    let to = if pressed { Props { scale: kit.tokens.focus.press_scale, ..Props::at(0.0, 0.0) } } else { Props::at(0.0, 0.0) };
    if let Some(lift) = &view.lift {
        lift.pane.animate(to, ms, Ease::Out);
        lift.lit.animate(to, ms, Ease::Out);
        if let Some(zoomed) = &view.zoomed {
            zoomed.animate(to, ms, Ease::Out);
        }
        // the lit glass is over the glass at rest while the item is in front: it is the one that sinks back, and it goes back
        lift.lit.restyle(item_glass(kit, view.rect.h, lit_look(view), gone));
    }
    if !pressed || !holds {
        view.cue = None;
        return Ok(());
    }
    let (pad, bar_h) = (kit.space(4), 4.0);
    let (x, y) = (view.local.x + pad, view.local.y + view.rect.h - kit.space(3) - bar_h);
    let w = view.rect.w - 2.0 * pad;
    let full = Rect { x, y, w, h: bar_h };
    let start = Rect { w: 0.0, ..full };
    let scene = kit.ui.scene.clone();
    let accent = kit.ui.look.accent();
    let bar = scene.adopting(scroller, || kit.ui.scene.shape(w as u32, bar_h as u32, Z_CUE + cx.dz, plate::solid(accent, bar_h / 2.0), Props { clip: Some(start), ..Props::at(x, y) }));
    bar.animate(Props { clip: Some(full), ..Props::at(x, y) }, hold_ms as u32, Ease::Linear);
    view.cue = Some(bar);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kit::lint::{CONTRAST_MUTED, CONTRAST_TEXT, worst_contrast};
    use crate::kit::testkit;

    #[test]
    fn a_camera_label_reads_on_its_plate_over_any_picture_in_both_looks() {
        for mode in [Mode::Dark, Mode::Light] {
            let (h, kit) = testkit::kit_in(mode, 1.0);
            let plate = plate_for(&kit);
            assert!(worst_contrast(kit.ui.look.ink(), plate) >= CONTRAST_TEXT, "{mode:?} name");
            assert!(worst_contrast(kit.ui.look.ink2(), plate) >= CONTRAST_MUTED, "{mode:?} status");
            std::mem::forget(h);
        }
    }
}
