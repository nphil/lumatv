//! The glass slider: the one control for tabs and for a choice among a few words or icons. A recessed tray with the cards' rounded corners (the theme's inset
//! well) holds the segments; the chosen one is a raised glass pill that slides between them on the flowing focus's critically damped
//! spring, retargetable mid-flight. Nothing else marks a choice: no underline, bar or mark.
//!
//! Two widths. **Equal**: the segments share the width given, and a row whose labels do not fit in their share becomes a hug row.
//! **Hug**: each segment is as wide as its label plus air; the row scrolls sideways when it is wider than its room, fades only at an
//! edge that has more, and keeps the pill's segment whole in view.
//!
//! The pill is the focus: with the cursor on the control it is lit and a little larger; without, it stays where the choice is, at rest.
//! While the cursor is on another segment than the chosen one the pill follows the cursor (it is where OK would pick), and the chosen
//! segment keeps its heavier label.
//!
//! [`Layout`] is the pure part (widths, positions, scroll, hit-test), tested without a scene; [`Segmented`] makes and moves the layers: the
//! tray, one pill and the labels (one text layer, an image for each icon). A control sits in any group (a card, a sheet, a Settings page).

use super::Kit;
use super::lint::Lint;
use super::button::faded;
use super::pane::{PaneKind, decorate};
use compositor_protocol::{Backdrop, Ease, Edges, Glass, GroupPose, PoseBinding, PoseProperties, Props, Rect, Rgba};
use lumatv_tokens::{Radius, TypeRole};
use ui::components::Align;
use ui::components::text::{Run, line_height};
use ui::components::text_layer::{Item, TextLayer};
use ui::geometry::Frame;
use ui::group::Group;
use ui::lucent::material::{ControlState, MaterialContext, SmartMaterial};
use ui::lucent::palette::{Mode, PaletteRole};
use ui::motion::{Motion, MotionBounds, MotionToken, Settle, SpringToken, Units};
use ui::scene::{GlassLayer, ImageLayer};
use ui::text::{Type, Weight};

/// What a segment shows: a word, or an icon (a Lucide name).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Label {
    Word(String),
    Icon(String),
}

impl Label {
    pub fn words(words: &[String]) -> Vec<Label> {
        words.iter().map(|w| Label::Word(w.clone())).collect()
    }
}

/// How wide the control is asked to be.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ask {
    /// The segments share this width; labels that do not fit in their share make the control a hug row of this room.
    Equal(f32),
    /// Each segment as wide as its label; the control is as wide as that, or this room when it is wider (it scrolls).
    Hug(f32),
}

/// The sizes of a control at the person's text size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dims {
    /// The tray's height.
    pub height: f32,
    /// The air between the tray's edge and the pill, at the ends and above and below. It holds the pill's lift.
    pub inset: f32,
    /// The tray's corner: the radius the cards use, as the kit scales it for glass of this height.
    pub radius: f32,
    /// The air between a label and the edge of its segment, each side.
    pub pad: f32,
    /// How far an edge that has more fades.
    pub fade: f32,
    /// An icon's side.
    pub glyph: f32,
    /// The narrowest a segment is: a round pill.
    pub min_seg: f32,
}

impl Dims {
    pub fn of(kit: &Kit, role: TypeRole) -> Self {
        let inset = kit.space(1);
        let height = kit.tokens.target.max(kit.line(role) + 2.0 * kit.space(2) + 2.0 * inset).ceil();
        Dims { height, inset, radius: kit.tokens.radius(Radius::Tile).min(height / 2.0).floor(), pad: kit.space(4), fade: (height * 0.75).round(), glyph: (height * 0.45).round(), min_seg: height }
    }

    /// The pill's corner: the tray's less the inset between them, so that the two corners share a centre.
    pub fn pill_radius(&self) -> f32 {
        (self.radius - self.inset).max(0.0)
    }

    /// The pill's height.
    pub fn pill_h(&self) -> f32 {
        self.height - 2.0 * self.inset
    }
}

/// Where the segments are, from the tray's left edge, and how far the row scrolls.
#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    pub hug: bool,
    pub x: Vec<f32>,
    pub w: Vec<f32>,
    /// The width of everything the segments and their air take.
    pub content: f32,
    /// The tray's width: what shows.
    pub tray: f32,
    pub dims: Dims,
}

impl Layout {
    /// The layout of segments whose labels are `want` wide (a word's width, an icon's side).
    pub fn new(want: &[f32], dims: Dims, ask: Ask) -> Layout {
        let need: Vec<f32> = want.iter().map(|w| (w + 2.0 * dims.pad).max(dims.min_seg).ceil()).collect();
        if let Ask::Equal(width) = ask
            && !need.is_empty()
        {
            let share = ((width - 2.0 * dims.inset) / need.len() as f32).floor();
            if need.iter().all(|n| *n <= share) {
                let x = (0..need.len()).map(|i| dims.inset + i as f32 * share).collect();
                return Layout { hug: false, x, w: vec![share; need.len()], content: width, tray: width, dims };
            }
        }
        let room = match ask {
            Ask::Equal(w) | Ask::Hug(w) => w,
        };
        let sum: f32 = need.iter().sum();
        // Words that need more than their share but fit the width together take the slack, so the tray keeps its width.
        let stretch = match ask {
            Ask::Equal(width) if !need.is_empty() && sum + 2.0 * dims.inset <= width => ((width - sum - 2.0 * dims.inset) / need.len() as f32).floor(),
            _ => 0.0,
        };
        let w: Vec<f32> = need.iter().map(|n| n + stretch).collect();
        let mut at = dims.inset;
        let x = w
            .iter()
            .map(|n| {
                let x = at;
                at += n;
                x
            })
            .collect();
        let content = at + dims.inset;
        Layout { hug: true, x, w, content, tray: content.min(room.max(dims.height)), dims }
    }

    /// The width an equal row of segments whose labels are `want` wide needs.
    pub fn natural(want: &[f32], dims: Dims) -> f32 {
        let seg = want.iter().map(|w| (w + 2.0 * dims.pad).max(dims.min_seg)).fold(dims.min_seg, f32::max).ceil();
        2.0 * dims.inset + seg * want.len() as f32
    }

    pub fn count(&self) -> usize {
        self.x.len()
    }

    /// The ask that makes this layout again.
    pub fn ask(&self) -> Ask {
        if self.max_scroll() > 0.0 { Ask::Hug(self.tray) } else { Ask::Equal(self.tray) }
    }

    /// How far the row scrolls at the most.
    pub fn max_scroll(&self) -> f32 {
        (self.content - self.tray).max(0.0)
    }

    /// The pill of segment `i`: its place in the tray (from its top left corner) and its size.
    pub fn pill(&self, i: usize) -> Frame {
        Frame::new(self.x[i], self.dims.inset, self.w[i], self.dims.pill_h())
    }

    /// The scroll nearest `from` that keeps segment `i` whole in view and clear of the fade of an edge that has more.
    pub fn scroll_to_show(&self, i: usize, from: f32) -> f32 {
        let max = self.max_scroll();
        if max <= 0.0 || i >= self.count() {
            return 0.0;
        }
        let (left, right) = (if i > 0 { self.dims.fade } else { self.dims.inset }, if i + 1 < self.count() { self.dims.fade } else { self.dims.inset });
        let (a, b) = (self.x[i] - left, self.x[i] + self.w[i] + right);
        let mut s = from.clamp(0.0, max);
        if b > s + self.tray {
            s = b - self.tray;
        }
        if a < s {
            s = a;
        }
        s.clamp(0.0, max)
    }

    /// Whether the left edge and the right edge have more past them at `scroll`.
    pub fn fades(&self, scroll: f32) -> (bool, bool) {
        (scroll > 0.5, scroll < self.max_scroll() - 0.5)
    }

    /// The segment at `x` from the tray's left edge, at `scroll`; the air at the ends is the first and the last segment's.
    pub fn at(&self, x: f32, scroll: f32) -> Option<usize> {
        if x < 0.0 || x >= self.tray || self.count() == 0 {
            return None;
        }
        let cx = x + scroll;
        Some((0..self.count()).rev().find(|i| cx >= self.x[*i]).unwrap_or(0))
    }

    /// The part of segment `i` that shows at `scroll`, as (left, right) from the tray's left edge.
    pub fn shown(&self, i: usize, scroll: f32) -> Option<(f32, f32)> {
        let (a, b) = ((self.x[i] - scroll).max(0.0), (self.x[i] + self.w[i] - scroll).min(self.tray));
        (b > a).then_some((a, b))
    }

    /// Left and Right: the segment `dir` away from `from`, the end holding.
    pub fn step(&self, from: usize, dir: i32) -> usize {
        (from as i64 + i64::from(dir)).clamp(0, self.count().saturating_sub(1) as i64) as usize
    }
}

/// What the control shows: the chosen segment, the segment the cursor is on (while it has the focus), the segment the pointer is on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct State {
    pub chosen: Option<usize>,
    pub cursor: Option<usize>,
    pub hover: Option<usize>,
}

impl State {
    /// Where the pill is.
    pub fn pill(&self) -> Option<usize> {
        self.cursor.or(self.chosen)
    }
}

/// What a control is made of.
pub struct Spec {
    pub labels: Vec<Label>,
    pub ask: Ask,
    pub role: TypeRole,
    /// A disabled row's labels, dim.
    pub dimmed: bool,
}

/// The widths of the labels, as the chosen (heavier) one is drawn, so a choice never makes its label wider than its segment.
fn wants(kit: &mut Kit, labels: &[Label], role: TypeRole, dims: &Dims) -> Vec<f32> {
    let bold = heavy(kit, role);
    labels
        .iter()
        .map(|l| match l {
            Label::Word(w) => kit.ui.fonts.measure(w, bold).width.ceil(),
            Label::Icon(_) => dims.glyph,
        })
        .collect()
}

fn heavy(kit: &Kit, role: TypeRole) -> Type {
    Type { weight: Weight::SemiBold, ..kit.ty(role) }
}

/// The layout of a control that takes the width its labels need, equal segments, hugging `room` and scrolling when they need more.
pub fn fit(kit: &mut Kit, labels: &[Label], role: TypeRole, room: f32) -> Layout {
    let dims = Dims::of(kit, role);
    let want = wants(kit, labels, role, &dims);
    let natural = Layout::natural(&want, dims);
    Layout::new(&want, dims, if natural <= room { Ask::Equal(natural) } else { Ask::Hug(room) })
}

pub fn height(kit: &Kit, role: TypeRole) -> f32 {
    Dims::of(kit, role).height
}

/// The well's own colour: the quiet track tone of the theme.
fn tray_tint(kit: &Kit) -> Rgba {
    if kit.mode == Mode::Light { kit.ui.look.theme.materials.track_off } else { Rgba(0, 0, 0, 56) }
}

/// The well the segments sit in: the theme's inset material over the quiet track colour.
fn tray_glass(kit: &Kit, radius: f32) -> Glass {
    let pair = kit.ui.look.material(SmartMaterial::TimerDialWell, &ControlState::default(), MaterialContext::Nested);
    let mut glass = Glass { corner_radius: radius, tint: tray_tint(kit), backdrop: Backdrop::None, tint_gradient: None, ..pair.rest };
    let depth = kit.tokens.depth_scale.max(0.0);
    if let Some(d) = &mut glass.depth {
        d.offset *= depth;
        d.blur *= depth;
    }
    glass
}

/// The raised pill: the card's lit glass, on a sheet that already has the blur (no backdrop of its own).
fn pill_glass(kit: &Kit, radius: f32) -> Glass {
    let state = ControlState { focus_visible: true, ..ControlState::default() };
    let pair = kit.ui.look.material(SmartMaterial::Card, &state, MaterialContext::Nested);
    let glass = Glass {
        corner_radius: radius,
        tint: kit.ui.look.colour(PaletteRole::GlassRaised),
        edge: kit.tokens.extra(kit.mode).glass_focus_edge,
        backdrop: Backdrop::None,
        saturation: kit.tokens.saturation,
        ..pair.rest
    };
    decorate(kit, PaneKind::Pill, glass, false)
}

fn under<R>(kit: &Kit, host: Option<&Group>, make: impl FnOnce() -> R) -> R {
    match host {
        Some(g) => kit.ui.scene.clone().adopting(g, make),
        None => make(),
    }
}

/// The pose a track of pixels drives: a group at `x`.
fn at_x(x: f32) -> GroupPose {
    GroupPose { x, ..GroupPose::IDENTITY }
}

/// Groups the scene must have left for a control to give its pill a group of its own. A Home with a full dock leaves 32, and the page
/// of Settings opened over it needs them for its rows, so below this the pill glides on a timed ease instead of the spring.
const SPRING_ROOM: usize = 48;

pub struct Segmented {
    layout: Layout,
    labels: Vec<Label>,
    role: TypeRole,
    at: (f32, f32),
    z: i32,
    dimmed: bool,
    state: State,
    /// Where the row is scrolled to, and where the pill is going.
    scroll: f32,
    pill_x: f32,
    lifted: bool,
    _tray: GlassLayer,
    /// A row that scrolls: the group that clips and fades, and the one inside it that moves.
    clip: Option<Group>,
    content: Option<Group>,
    /// The group the spring moves the pill with; none when the scene is short of groups (see [`SPRING_ROOM`]).
    pill_group: Option<Group>,
    pill: GlassLayer,
    pill_w: u32,
    text: Option<TextLayer>,
    icons: Vec<Option<ImageLayer>>,
    slide: Option<Motion>,
    pan: Option<Motion>,
    drawn: Option<(State, bool)>,
}

impl Segmented {
    /// The control of `spec` with its tray's top left at `at` in `parent`'s space (the scene's, without one), its layers from depth `z`
    /// (the tray at `z`, the pill over it, the labels over that). It shows nothing chosen until [`Segmented::set`] says.
    pub fn new(kit: &mut Kit, parent: Option<&Group>, at: (f32, f32), z: i32, spec: Spec) -> std::io::Result<Self> {
        let dims = Dims::of(kit, spec.role);
        let want = wants(kit, &spec.labels, spec.role, &dims);
        let layout = Layout::new(&want, dims, spec.ask);
        let other = |e: ui::error::UiError| std::io::Error::other(format!("{e}"));
        let scene = kit.ui.scene.clone();
        let tray = under(kit, parent, || scene.glass(layout.tray.round() as u32, dims.height as u32, z, tray_glass(kit, dims.radius), Props::at(at.0, at.1)));
        let parent_id = parent.map(Group::id);
        let (clip, content) = if layout.max_scroll() > 0.0 {
            let ext = dims.height;
            let clip = scene.group(parent_id, GroupPose::IDENTITY).map_err(other)?;
            // the edge that has more fades from the start: a row that is not scrolled never reaches `pan_to`, and would be cut hard
            let (more_left, more_right) = layout.fades(0.0);
            let fade = |on: bool| if on { dims.fade } else { 0.0 };
            clip.set_clip_feathered(Some(Rect { x: at.0, y: at.1 - ext, w: layout.tray, h: dims.height + 2.0 * ext }), Edges::new(fade(more_left), fade(more_right), 0.0, 0.0));
            let content = scene.group(Some(clip.id()), GroupPose::IDENTITY).map_err(other)?;
            (Some(clip), Some(content))
        } else {
            (None, None)
        };
        let host = content.as_ref().or(parent);
        // A pill that changes width is made again under a group of its own, so a row of unequal segments always has one.
        let unequal = layout.w.windows(2).any(|p| p[0] != p[1]);
        let pill_group = if unequal || layout.max_scroll() > 0.0 || kit.room().groups > SPRING_ROOM {
            Some(scene.group(host.map(Group::id), at_x(layout.x.first().copied().unwrap_or(0.0))).map_err(other)?)
        } else {
            None
        };
        let pill_h = dims.pill_h();
        let first_w = layout.w.first().copied().unwrap_or(dims.min_seg).round() as u32;
        let pill = under(kit, pill_group.as_ref().or(host), || scene.glass(first_w, pill_h as u32, z + 1, pill_glass(kit, dims.pill_radius()), Props { visible: false, opacity: 0.0, ..Props::at(at.0, at.1 + dims.inset) }));
        let mut icons = Vec::new();
        for (i, l) in spec.labels.iter().enumerate() {
            icons.push(match l {
                Label::Icon(name) => {
                    let side = dims.glyph as u32;
                    let x = at.0 + layout.x[i] + ((layout.w[i] - dims.glyph) / 2.0).round();
                    let y = at.1 + ((dims.height - dims.glyph) / 2.0).round();
                    let ink = kit.ui.look.ink2();
                    under_mut(kit, host, |k| super::icon::layer(k, name, side, ink, z + 2, Props::at(x, y)))?
                }
                Label::Word(_) => None,
            });
        }
        let inks = Inks::of(kit, spec.dimmed);
        let text = {
            let runs = items(kit, &spec.labels, &layout, spec.role, State::default(), &inks, 0.0);
            if runs.is_empty() {
                None
            } else {
                let frame = Frame::new(at.0, at.1, layout.content, dims.height);
                Some(match host {
                    Some(g) => scene.adopting(g, || TextLayer::new(&mut kit.ui, frame, z + 2, &runs))?,
                    None => TextLayer::new(&mut kit.ui, frame, z + 2, &runs)?,
                })
            }
        };
        Ok(Segmented {
            layout,
            labels: spec.labels,
            role: spec.role,
            at,
            z,
            dimmed: spec.dimmed,
            state: State::default(),
            scroll: 0.0,
            pill_x: 0.0,
            lifted: false,
            _tray: tray,
            clip,
            content,
            pill_group,
            pill,
            pill_w: first_w,
            text,
            icons,
            slide: None,
            pan: None,
            drawn: Some((State::default(), spec.dimmed)),
        })
    }

    pub fn layout(&self) -> &Layout {
        &self.layout
    }

    /// The tray, in the space of the group the control sits in.
    pub fn frame(&self) -> Frame {
        Frame::new(self.at.0, self.at.1, self.layout.tray, self.layout.dims.height)
    }

    /// The segment at `x` from the tray's left edge, as the row is scrolled.
    pub fn at(&self, x: f32) -> Option<usize> {
        self.layout.at(x, self.scroll)
    }

    /// The part of segment `i` that shows, in the space of the group the control sits in.
    pub fn segment(&self, i: usize) -> Option<Frame> {
        let (a, b) = self.layout.shown(i, self.scroll)?;
        Some(Frame::new(self.at.0 + a, self.at.1, b - a, self.layout.dims.height))
    }

    pub fn count(&self) -> usize {
        self.layout.count()
    }

    /// Where the row is scrolled to.
    pub fn scroll(&self) -> f32 {
        self.scroll
    }

    /// The segment Left or Right goes to from `from`.
    pub fn step(&self, from: usize, dir: i32) -> usize {
        self.layout.step(from, dir)
    }

    /// The pill's layer, to find it on the screen.
    pub fn pill_layer(&self) -> &GlassLayer {
        &self.pill
    }

    /// Describes the control to a lint: the tray under `under`, the pill on the tray and each label that shows, on the tray or the pill.
    pub fn feed_lint(&self, kit: &mut Kit, lint: &mut Lint, name: &str, under: usize) {
        let dims = self.layout.dims;
        let tray = lint.panel_on(&format!("{name} tray"), self.frame(), tray_tint(kit), false, under);
        let pill = self.state.pill().map(|i| {
            let at = self.at.0 + self.layout.x[i] - self.scroll;
            lint.panel_on(&format!("{name} pill"), Frame::new(at, self.at.1 + dims.inset, self.layout.w[i], dims.pill_h()), kit.ui.look.colour(PaletteRole::GlassRaised), false, tray)
        });
        let ink = Inks::of(kit, self.dimmed);
        let plain = kit.ty(self.role);
        for (i, l) in self.labels.iter().enumerate() {
            let Some(seg) = self.segment(i) else { continue };
            let on = if self.state.pill() == Some(i) { pill.unwrap_or(tray) } else { tray };
            let colour = ink.of_segment(i, self.state);
            let (w, h) = match l {
                Label::Word(w) => (kit.ui.fonts.measure(w, if self.state.chosen == Some(i) { heavy(kit, self.role) } else { plain }).width, line_height(plain)),
                Label::Icon(_) => (dims.glyph, dims.glyph),
            };
            // the text sits centred in its segment; the box that holds it starts on a whole pixel
            let rect = Frame::new((self.at.0 + self.layout.x[i] - self.scroll + (self.layout.w[i] - w) / 2.0).floor(), (seg.y + (dims.height - h) / 2.0).round(), w.ceil() + 1.0, h);
            lint.word_at(&format!("{name} option {i}"), rect, colour, plain.px, colour == ink.quiet, Some(on));
        }
    }

    pub fn set_dimmed(&mut self, kit: &mut Kit, dimmed: bool) {
        if self.dimmed != dimmed {
            self.dimmed = dimmed;
            self.draw_labels(kit);
        }
    }

    /// Shows `state`: the pill slides to its segment on the flowing spring (at once with `at_once`, and under reduced motion), the row
    /// scrolls to keep it whole, the labels take their weight and ink.
    pub fn set(&mut self, kit: &mut Kit, state: State, at_once: bool) -> std::io::Result<()> {
        let was = self.state;
        self.state = state;
        let glide = !at_once && !kit.ui.look.reduced_motion && was.pill().is_some();
        let spring = Settle::CriticalSpring(SpringToken { response_ms: kit.flow_spec().response_ms });
        let target = state.pill();
        let to = target.map_or(self.scroll, |i| self.layout.scroll_to_show(i, self.scroll));
        if (to - self.scroll).abs() > 0.01 {
            self.scroll = to;
            self.pan_to(kit, glide, spring)?;
        }
        if let Some(i) = target {
            if let Some(group) = &self.pill_group {
                let width = self.layout.w[i].round() as u32;
                if width != self.pill_w {
                    let h = self.layout.dims.pill_h();
                    let scene = kit.ui.scene.clone();
                    let rest = Props { visible: true, opacity: 1.0, ..self.pill_props(kit) };
                    self.pill = under(kit, Some(group), || scene.glass(width, h as u32, self.z + 1, pill_glass(kit, self.layout.dims.pill_radius()), rest));
                    self.pill_w = width;
                }
            }
            let x = self.layout.x[i];
            let first = was.pill().is_none();
            let moved = (x - self.pill_x).abs() > 0.01 || first;
            let from = std::mem::replace(&mut self.pill_x, x);
            let lifted = state.cursor.is_some();
            let lift_changed = lifted != self.lifted || first;
            self.lifted = lifted;
            let to = Props { visible: true, opacity: 1.0, ..self.pill_props(kit) };
            if self.pill_group.is_some() {
                if moved {
                    self.slide_to(kit, from, glide, spring)?;
                }
                if lift_changed {
                    if at_once || first { self.pill.set(to) } else { self.pill.animate(to, kit.beat_ms(super::motion::Beat::Focus), Ease::Out) }
                }
            } else if moved || lift_changed {
                if at_once || first { self.pill.set(to) } else { kit.glide(&self.pill, to, super::motion::Beat::Focus) }
            }
        } else if was.pill().is_some() {
            self.pill.set(Props { visible: false, opacity: 0.0, ..self.pill_props(kit) });
        }
        self.draw_labels(kit);
        Ok(())
    }

    /// Where the pill rests and how big it is: the group carries its x when it has one.
    fn pill_props(&self, kit: &Kit) -> Props {
        let x = self.at.0 + if self.pill_group.is_some() { 0.0 } else { self.pill_x };
        let scale = if self.lifted && !kit.ui.look.reduced_motion { kit.tokens.focus.button_scale } else { 1.0 };
        Props { scale, ..Props::at(x, self.at.1 + self.layout.dims.inset) }
    }

    fn slide_to(&mut self, kit: &mut Kit, from: f32, glide: bool, spring: Settle) -> std::io::Result<()> {
        let other = |e: ui::error::UiError| std::io::Error::other(format!("{e}"));
        let target = self.pill_x;
        if self.slide.is_none() {
            let Some(group) = &self.pill_group else { return Ok(()) };
            if !glide {
                group.set_pose(at_x(target));
                return Ok(());
            }
            let extent = self.layout.content.max(1.0);
            let track = kit.ui.scene.motion(from.clamp(0.0, extent), MotionBounds::range(0.0, extent, Units::Pixels)).map_err(other)?;
            group
                .bind(&track, PoseBinding { values: [0.0, extent], from: at_x(0.0), to: at_x(extent), properties: PoseProperties::TRANSLATION })
                .map_err(other)?;
            self.slide = Some(track);
        }
        if let Some(track) = &self.slide {
            if glide {
                track.settle(Some(target), None, spring).map_err(other)?;
            } else {
                track.settle(Some(target), Some(0.0), Settle::Timed(MotionToken { duration_ms: 0, ease: Ease::Linear })).map_err(other)?;
            }
        }
        Ok(())
    }

    fn pan_to(&mut self, kit: &mut Kit, glide: bool, spring: Settle) -> std::io::Result<()> {
        let other = |e: ui::error::UiError| std::io::Error::other(format!("{e}"));
        let (Some(content), Some(clip)) = (&self.content, &self.clip) else { return Ok(()) };
        let max = self.layout.max_scroll();
        if self.pan.is_none() {
            let track = kit.ui.scene.motion(0.0, MotionBounds::range(0.0, max, Units::Pixels)).map_err(other)?;
            content.bind(&track, PoseBinding { values: [0.0, max], from: at_x(0.0), to: at_x(-max), properties: PoseProperties::TRANSLATION }).map_err(other)?;
            self.pan = Some(track);
        }
        if let Some(track) = &self.pan {
            if glide {
                track.settle(Some(self.scroll), None, spring).map_err(other)?;
            } else {
                track.settle(Some(self.scroll), Some(0.0), Settle::Timed(MotionToken { duration_ms: 0, ease: Ease::Linear })).map_err(other)?;
            }
        }
        let (more_left, more_right) = self.layout.fades(self.scroll);
        let dims = self.layout.dims;
        let fade = |on: bool| if on { dims.fade } else { 0.0 };
        let ext = dims.height;
        clip.set_clip_feathered(
            Some(Rect { x: self.at.0, y: self.at.1 - ext, w: self.layout.tray, h: dims.height + 2.0 * ext }),
            Edges::new(fade(more_left), fade(more_right), 0.0, 0.0),
        );
        Ok(())
    }

    /// The labels in the weight and ink the state gives them.
    fn draw_labels(&mut self, kit: &mut Kit) {
        if self.drawn == Some((self.state, self.dimmed)) {
            return;
        }
        self.drawn = Some((self.state, self.dimmed));
        let dims = self.layout.dims;
        let (state, dimmed) = (self.state, self.dimmed);
        let ink = Inks::of(kit, dimmed);
        let raise = raise(kit);
        if let Some(t) = &mut self.text {
            let items = items(kit, &self.labels, &self.layout, self.role, state, &ink, raise);
            t.draw(&mut kit.ui, &items);
        }
        for (i, (l, layer)) in self.labels.iter().zip(self.icons.iter_mut()).enumerate() {
            if let (Label::Icon(name), Some(layer)) = (l, layer) {
                super::icon::repaint(kit, layer, name, ink.of_segment(i, state));
                let y = self.at.1 + ((dims.height - dims.glyph) / 2.0).round() - if Some(i) == state.hover { raise } else { 0.0 };
                layer.set(Props::at(self.at.0 + self.layout.x[i] + ((self.layout.w[i] - dims.glyph) / 2.0).round(), y));
            }
        }
    }
}

/// The inks a label takes: the full ink for the chosen, the one under the pill and the one under the pointer, the quiet ink for the rest.
struct Inks {
    full: Rgba,
    quiet: Rgba,
}

impl Inks {
    fn of(kit: &Kit, dimmed: bool) -> Self {
        let dim = |c: Rgba| if dimmed { faded(c, kit.tokens.states.disabled_opacity) } else { c };
        Inks { full: dim(kit.ui.look.ink()), quiet: dim(kit.ui.look.ink2()) }
    }

    fn of_segment(&self, i: usize, state: State) -> Rgba {
        if Some(i) == state.chosen || Some(i) == state.pill() || Some(i) == state.hover { self.full } else { self.quiet }
    }
}

/// How far the segment under the pointer rises.
fn raise(kit: &Kit) -> f32 {
    (kit.space(1) / 2.0).round().max(1.0)
}

/// The words of the labels, each centred in its segment, the chosen one heavy.
fn items<'a>(kit: &Kit, labels: &'a [Label], layout: &Layout, role: TypeRole, state: State, ink: &Inks, raise: f32) -> Vec<Item<'a>> {
    let (plain, bold) = (kit.ty(role), heavy(kit, role));
    let line = line_height(plain);
    labels
        .iter()
        .enumerate()
        .filter_map(|(i, l)| match l {
            Label::Word(w) => {
                let ty = if Some(i) == state.chosen { bold } else { plain };
                let y = ((layout.dims.height - line) / 2.0).round() - if Some(i) == state.hover { raise } else { 0.0 };
                Some(Item::Text(Run { text: w, ty, colour: ink.of_segment(i, state), x: layout.x[i], y, w: layout.w[i], align: Align::Centre }))
            }
            Label::Icon(_) => None,
        })
        .collect()
}

fn under_mut<R>(kit: &mut Kit, host: Option<&Group>, make: impl FnOnce(&mut Kit) -> R) -> R {
    match host {
        Some(g) => {
            let scene = kit.ui.scene.clone();
            scene.adopting(g, || make(kit))
        }
        None => make(kit),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kit::testkit;
    use ui::reference::flatten;

    fn dims(scale: f32) -> Dims {
        Dims::of(&testkit::kit(scale).1, TypeRole::Label)
    }

    #[test]
    fn equal_segments_share_the_width_and_tile_the_tray() {
        for scale in [1.0, 2.0] {
            let d = dims(scale);
            let l = Layout::new(&[40.0, 50.0, 60.0], d, Ask::Equal(600.0));
            assert!(!l.hug && l.tray == 600.0 && l.max_scroll() == 0.0);
            assert!(l.w.iter().all(|w| *w == l.w[0]));
            assert_eq!(l.x[0], d.inset);
            assert!((l.x[2] + l.w[2] - (600.0 - d.inset)).abs() < 3.0, "the last segment ends at the tray's inset: {l:?}");
            for i in 1..3 {
                assert_eq!(l.x[i], l.x[i - 1] + l.w[i - 1], "the segments abut");
            }
            let p = l.pill(1);
            assert_eq!((p.y, p.h), (d.inset, d.height - 2.0 * d.inset));
            assert!(d.radius < d.height / 2.0 && d.radius > 0.0, "{scale}x: a rounded rectangle, not a pill: {d:?}");
            assert_eq!(d.pill_radius(), d.radius - d.inset, "{scale}x: the corners share a centre");
        }
    }

    #[test]
    fn an_equal_row_whose_labels_do_not_fit_becomes_a_hug_row_that_scrolls() {
        let d = dims(2.0);
        let want = [180.0, 60.0, 220.0, 90.0];
        assert!(Layout::natural(&want, d) > 500.0);
        let l = Layout::new(&want, d, Ask::Equal(500.0));
        assert!(l.hug && l.tray == 500.0 && l.max_scroll() > 0.0);
        for (w, seg) in want.iter().zip(&l.w) {
            assert!(*seg >= w + 2.0 * d.pad, "every label has its air");
        }
        let fits = Layout::new(&want, d, Ask::Equal(Layout::natural(&want, d)));
        assert!(!fits.hug, "the natural width is enough");
    }

    #[test]
    fn words_that_fit_the_width_together_but_not_in_equal_shares_take_the_slack_and_keep_the_tray_wide() {
        let d = dims(2.0);
        let want = [60.0, 200.0, 60.0];
        let l = Layout::new(&want, d, Ask::Equal(Layout::natural(&want, d) - 20.0));
        let width = Layout::natural(&want, d) - 20.0;
        assert!(l.hug && l.max_scroll() == 0.0, "{l:?}");
        assert!(l.tray <= width && l.tray > width - want.len() as f32, "the tray keeps its width within a pixel a segment: {} of {width}", l.tray);
        assert!(l.w[1] > l.w[0], "the long word keeps the larger segment");
        assert_eq!(Layout::new(&want, d, l.ask()), l, "the layout makes itself again");
    }

    #[test]
    fn a_hug_row_is_as_wide_as_its_labels_up_to_its_room() {
        let d = dims(1.0);
        let want = [40.0, 100.0, 70.0];
        let l = Layout::new(&want, d, Ask::Hug(2000.0));
        assert!(l.hug && l.max_scroll() == 0.0);
        assert_eq!(l.tray, l.content);
        assert_eq!(l.w[1], (100.0 + 2.0 * d.pad).ceil());
        assert!(l.w[0] >= d.min_seg, "a short label still has a round pill");
        let narrow = Layout::new(&want, d, Ask::Hug(200.0));
        assert_eq!(narrow.tray, 200.0);
        assert_eq!(narrow.max_scroll(), narrow.content - 200.0);
    }

    #[test]
    fn left_and_right_move_one_segment_and_stop_at_the_ends() {
        let l = Layout::new(&[40.0, 40.0, 40.0], dims(1.0), Ask::Equal(400.0));
        assert_eq!([l.step(1, 1), l.step(1, -1), l.step(2, 1), l.step(0, -1)], [2, 0, 2, 0]);
    }

    #[test]
    fn scrolling_keeps_the_chosen_segment_whole_and_clear_of_an_edge_that_fades() {
        for scale in [1.0, 2.0] {
            let d = dims(scale);
            let l = Layout::new(&[120.0; 9], d, Ask::Hug(600.0));
            let mut scroll = 0.0;
            for i in (0..9).chain((0..9).rev()) {
                scroll = l.scroll_to_show(i, scroll);
                let (a, b) = l.shown(i, scroll).expect("the segment shows");
                assert_eq!(b - a, l.w[i], "{scale}x: segment {i} shows whole");
                let (more_left, more_right) = l.fades(scroll);
                if more_left && i > 0 {
                    assert!(a >= d.fade - 0.5, "{scale}x: segment {i} is clear of the left fade");
                }
                if more_right && i + 1 < 9 {
                    assert!(b <= l.tray - d.fade + 0.5, "{scale}x: segment {i} is clear of the right fade");
                }
            }
            assert_eq!(l.scroll_to_show(4, 0.0), l.scroll_to_show(4, l.max_scroll()).min(l.scroll_to_show(4, 0.0)).max(l.scroll_to_show(4, 0.0)));
        }
    }

    #[test]
    fn an_edge_fades_only_when_there_is_more_past_it() {
        let l = Layout::new(&[120.0; 9], dims(1.0), Ask::Hug(600.0));
        assert_eq!(l.fades(0.0), (false, true));
        assert_eq!(l.fades(l.max_scroll() / 2.0), (true, true));
        assert_eq!(l.fades(l.max_scroll()), (true, false));
        let whole = Layout::new(&[120.0; 3], dims(1.0), Ask::Hug(600.0));
        assert_eq!(whole.fades(0.0), (false, false));
    }

    #[test]
    fn the_lifted_pill_and_the_label_stay_inside_the_tray_at_both_scales() {
        for scale in [1.0, 2.0] {
            let (_, kit) = testkit::kit(scale);
            let d = Dims::of(&kit, TypeRole::Label);
            let grow = d.pill_h() * (kit.tokens.focus.button_scale - 1.0) / 2.0;
            assert!(grow < d.inset, "{scale}x: the lifted pill ({grow} px past its rest) stays inside the tray (inset {})", d.inset);
            assert!(kit.line(TypeRole::Label) + 2.0 * kit.space(2) <= d.pill_h(), "{scale}x: the label has air above and below inside the pill");
            assert!(d.inset <= kit.space(4), "{scale}x: the air above and below the tray that a caller keeps clear is small");
        }
    }

    #[test]
    fn the_pointer_picks_the_segment_under_it_as_the_row_is_scrolled() {
        let l = Layout::new(&[100.0; 6], dims(1.0), Ask::Hug(400.0));
        assert_eq!(l.at(-1.0, 0.0), None);
        assert_eq!(l.at(l.tray, 0.0), None);
        assert_eq!(l.at(1.0, 0.0), Some(0), "the air at the end is the first segment's");
        let scroll = l.max_scroll();
        assert_eq!(l.at(l.tray - 2.0, scroll), Some(5));
        let mid = l.x[3] + l.w[3] / 2.0 - scroll;
        assert_eq!(l.at(mid, scroll), Some(3));
        let eq = Layout::new(&[40.0; 3], dims(1.0), Ask::Equal(300.0));
        assert_eq!([eq.at(eq.x[0] + 5.0, 0.0), eq.at(eq.x[1] + 5.0, 0.0), eq.at(eq.x[2] + 5.0, 0.0)], [Some(0), Some(1), Some(2)]);
    }

    fn words(w: &[&str]) -> Vec<Label> {
        w.iter().map(|w| Label::Word((*w).into())).collect()
    }

    #[test]
    fn the_pill_starts_on_its_segment_and_slides_to_the_next_on_a_spring_that_can_be_retargeted() {
        let (mut h, mut kit) = testkit::kit(1.0);
        let spec = Spec { labels: words(&["one", "two", "three"]), ask: Ask::Equal(480.0), role: TypeRole::Label, dimmed: false };
        let mut c = Segmented::new(&mut kit, None, (100.0, 50.0), 0, spec).unwrap();
        c.set(&mut kit, State { chosen: Some(0), ..State::default() }, true).unwrap();
        h.commit();
        let pill = c.pill_layer().id();
        let x_at = |h: &ui::testing::Harness, ns: u64| flatten(&h.all(), 0, ns).iter().find(|l| l.id == pill).map(|l| l.props.x).unwrap();
        let l = c.layout().clone();
        assert!((x_at(&h, 0) - (100.0 + l.x[0])).abs() < 0.5, "the pill is on the first segment");
        c.set(&mut kit, State { chosen: Some(2), ..State::default() }, false).unwrap();
        h.commit();
        let (start, mid, end) = (x_at(&h, 0), x_at(&h, 80_000_000), x_at(&h, 1_000_000_000));
        assert!(start < mid && mid < end, "it slides: {start} {mid} {end}");
        assert!((end - (100.0 + l.x[2])).abs() < 0.5, "and lands on the third segment: {end}");
        c.set(&mut kit, State { chosen: Some(1), ..State::default() }, false).unwrap();
        h.commit();
        assert!((x_at(&h, 5_000_000_000) - (100.0 + l.x[1])).abs() < 0.5, "a retarget lands on the new segment");
    }

    #[test]
    fn with_the_scene_short_of_groups_an_equal_row_takes_none_and_its_pill_still_glides() {
        let (mut h, mut kit) = testkit::kit(1.0);
        let scene = kit.ui.scene.clone();
        let _taken: Vec<_> = (0..kit.room().groups.saturating_sub(SPRING_ROOM - 8)).map(|_| scene.group(None, GroupPose::IDENTITY).expect("a group")).collect();
        let left = kit.room().groups;
        let spec = Spec { labels: words(&["one", "two", "three"]), ask: Ask::Equal(480.0), role: TypeRole::Label, dimmed: false };
        let mut c = Segmented::new(&mut kit, None, (100.0, 50.0), 0, spec).unwrap();
        assert_eq!(kit.room().groups, left, "no group made");
        c.set(&mut kit, State { chosen: Some(0), ..State::default() }, true).unwrap();
        h.commit();
        c.set(&mut kit, State { chosen: Some(2), ..State::default() }, false).unwrap();
        h.commit();
        let pill = c.pill_layer().id();
        let x_at = |h: &ui::testing::Harness, ns: u64| flatten(&h.all(), 0, ns).iter().find(|l| l.id == pill).map(|l| l.props.x).unwrap();
        let l = c.layout().clone();
        let (start, mid, end) = (x_at(&h, 0), x_at(&h, 80_000_000), x_at(&h, 2_000_000_000));
        assert!(start < mid && mid < end, "it glides: {start} {mid} {end}");
        assert!((end - (100.0 + l.x[2])).abs() < 0.5, "and lands on the third segment: {end}");
    }

    #[test]
    fn the_cursor_lifts_the_pill_and_it_settles_back_when_the_cursor_leaves() {
        let (mut h, mut kit) = testkit::kit(1.0);
        let spec = Spec { labels: words(&["one", "two"]), ask: Ask::Equal(300.0), role: TypeRole::Label, dimmed: false };
        let mut c = Segmented::new(&mut kit, None, (0.0, 0.0), 0, spec).unwrap();
        let pill = c.pill_layer().id();
        let scale_at = |h: &ui::testing::Harness, ns: u64| flatten(&h.all(), 0, ns).iter().find(|l| l.id == pill).map(|l| (l.props.scale, l.shown())).unwrap();
        c.set(&mut kit, State { chosen: Some(0), ..State::default() }, true).unwrap();
        h.commit();
        assert_eq!(scale_at(&h, 0), (1.0, true), "at rest the pill marks the choice");
        c.set(&mut kit, State { chosen: Some(0), cursor: Some(1), hover: None }, false).unwrap();
        h.commit();
        assert_eq!(scale_at(&h, 2_000_000_000).0, kit.tokens.focus.button_scale, "the cursor lifts it, on the segment it is on");
        c.set(&mut kit, State { chosen: Some(0), ..State::default() }, false).unwrap();
        h.commit();
        assert_eq!(scale_at(&h, 4_000_000_000).0, 1.0);
        c.set(&mut kit, State::default(), false).unwrap();
        h.commit();
        assert!(!scale_at(&h, 4_000_000_000).1, "with nothing chosen there is no pill");
    }

    #[test]
    fn a_hug_row_wider_than_its_room_pans_to_the_chosen_segment_and_clips_with_a_fade_at_the_edge_that_has_more() {
        let (mut h, mut kit) = testkit::kit(1.0);
        let spec = Spec { labels: words(&["Living Room", "Plant Room", "Nitin's Office", "Dining Room", "Outside", "Garage"]), ask: Ask::Hug(360.0), role: TypeRole::Label, dimmed: false };
        let mut c = Segmented::new(&mut kit, None, (20.0, 10.0), 0, spec).unwrap();
        assert!(c.layout().hug && c.layout().max_scroll() > 0.0);
        c.set(&mut kit, State { chosen: Some(5), ..State::default() }, true).unwrap();
        h.commit();
        let last = c.layout().count() - 1;
        let seg = c.segment(last).unwrap();
        assert_eq!(seg.w, c.layout().w[last], "the chosen segment shows whole");
        assert!(seg.x >= c.frame().x && seg.x + seg.w <= c.frame().right());
        assert_eq!(c.layout().fades(c.scroll()), (true, false), "more to the left, nothing to the right");
        assert_eq!(c.at(seg.x - c.frame().x + 1.0), Some(last));
    }

    #[test]
    fn a_hug_row_that_has_not_scrolled_fades_at_its_right_edge_and_never_cuts_it_hard() {
        let (mut h, mut kit) = testkit::kit(1.0);
        let spec = Spec { labels: words(&["All", "Backyard", "Dining Room", "Exterior", "Front Yard", "Garage"]), ask: Ask::Hug(360.0), role: TypeRole::Label, dimmed: false };
        let mut c = Segmented::new(&mut kit, None, (20.0, 10.0), 0, spec).unwrap();
        c.set(&mut kit, State { chosen: Some(0), ..State::default() }, true).unwrap();
        h.commit();
        assert_eq!(c.scroll(), 0.0);
        let pose = c.clip.as_ref().expect("a row that scrolls has its clip").pose_at(4_000_000_000);
        assert!(pose.feather.right >= c.layout().dims.fade && pose.feather.left == 0.0, "{:?}", pose.feather);
    }
}
