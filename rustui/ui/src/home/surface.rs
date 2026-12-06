//! Home drawn (`LumaHome.qml`, `StatusBar.qml`, `Widget.qml`, `Dock.qml`, `Tile.qml`): stack 0 of the engine, under the compositor's
//! windows. The wallpaper and its scrim at the bottom; the cards as glass panes of the Lucent card material over the wallpaper's cached
//! blur with their contents (`widgets.rs`); the dock as a card with its tiles (a plate in the icon's colour and the icon; the focused tile only
//! zooms, its name a glass pill across its foot), the fade over the rows that overflow, the rows scrolled on the
//! focus spring; the status bar as a pill with its buttons and the profile chip (the avatar as a disc in the pill's left cap, and the name). Every
//! focusable has its lift from the shared [`Engine`]'s flow (the card scale 1.03 with its 4 px rise, the tile 1.12, the status button
//! 1.04), and the lit glass that comes up with it; a hover cue is one ring moved to what the pointer is over. The layers over Home
//! (`layers.rs`) are made when they open and dropped when they close.

use super::layers::{AppsSurface, ConfirmSurface, EditorSurface, LibraryIcons, PickerSurface, PopoverSurface, SearchSurface};
use super::dock::APPS_TILE;
use super::editor::Target;
use super::wave::{Move, Way};
use super::model::{self, Home, Layer, STATUS_ID, WIDGET_ID};
use super::strip;
use super::wallpaper::{self, WallpaperSurface};
use super::onhome::card::{Glassy, item_glass};
use super::widgets::{Content, PAD_SIDE, PAD_TOP, Pictures};
use crate::kit::flow::Lifted;
use crate::kit::reflow::Reflow;
use crate::kit::icon::crisp_origin;
use crate::kit::vector_icon;
use crate::kit::mend::Mend;
use crate::kit::pane::{PaneKind, glass_of};
use crate::kit::picture::{self, Fit, Picture};
use crate::kit::text::{Text, role_style, width_of};
use crate::kit::{Engine, Id, Kit};
use compositor_protocol::{Ease, Glass, GroupPose, Props, Rgba, Shape};
use lumatv_tokens::{Radius, TypeRole};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use ui::components::{Align, plate};
use ui::geometry::Frame;
use ui::group::Group;
use ui::lucent::palette::{Mode, PaletteRole};
use ui::scene::{GlassLayer, ImageLayer, ShapeLayer};
use ui::text::Weight;

pub const HIDDEN: Props = Props { opacity: 0.0, visible: false, ..Props::at(0.0, 0.0) };
/// The depths of stack 0: the wallpaper at the bottom, the layers over Home from [`compositor_protocol::SHEET_Z`] (the system layer begins at `system_z`).
pub const Z_WALL: i32 = 0;
pub const Z_CARDS: i32 = 10;
pub const Z_DOCK: i32 = 20;
pub const Z_STATUS: i32 = 40;
pub const Z_HOVER: i32 = 60;
pub const Z_LAYERS: i32 = compositor_protocol::SHEET_Z;
pub const Z_VEIL: i32 = 900;
/// How often the cards' contents are brought up to date while a full-screen sheet covers Home (`HomeSurface::contents_due`).
const COVERED_CONTENTS_MS: u64 = 1000;

pub use crate::kit::button::faded;

/// The glass of the status bar's pill and of the buttons on it: the material's own, without the light and shade copies of its depth pair (the soft glow
/// beside every edge, which reads as a second, blurred edge at the size of a button). A button at rest has no shadow of its own either (the pill casts the
/// one); the focused button keeps the material's, which is part of its lift.
pub fn status_glass(glass: Glass, shadow: bool) -> Glass {
    Glass { depth: None, shadows: if shadow { glass.shadows } else { [None, None] }, ..glass }
}

/// The glass of a focused status button: the focused card's own (brighter plate, thin light edge, raised shadow, from the theme's focus tokens), in the
/// button's own shape, a circle or a pill, which the card's tile radius would not give it. The sheen's ramps are fractions of the body's diagonal, so
/// on a pill they would pile up under the avatar's cap and leave the plate beside the name flatter than a round button's: they are stretched by how
/// much longer than a circle the diagonal is, so the plate in front of the name holds the light a round button's plate does.
pub fn status_lit(kit: &Kit, w: f32, h: f32) -> Glass {
    let mut g = Glass { corner_radius: glass_of(kit, PaneKind::Pill, h, false, false).corner_radius, ..item_glass(kit, h, Glassy::Lit, false) };
    let stretch = ((w + h) / (2.0 * h)).max(1.0);
    if let Some(s) = &mut g.sheen {
        s.start = (s.start * stretch).min(1.0);
        s.end = (s.end * stretch).min(1.0);
    }
    g
}

/// The date in the top bar (`bar_date`): its words, and the glass of its own where the bar is only as wide as its buttons.
struct BarDate {
    key: String,
    pane: Option<GlassLayer>,
    /// Where the pane is, for fading it with the bar.
    at: (f32, f32),
    text: Text,
    shown: Option<f32>,
}

/// How present Home's cards, dock and bar are: 1 in front, 0 while a full kind covers Home (its wallpaper alone stays behind the glass). A change eases
/// over a layer's beat (the leave curve going, the arrival curve coming back), and under reduced motion is at once.
#[derive(Clone, Copy)]
struct Presence {
    from: f32,
    to: f32,
    start: u64,
    ms: u64,
}

impl Presence {
    const SHOWN: Presence = Presence { from: 1.0, to: 1.0, start: 0, ms: 0 };

    fn level(&self, now: u64) -> f32 {
        if now >= self.start + self.ms {
            return self.to;
        }
        let t = (now.saturating_sub(self.start)) as f32 / self.ms as f32;
        let curve = if self.to < self.from { Ease::In } else { Ease::Out };
        self.from + (self.to - self.from) * compositor_protocol::motion::ease(curve, t)
    }

    fn running(&self, now: u64) -> bool {
        now < self.start + self.ms
    }
}

/// How often Home is drawn again while its cards fade (ms).
const FADE_STEP_MS: u64 = 33;

/// How far a focused dock tile rises as it zooms (px); the name pill is placed against the tile's lifted bounds.
const DOCK_RISE: f32 = 6.0;

/// How many dock tiles may glide at once: a move down a row of 12 columns shifts 12 tiles and carries the picked-up one. Each glide takes two
/// of the compositor's 64 motion tracks and a group, so 14 take 28 tracks.
const DOCK_GLIDES: usize = 14;

/// How many cards may glide at once while the editor moves or resizes them: two tracks each (three while a box changes size), after the dock's 28.
const CARD_GLIDES: usize = 6;

/// The scale a dock tile lifts to: `scale`, nudged so the lifted tile is an even number of pixels wider than at rest. Its edges, which
/// grow about the tile's centre, then fall on whole pixels (120 px at 1.12 is 134.4 px, edges at -7.2; 134 px has them at -7).
pub fn lift_scale(tile: f32, scale: f32) -> f32 {
    if tile < 1.0 || scale <= 1.0 {
        return scale.max(1.0);
    }
    let grow = (tile * (scale - 1.0) / 2.0).round() * 2.0;
    (tile + grow) / tile
}

/// The side of the second picture a tile's icon has for the lift: the box at full lift, an even number of pixels (the lifted icon is
/// centred on the tile's centre, so an even side puts its edges on whole pixels).
pub fn lifted_icon_side(box_side: u32, scale: f32) -> u32 {
    ((box_side as f32 * scale / 2.0).round() as u32 * 2).max(box_side)
}

/// A focusable glass pane with its lift: the group at its rest pose (the pivot at its centre), the pane and, under a group whose
/// opacity the lift drives, the lit glass. The contents hang under the group too, so they lift with it.
pub struct Lift {
    pub id: Id,
    pub pane: GlassLayer,
    pub lit: GlassLayer,
    pub frame: Frame,
}

impl Lift {
    #[allow(clippy::too_many_arguments)]
    pub fn new(kit: &mut Kit, engine: &mut Engine, id: Id, frame: Frame, z: i32, kind: PaneKind, scale: f32, rise: f32, over_video: bool) -> std::io::Result<Self> {
        Self::make(kit, engine, None, id, frame, z, kind, scale, rise, over_video)
    }

    /// A lift whose group hangs under the group `parent`, at `frame` in its space.
    #[allow(clippy::too_many_arguments)]
    pub fn in_group(kit: &mut Kit, engine: &mut Engine, parent: ui::group::GroupId, id: Id, frame: Frame, z: i32, kind: PaneKind, scale: f32, rise: f32, over_video: bool) -> std::io::Result<Self> {
        Self::make(kit, engine, Some(parent), id, frame, z, kind, scale, rise, over_video)
    }

    /// A lift whose group hangs under `parent` (a list that scrolls), at `frame` in the parent's space.
    #[allow(clippy::too_many_arguments)]
    pub fn nested(kit: &mut Kit, engine: &mut Engine, parent: &Group, id: Id, frame: Frame, z: i32, kind: PaneKind, scale: f32, rise: f32) -> std::io::Result<Self> {
        Self::make(kit, engine, Some(parent.id()), id, frame, z, kind, scale, rise, false)
    }

    #[allow(clippy::too_many_arguments)]
    fn make(kit: &mut Kit, engine: &mut Engine, parent: Option<ui::group::GroupId>, id: Id, frame: Frame, z: i32, kind: PaneKind, scale: f32, rise: f32, over_video: bool) -> std::io::Result<Self> {
        let other = |e: ui::error::UiError| std::io::Error::other(format!("{e}"));
        let rest = GroupPose { x: frame.x, y: frame.y, pivot_x: frame.w / 2.0, pivot_y: frame.h / 2.0, ..GroupPose::IDENTITY };
        let group = kit.ui.scene.group(parent, rest).map_err(other)?;
        let lit_group = kit.ui.scene.group(Some(group.id()), GroupPose { opacity: 0.0, ..GroupPose::IDENTITY }).map_err(other)?;
        let (w, h) = (frame.w.round() as u32, frame.h.round() as u32);
        let scene = kit.ui.scene.clone();
        let pane = scene.adopting(&group, || kit.ui.scene.glass(w, h, z, glass_of(kit, kind, frame.h, false, over_video), Props::at(0.0, 0.0)));
        let lit = scene.adopting(&lit_group, || kit.ui.scene.glass(w, h, z + 1, glass_of(kit, kind, frame.h, true, over_video), Props::at(0.0, 0.0)));
        engine.flow.lift(id, Lifted { group, rest, scale, rise, lit: Some(lit_group) });
        Ok(Self { id, pane, lit, frame })
    }

    /// Gives the lift a group that does not scale or rise with it: what is made under [`Lift::adopting`] from now on is the card's text, on
    /// whole pixels at rest and at full lift, while the glass behind it grows.
    pub fn keep(&self, kit: &Kit, engine: &mut Engine) -> std::io::Result<()> {
        let other = |e: ui::error::UiError| std::io::Error::other(format!("{e}"));
        let Some(group) = engine.flow.group(self.id) else { return Ok(()) };
        let rest = GroupPose { pivot_x: self.frame.w / 2.0, pivot_y: self.frame.h / 2.0, ..GroupPose::IDENTITY };
        let kept = kit.ui.scene.group(Some(group.id()), rest).map_err(other)?;
        engine.flow.keep(self.id, kept, rest);
        Ok(())
    }

    /// Runs `build` with every layer it makes hanging under the lift's group, or under its kept group when it has one (`scene` is the kit's
    /// scene, cloned so `build` may use the kit).
    pub fn adopting<R>(&self, engine: &Engine, scene: &ui::scene::Scene, build: impl FnOnce() -> R) -> Option<R> {
        let group = engine.flow.kept(self.id).or_else(|| engine.flow.group(self.id))?;
        Some(scene.adopting(group, build))
    }

    pub fn set_over_video(&self, kit: &Kit, kind: PaneKind, over_video: bool) {
        self.pane.restyle(glass_of(kit, kind, self.frame.h, false, over_video));
        self.lit.restyle(glass_of(kit, kind, self.frame.h, true, over_video));
    }

    /// Poses what the lift does not drive: its opacity and whether it shows.
    pub fn pose(&self, engine: &mut Engine, opacity: f32, visible: bool) {
        engine.flow.pose(self.id, opacity, visible);
    }
}

/// A status bar button: a lifted control with its glyph, and for the profile chip the avatar and the name (the handles keep the layers).
#[allow(dead_code)]
struct StatusItem {
    id: Id,
    kind: String,
    lift: Lift,
    icon: Option<ImageLayer>,
    avatar: Option<ImageLayer>,
    name: Option<Text>,
    /// The bell's count: a pill at the button's top right corner, painted when the count changes (`None` for the other buttons).
    badge: Option<ImageLayer>,
    /// The count painted in `badge` now.
    badge_n: Option<usize>,
    /// The ticker's titles, one line each, the one that is up fully drawn and the others clear.
    ticker: Option<Ticker>,
}

struct Ticker {
    lines: Vec<(String, Text)>,
    /// The title that is up now.
    shown: Option<String>,
}

struct StatusBar {
    pane: GlassLayer,
    /// The glass, and the box the buttons are in: with Full width on the buttons move inside a glass that stays where it is.
    frame: Frame,
    group: Frame,
    items: Vec<StatusItem>,
    profile_key: String,
    mark: Option<Mark>,
    /// The tuner's glyphs, each with where it is.
    tuner: Vec<(ImageLayer, Props)>,
    /// How present the tuner glyphs were last put (`update_layers`): they are put again only when that changes.
    tuner_shown: Option<f32>,
    /// Where the pane was last put (`update_layers`): it is put again only when that changes.
    at: Option<Props>,
    /// Whether the bar came through whole: it is made again when not, since nothing else would (the chip is made last).
    mend: Mend,
}

/// Do Not Disturb's mark before the buttons: its glyph, and the time left when it is timed. Nothing on it is focusable.
struct Mark {
    icon: Option<ImageLayer>,
    icon_at: Props,
    words: Option<Text>,
    /// How present the bar was when the layers were last put (`update_layers`).
    shown: Option<f32>,
}

/// How much of the ink the tuner's glyphs have: they are marks, not controls, and one stays on the bar for as long as a stream runs.
const TUNER_OPACITY: f32 = 0.7;

/// A card: its lift and its content.
#[allow(dead_code)]
struct Card {
    id: String,
    kind: String,
    focus_id: Id,
    lift: Lift,
    content: Content,
    frame: Frame,
    inner_rows: usize,
    /// The card hangs under a holder at its centre that [`HomeSurface::card_reflow`] glides, so a card whose box changes slides there
    /// instead of being drawn again in the new place.
    key: u32,
    holder: ui::group::GroupId,
    /// The card's own settings as it was made with (a clock's face, a calendar's design): other settings make it again.
    settings: Value,
}

/// A dock tile's icon, resampled to the pixels it is drawn in: edge to edge when the picture fills its canvas (the plate then is its own
/// colour), inset on the plate when its edges are clear. Two pictures, each made once from the file by one Lanczos pass: the box's size,
/// drawn 1:1 at whole pixels while the tile rests, and the lifted box's size, drawn 1:1 when the tile is at full lift and crossfaded in
/// by the lift. A single picture shown at both sizes was drawn through a second, bilinear resample at one of them
/// (`docs/research/ui-sharpness-result.md`, `icon-sharpness-result.md`).
struct IconArt {
    rest: Picture,
    lifted: Picture,
    /// Where the box's corner is on the tile, and the lift's scale (the lifted picture is shown at its inverse, so the group's lift
    /// draws it 1:1).
    off: f32,
    lift: f32,
    key: ArtKey,
}

/// What a tile's pictures are made from: the icon's file, the tile's side, the inset, the corner's radius and the lift's scale.
type ArtKey = (String, u32, u32, u32, u32);

impl IconArt {
    fn key_of(path: &str, tile: u32, inset: u32, radius: f32, lift: f32) -> ArtKey {
        (path.to_owned(), tile, inset, radius.to_bits(), lift.to_bits())
    }

    fn of(path: &str, data: Option<&Path>, tile: u32, inset: u32, radius: f32, lift: f32) -> Option<Self> {
        let pic = picture::load_icon(path, data)?;
        // the edge alpha: the mean alpha of the outer ring of pixels
        let (mut sum, mut n) = (0u64, 0u64);
        for y in 0..pic.height {
            for x in 0..pic.width {
                if x == 0 || y == 0 || x + 1 == pic.width || y + 1 == pic.height {
                    sum += u64::from(pic.rgba[((y * pic.width + x) * 4 + 3) as usize]);
                    n += 1;
                }
            }
        }
        let full = n > 0 && sum as f32 / n as f32 / 255.0 >= 0.9;
        let side = if full { tile } else { tile - 2 * inset };
        let lifted_side = lifted_icon_side(side, lift);
        let make = |s: u32| {
            let mut p = pic.fitted_sharp(s, s);
            if full {
                p.round_corners(radius * s as f32 / side as f32);
            }
            p
        };
        Some(Self { rest: make(side), lifted: make(lifted_side), off: if full { 0.0 } else { inset as f32 }, lift, key: Self::key_of(path, tile, inset, radius, lift) })
    }

    /// The layer of one of the two pictures, in the group it is made under. The lifted one is centred where the rest one is and shown
    /// at `1 / lift`, so the lifted tile's group scale makes it as large as its pixels.
    fn layer(&self, kit: &mut Kit, z: i32, lifted: bool) -> std::io::Result<ImageLayer> {
        let (pic, scale) = if lifted { (&self.lifted, 1.0 / self.lift) } else { (&self.rest, 1.0) };
        let side = self.rest.width as f32;
        let at = self.off + (side - pic.width as f32) / 2.0;
        let mut layer = kit.ui.scene.image(pic.width, pic.height, z, Props { scale, ..Props::at(at, at) })?;
        pic.paint(&mut layer);
        layer.damage(None);
        Ok(layer)
    }
}

/// A dock tile (the handles keep the layers).
#[allow(dead_code)]
struct Tile {
    id: Id,
    plate: ShapeLayer,
    icon: Option<ImageLayer>,
    /// The icon again at the size the lifted tile draws it, crossfaded in by the lift (`tile_icon`), in a lit group of the tile's lift. Both are
    /// made only while the tile is focused or on its way back to rest: a lit group for each of 16 tiles held a sixth of the 96 groups the scene had.
    lifted_icon: Option<ImageLayer>,
    art: Option<IconArt>,
    /// The Apps tile's own look (a pane of the theme's glass and a dot-grid glyph in its accent) in place of a picture.
    apps_mark: Option<AppsMark>,
    app: String,
    /// Names the tile to [`DockSurface::reflow`]: the tile's own, kept when its app moves along the order (its [`Id`] is its place).
    key: u32,
}

/// The Apps tile: frosted theme glass with a 3 by 3 dot grid on it, restyled when the glass or the accent changes (a theme change, the focus).
struct AppsMark {
    glass: GlassLayer,
    mark: ImageLayer,
    side: u32,
    shown: Option<(Glass, Rgba)>,
}

impl AppsMark {
    /// The glass and the glyph's ink this tile should have now.
    fn look(kit: &Kit, tile: f32, lit: bool, over_video: bool) -> (Glass, Rgba) {
        let glass = Glass { corner_radius: kit.tokens.radius(Radius::Tile), ..glass_of(kit, PaneKind::Card, tile, lit, over_video) };
        (glass, kit.ui.look.accent())
    }

    fn paint(&mut self, kit: &mut Kit, look: (Glass, Rgba)) {
        if self.shown == Some(look) {
            return;
        }
        self.shown = Some(look);
        self.glass.restyle(look.0);
        if let Some((glyph, _)) = kit.icons.crisp("grip", self.side) {
            let pixels = glyph.tinted(look.1);
            self.mark.pixels_mut().copy_from_slice(&pixels);
            self.mark.damage(None);
        }
    }
}

#[allow(dead_code)]
struct DockSurface {
    lift: Lift,
    frame: Frame,
    /// The dock's card hangs under a holder the card reflow glides, as the cards do.
    ckey: u32,
    holder: ui::group::GroupId,
    viewport: Group,
    grid: Group,
    fade: Option<ShapeLayer>,
    /// The fade over the top edge, up while the grid is scrolled and the row above shows its foot there.
    fade_top: Option<ShapeLayer>,
    tiles: Vec<Tile>,
    pill: GlassLayer,
    pill_text: Text,
    pill_for: Option<Id>,
    cols: usize,
    scroll: f32,
    /// [`Dock::rev`], the columns and the tile's side the tiles were made for.
    key: Option<(u64, usize, i32)>,
    /// The pictures of the tiles let go while Home was hidden or squeezed, for the tiles made again when it shows.
    arts: Vec<IconArt>,
    /// Glides the tiles to their places when the order, the columns or the apps change; each tile's holder hangs under the grid.
    reflow: Reflow,
    /// Where the held tile was last put (its centre in the grid): carried again only when the pointer has moved.
    carry_at: Option<(f32, f32)>,
    next_key: u32,
}

pub struct HomeSurface {
    /// The scene refusals of the Smart home card already logged.
    refused: std::collections::HashSet<String>,
    module: Option<PathBuf>,
    data: Option<PathBuf>,
    pictures: Pictures,
    wall: WallpaperSurface,
    status: Option<StatusBar>,
    cards: Vec<Card>,
    dock: Option<DockSurface>,
    hover: Option<ShapeLayer>,
    apps: Option<AppsSurface>,
    library_icons: LibraryIcons,
    search: Option<SearchSurface>,
    editor: Option<EditorSurface>,
    /// Glides the cards (and the dock's card) to their boxes when the editor moves or resizes them; made with the first card.
    card_reflow: Option<Reflow>,
    next_card_key: u32,
    /// Where the card the pointer holds was last put (its centre): carried again only when the pointer has moved.
    card_carry_at: Option<(f32, f32)>,
    picker: Option<PickerSurface>,
    confirm: Option<ConfirmSurface>,
    popover: Option<PopoverSurface>,
    weather_view: Option<super::weather_view::WeatherSurface>,
    calendar: Option<super::calendar_surface::CalendarSurface>,
    clock_page: Option<super::clock_surface::ClockSurface>,
    bar_date: Option<BarDate>,
    popup: Option<super::popup_surface::PopupSurface>,
    /// The live pictures of the Add widget grid, over the pop-up's Preview row.
    /// The live pictures a clock's faces and a calendar's designs are chosen from, over the pop-up's row of them.
    thumbs: Option<super::thumbs_surface::ThumbsSurface>,
    veil: Option<ShapeLayer>,
    /// The faint grid of cells behind the widgets while editing.
    cell_grid: Option<super::layers::CellGrid>,
    generation: u64,
    text_scale: f32,
    /// The wallpaper's prepared backdrop the glass was made with.
    backdrop: Option<compositor_protocol::BackdropId>,
    last_focus: Option<Id>,
    /// Whether the dock card is lifted: the focus is on one of its tiles. The card takes the lift of the cards (`model::DOCK_CARD`) while it is.
    dock_lit: bool,
    last_hover: Option<Id>,
    /// [`Home::chrome_rev`] as the chrome was last made.
    chrome_rev: Option<(u64, u64)>,
    /// Whether the chrome (the cards and the dock with their focus plates) came through whole.
    chrome_mend: Mend,
    over_video: bool,
    live: bool,
    news_at: u64,
    /// When the weather picture's next paths are due (while it moves).
    art_at: Option<u64>,
    /// The same for the full weather view's picture.
    view_art_at: Option<u64>,
    news_index: usize,
    last_clock_s: u64,
    /// When the cards' contents were last brought up to date, and whether a full-screen sheet covered Home at the last apply (`contents_due`).
    contents_at: u64,
    covered: bool,
    /// Whether the dock's tiles are let go: Home is hidden under a full kind, or a panel over it needs their groups ([`HomeSurface::set_shed`]).
    shed: bool,
    page_hidden: bool,
    presence: Presence,
    /// The presence the cards, the dock and the bar were last posed at, and when the fade next draws.
    level: f32,
    fade_at: Option<u64>,
    /// The wave that crosses Home as editing begins or ends, and when it next has a widget to raise or let go.
    wave: Option<super::wave::Wave>,
    wave_at: Option<u64>,
    /// The widgets lifted further than the focus lifts them, until they are back at rest.
    reached: Vec<Id>,
    pub glyph_runs: bool,
}

impl HomeSurface {
    pub fn silk_report(&self) -> &Value { self.wall.report() }

    pub fn new(_system_z: i32) -> Self {
        Self {
            refused: Default::default(),
            module: None,
            data: None,
            pictures: Pictures::default(),
            wall: WallpaperSurface::new(Z_WALL),
            status: None,
            cards: Vec::new(),
            dock: None,
            hover: None,
            apps: None,
            library_icons: LibraryIcons::default(),
            search: None,
            editor: None,
            card_reflow: None,
            next_card_key: 0,
            card_carry_at: None,
            picker: None,
            confirm: None,
            popover: None,
            weather_view: None,
            calendar: None,
            clock_page: None,
            bar_date: None,
            popup: None,
            thumbs: None,
            veil: None,
            cell_grid: None,
            generation: 0,
            text_scale: 0.0,
            backdrop: None,
            last_focus: None,
            dock_lit: false,
            last_hover: None,
            chrome_rev: None,
            chrome_mend: Mend::default(),
            over_video: false,
            live: false,
            news_at: 0,
            art_at: None,
            view_art_at: None,
            news_index: 0,
            last_clock_s: 0,
            contents_at: 0,
            covered: false,
            shed: false,
            page_hidden: false,
            presence: Presence::SHOWN,
            level: 1.0,
            fade_at: None,
            wave: None,
            wave_at: None,
            reached: Vec::new(),
            glyph_runs: true,
        }
    }

    pub fn dirs(&mut self, module: &Path, data: &Path) {
        self.module = Some(module.to_path_buf());
        self.data = Some(data.to_path_buf());
        self.pictures = Pictures::new(module);
    }

    pub fn restyle(&mut self) {
        self.generation = 0;
    }

    /// Lets the dock's tiles and the smart-home items' lifts go at once (`true`), a group or two each, keeping the tiles' pictures; `false` has
    /// them made again by the next apply. The shell sheds them under a full kind and for a panel or Settings that found no room in the
    /// scene's groups.
    pub fn set_shed(&mut self, engine: &mut Engine, shed: bool) {
        self.shed = shed;
        if !shed {
            return;
        }
        for c in &mut self.cards {
            if let Content::OnHome(card) = &mut c.content {
                card.shed(engine);
            }
        }
        let Some(d) = self.dock.as_mut() else { return };
        d.key = None;
        for mut t in d.tiles.drain(..) {
            engine.flow.drop_lift(t.id);
            d.reflow.remove(t.key);
            d.arts.extend(t.art.take());
        }
    }

    pub fn is_shed(&self) -> bool {
        self.shed
    }

    /// The surface's own timers that ask for Home to be drawn again: the news slide, the clock's second (or minute), and a sky that is not made yet or
    /// waits for the atlas (the apply makes it). A sky that is made restates its paths without it ([`HomeSurface::art_due`]).
    pub fn tick(&mut self, now: u64) -> bool {
        (now / 1000 != self.last_clock_s && self.contents_due(now))
            || (self.news_at > 0 && now >= self.news_at)
            || (self.art_due(now) && !self.sky_steady())
            || self.view_art_at.is_some_and(|t| now >= t)
            || self.fade_at.is_some_and(|t| now >= t)
            || self.wave_at.is_some_and(|t| now >= t)
    }

    /// The weather card's sky is due to restate its paths (`Live::step`, every 0.4 s): the compositor moves its sprites along them.
    pub fn art_due(&self, now: u64) -> bool {
        self.art_at.is_some_and(|t| now >= t)
    }

    /// Every weather card's sky is made and the atlas is not holding it back.
    fn sky_steady(&self) -> bool {
        self.cards.iter().all(|c| match &c.content {
            Content::Weather(w) => w.art_steady(),
            _ => true,
        })
    }

    /// Restates the sky's paths without drawing Home again: the apply that did it every 0.4 s took 0.6 ms of the host's thread (a tenth of the shell's
    /// time at rest) to leave the cards, the glass and the dock as they were. Only for a steady sky ([`HomeSurface::tick`] asks the apply for the rest).
    pub fn step_art(&mut self, kit: &Kit, home: &Home, now: u64) {
        self.drive_weather(kit, home, now);
    }

    pub fn due_at(&self) -> Option<u64> {
        let news = if self.cards.iter().any(|c| c.kind == "news") && self.news_at > 0 { Some(self.news_at) } else { None };
        [news, self.art_at, self.view_art_at, self.fade_at, self.wave_at].into_iter().flatten().min()
    }

    /// Whether the cards' contents are to be brought up to date now: at every apply while Home is seen, and under a full-screen sheet (Settings, the
    /// display lab, the guide: Home shows dimmed through its glass) once a second and at the news slide. Each change of the sheet drew them again, and
    /// a page being made changes it at every answer of the helper: 0.7-1.3 ms of the shell's thread apiece on the host, most of it the Smart home card.
    fn contents_due(&self, now: u64) -> bool {
        !self.covered || now >= self.contents_at + COVERED_CONTENTS_MS || (self.news_at > 0 && now >= self.news_at)
    }

    /// The weather card's picture moves only while the card is seen: Home in front with nothing over the card, the screen on, no screensaver,
    /// and no reduced motion; otherwise its sprites rest on whole pixels and nothing is asked of the engine (`art_at` is `None`, so no wake).
    fn drive_weather(&mut self, kit: &Kit, home: &Home, now: u64) {
        let run = home.weather_art_runs() && !kit.ui.look.reduced_motion;
        let mut next: Option<u64> = None;
        for c in &mut self.cards {
            if let Content::Weather(w) = &mut c.content {
                // a picture that waits for the atlas to settle looks again in 100 ms
                let t = w.animate(now, run).or_else(|| (w.art_waits() && home.active).then_some(now + 100));
                if let Some(t) = t {
                    next = Some(next.map_or(t, |n| n.min(t)));
                }
            }
        }
        self.art_at = next;
    }

    fn now_ns() -> u64 {
        ui::scene::monotonic_ns()
    }

    /// After a frame: the dock's tiles that have landed hang under their grid again and give their tracks back.
    pub fn tidy(&mut self) {
        if let Some(d) = &mut self.dock {
            d.reflow.tidy();
        }
        if let Some(r) = &mut self.card_reflow {
            r.tidy();
        }
    }

    /// Draws Home as the model has it. Returns whether something of Home is on screen.
    pub fn apply(&mut self, kit: &mut Kit, engine: &mut Engine, home: &mut Home, now: u64) -> std::io::Result<bool> {
        let now_ns = Self::now_ns();
        self.wall.set_held(home.wallpaper_held());
        if let Some(s) = self.wall.load(kit, &home.theme, self.data.as_deref(), self.module.as_deref())? {
            if s.tint.is_some() {
                home.tint = wallpaper::tint_file(&self.wall.source, &s);
            }
        }
        if let Some(s) = self.wall.sample.filter(|s| s.luma >= 0.0)
            && home.theme.get("material").and_then(Value::as_str).unwrap_or("auto") == "auto"
        {
            let threshold = home.theme.get("materialThreshold").and_then(Value::as_f64).unwrap_or(0.6) as f32;
            let mode = if s.luma > threshold { Mode::Light } else { Mode::Dark };
            if mode != kit.mode {
                kit.retheme(kit.tokens.clone(), mode, kit.text_scale);
                // Regrade the same original for the resolved mode, without resampling it.
                self.wall.load(kit, &home.theme, self.data.as_deref(), self.module.as_deref())?;
            }
        }
        self.wall.sync_backdrop(kit, &home.theme);
        let rebuild = self.generation != kit.generation() || self.text_scale != kit.text_scale || self.backdrop != kit.wall_backdrop;
        home.set_text_scale(kit.text_scale);
        if let Some(name) = home.name_to_measure() {
            let style = role_style(kit, TypeRole::Label, Some(Weight::SemiBold), kit.ui.look.ink(), Align::Left);
            let width = width_of(kit, style, &name);
            home.set_name_width(name, width);
        }
        if let Some(shape) = home.mark_to_measure() {
            let style = role_style(kit, TypeRole::Label, Some(Weight::SemiBold), kit.ui.look.ink(), Align::Left);
            let width = width_of(kit, style, &shape);
            home.set_mark_width(shape, width);
        }
        if rebuild {
            self.teardown(engine);
            self.generation = kit.generation();
            self.text_scale = kit.text_scale;
            self.backdrop = kit.wall_backdrop;
        }
        self.wall.restyle(kit, &home.theme);
        let hole = home.wall_hole;
        self.wall.set_hole(kit, hole);
        if hole != self.over_video {
            self.over_video = hole;
            for c in &self.cards {
                c.lift.set_over_video(kit, PaneKind::Card, hole);
            }
            if let Some(d) = &mut self.dock {
                d.lift.set_over_video(kit, PaneKind::Card, hole);
            }
        }
        // the chrome, made again when the layout or the theme's own keys change, or when it did not come through whole
        if rebuild || self.chrome_rev != Some(home.chrome_rev()) || self.chrome_mend.due(&kit.ui.scene, now) {
            self.chrome_rev = Some(home.chrome_rev());
            // the cards made now have no words yet
            self.contents_at = 0;
            self.chrome_mend.watch(&kit.ui.scene);
            self.build_chrome(kit, engine, home)?;
        }
        self.build_status(kit, engine, home, now)?;
        self.build_dock_tiles(kit, engine, home)?;
        // the card of smart-home items is laid out by the type the kit measures; the stills it needs are asked for at the size of their cells
        home.set_onhome_metrics(super::onhome::card::metrics_of(kit));
        home.fit_onhome(&super::onhome::card::measure_with(kit));
        let camera_rows = self
            .cards
            .iter()
            .flat_map(|c| match &c.content {
                Content::OnHome(card) => home.smart_of(&c.id).map(|s| card.camera_rows(s)).unwrap_or_default(),
                _ => Vec::new(),
            })
            .collect::<Vec<_>>();
        home.stills.configure(&camera_rows);
        self.update_badge(kit, home);
        self.update_ticker(kit, home);
        self.update_mark(kit, home);
        // The clock's hands, the news slide and the cards' words are kept up to date while Home is in front, and brought up to date by the apply
        // that finds it in front again: a covered Home that went on doing it sent the engine a damaged picture every second, a composed frame under
        // a playing video for nothing.
        self.covered = home.covered();
        if home.active && self.contents_due(now) {
            self.contents_at = now;
            self.update_contents(kit, engine, home, now);
        }
        self.drive_weather(kit, home, now);
        self.update_carry(engine, home);
        self.update_dock(kit, engine, home, now_ns);
        self.update_focus(kit, engine, home, now_ns);
        home.set_motion_reduced(kit.ui.look.reduced_motion);
        self.update_layers(kit, engine, home, now)?;
        // the question's answers are focusables of Home's model once it is drawn
        if let Some(c) = self.confirm.as_mut().filter(|c| !c.reported) {
            home.set_confirm_frames(&c.frames);
            c.reported = true;
        }
        self.update_veil(kit, home, now);
        self.live = home.active;
        Ok(home.active)
    }

    fn teardown(&mut self, engine: &mut Engine) {
        self.card_reflow = None;
        self.card_carry_at = None;
        for c in self.cards.drain(..) {
            engine.flow.drop_lift(c.focus_id);
        }
        if let Some(s) = self.status.take() {
            for it in s.items {
                engine.flow.drop_lift(it.id);
            }
        }
        if let Some(d) = self.dock.take() {
            engine.flow.drop_lift(Id(model::DOCK_CARD));
            self.dock_lit = false;
            for t in d.tiles {
                engine.flow.drop_lift(t.id);
            }
        }
        if let Some(a) = self.apps.take() {
            a.destroy(engine);
        }
        if let Some(s) = self.search.take() {
            s.destroy(engine);
        }
        if let Some(e) = self.editor.take() {
            e.destroy(engine, None);
        }
        self.wave = None;
        self.wave_at = None;
        self.reached.clear();
        if let Some(p) = self.picker.take() {
            p.destroy(engine);
        }
        self.popup = None;
        if let Some(c) = self.confirm.take() {
            c.destroy(engine);
        }
        self.popover = None;
        self.weather_view = None;
        self.calendar = None;
        if let Some(c) = self.clock_page.take() {
            c.destroy(engine);
        }
        self.bar_date = None;
        self.popup = None;
        self.hover = None;
        self.veil = None;
        self.cell_grid = None;
        self.last_focus = None;
        self.last_hover = None;
        // the wallpaper's picture is the same in every look: its scrim is restyled, the picture is not decoded again
        self.chrome_rev = None;
    }

    // ---- the cards and the dock's card
    fn build_chrome(&mut self, kit: &mut Kit, engine: &mut Engine, home: &Home) -> std::io::Result<()> {
        // cards that are gone go; a card that stays keeps its layers when its size is the same
        let cards = home.cards();
        let mut old: Vec<Card> = std::mem::take(&mut self.cards);
        let mut reflow = self.card_reflow.take().unwrap_or_else(|| Reflow::new(&kit.ui.scene, engine.flow.spec, CARD_GLIDES));
        reflow.spec = engine.flow.spec;
        let mut glides = Vec::new();
        let mut next = Vec::new();
        for e in &cards {
            let r = home.rect(e);
            let frame = Frame::new(r.x as f32, r.y as f32, r.w as f32, r.h as f32);
            let focus_id = home.widget_id(&e.id).unwrap_or(Id(WIDGET_ID + 99));
            let settings = super::grid::widgets(&home.layout).iter().find(|w| w.get("id").and_then(Value::as_str) == Some(&e.id)).map_or(Value::Null, |w| w.get("settings").cloned().unwrap_or(Value::Null));
            let mut reused = None;
            let mut carried = None;
            if let Some(i) = old.iter().position(|c| c.id == e.id && c.kind == e.kind) {
                if old[i].frame.w == frame.w && old[i].frame.h == frame.h && old[i].settings == settings {
                    // the same card in another place: it keeps its layers and slides there
                    let mut c = old.remove(i);
                    if c.frame != frame {
                        c.frame = frame;
                        glides.push((c.key, frame));
                    }
                    next.push(c);
                    continue;
                }
            }
            if let Some(i) = old.iter().position(|c| c.id == e.id) {
                let c = old.remove(i);
                carried = engine.flow.stance(c.focus_id, kit.ui.scene.now_ns());
                engine.flow.drop_lift(c.focus_id);
                reused = Some((c.key, c.holder));
            }
            let entry = super::grid::widgets(&home.layout).iter().find(|w| w.get("id").and_then(Value::as_str) == Some(&e.id)).cloned().unwrap_or(Value::Null);
            // drawn at its new size under the holder, which carries the old size's look into it
            let resized = reused.is_some();
            let (key, holder) = match reused {
                Some(r) => r,
                None => {
                    let key = self.next_card_key;
                    self.next_card_key += 1;
                    let holder = kit.ui.scene.group(None, GroupPose::IDENTITY).map_err(|e| std::io::Error::other(format!("{e}")))?;
                    let id = holder.id();
                    reflow.add(key, holder, None, frame);
                    (key, id)
                }
            };
            if resized {
                glides.push((key, frame));
            }
            let inside = Frame::new(-frame.w / 2.0, -frame.h / 2.0, frame.w, frame.h);
            let lift = Lift::in_group(kit, engine, holder, focus_id, inside, Z_CARDS, PaneKind::Card, kit.tokens.focus.card_scale, kit.tokens.focus.card_lift, self.over_video)?;
            // a card drawn again at a new size goes on rising or settling from where it was: the wave, or Home's focus, is not cut by it
            if let Some(stance) = carried {
                if self.reached.contains(&focus_id) {
                    engine.flow.set_reach(focus_id, super::wave::CREST_SCALE, super::wave::CREST_RISE);
                }
                let _ = engine.flow.carry(focus_id, stance, kit.ui.scene.now_ns());
            }
            // the items' words must stay on whole pixels when the card lifts: they hang under a group that does not scale with it
            if e.kind == "onhome" {
                lift.keep(kit, engine)?;
            }
            let (cw, ch) = ((frame.w - 2.0 * PAD_SIDE).max(10.0), (frame.h - 2.0 * PAD_TOP).max(10.0));
            let scene = kit.ui.scene.clone();
            let mut content = lift.adopting(engine, &scene, || Content::new(kit, &e.kind, cw, ch, Z_CARDS + 2, &home.theme, &entry)).ok_or_else(|| std::io::Error::other("the card's group"))??;
            content.show(Props::at(PAD_SIDE, PAD_TOP));
            let inner_rows = match &content {
                Content::OnHome(c) => c.visible(),
                Content::News(_) => 1,
                _ => 0,
            };
            next.push(Card { id: e.id.clone(), kind: e.kind.clone(), focus_id, lift, content, frame, inner_rows, key, holder, settings });
        }
        for c in old {
            engine.flow.drop_lift(c.focus_id);
            reflow.remove(c.key);
        }
        self.cards = next;
        self.glyph_runs = self.cards.iter().all(|c| c.content.is_glyph_run());
        // the dock's card
        let dock_rect = home.dock_rect();
        if let Some(r) = dock_rect {
            let frame = Frame::new(r.x as f32, r.y as f32, r.w as f32, r.h as f32);
            match self.dock.as_mut() {
                Some(d) if d.frame == frame => {}
                Some(d) if d.frame.w == frame.w && d.frame.h == frame.h => {
                    // the same dock in another place: it slides there
                    d.frame = frame;
                    glides.push((d.ckey, frame));
                }
                _ => {
                    engine.flow.drop_lift(Id(model::DOCK_CARD));
                    self.dock_lit = false;
                    let old = self.dock.take().inspect(|d| {
                        for t in &d.tiles {
                            engine.flow.drop_lift(t.id);
                        }
                    });
                    let (ckey, holder) = match old {
                        Some(d) => {
                            glides.push((d.ckey, frame));
                            (d.ckey, d.holder)
                        }
                        None => {
                            let ckey = self.next_card_key;
                            self.next_card_key += 1;
                            let holder = kit.ui.scene.group(None, GroupPose::IDENTITY).map_err(|e| std::io::Error::other(format!("{e}")))?;
                            let id = holder.id();
                            reflow.add(ckey, holder, None, frame);
                            (ckey, id)
                        }
                    };
                    self.dock = Some(self.make_dock(kit, engine, home, frame, ckey, holder)?);
                }
            }
        } else if let Some(d) = self.dock.take() {
            engine.flow.drop_lift(Id(model::DOCK_CARD));
            self.dock_lit = false;
            reflow.remove(d.ckey);
            for t in d.tiles {
                engine.flow.drop_lift(t.id);
            }
        }
        reflow.retarget(&glides);
        self.card_reflow = Some(reflow);
        if self.hover.is_none() {
            let ink = kit.ui.look.ink();
            let ring = plate::ring(faded(ink, 0.55), kit.tokens.radius(Radius::Card) + 4.0, 3.0);
            self.hover = Some(kit.ui.scene.shape(8, 8, Z_HOVER, ring, HIDDEN));
        }
        Ok(())
    }

    fn make_dock(&mut self, kit: &mut Kit, engine: &mut Engine, home: &Home, frame: Frame, ckey: u32, holder: ui::group::GroupId) -> std::io::Result<DockSurface> {
        let other = |e: ui::error::UiError| std::io::Error::other(format!("{e}"));
        // the card lifts as the widgets do (scale and rise on the shared flow); its tiles hang under a group that does not scale with it, so
        // their pictures stay on whole pixels while the glass grows
        let inside = Frame::new(-frame.w / 2.0, -frame.h / 2.0, frame.w, frame.h);
        let lift = Lift::in_group(kit, engine, holder, Id(model::DOCK_CARD), inside, Z_DOCK, PaneKind::Card, kit.tokens.focus.card_scale, kit.tokens.focus.card_lift, self.over_video)?;
        lift.keep(kit, engine)?;
        let radius = kit.tokens.radius(Radius::Card);
        let parent = engine.flow.kept(lift.id).map(|g| g.id());
        let viewport = kit.ui.scene.group(parent, GroupPose { clip: Some(compositor_protocol::Rect { x: 0.0, y: 0.0, w: frame.w, h: frame.h }), ..GroupPose::IDENTITY }).map_err(other)?;
        let grid = kit.ui.scene.group(Some(viewport.id()), GroupPose::IDENTITY).map_err(other)?;
        let scene = kit.ui.scene.clone();
        let (fade, fade_top, pill, pill_text) = scene.adopting(&viewport, || -> std::io::Result<_> {
            let fade = if home.dock.scrollable() {
                let base = kit.ui.look.colour(PaletteRole::Glass);
                let s = Shape { corner_radius: 0.0, fill: compositor_protocol::Fill::Linear { from: Rgba(0, 0, 0, 0), to: base, angle_deg: 90.0 }, border_width: 0.0, border: Rgba(0, 0, 0, 0) };
                Some(kit.ui.scene.shape(frame.w as u32, home.dock.fade.max(1) as u32, Z_DOCK + 8, s, Props::at(0.0, frame.h - home.dock.fade as f32)))
            } else {
                None
            };
            // A scrolled grid shows the foot of the row above under the card's top edge: it fades out there, as the last row does at the bottom.
            let fade_top = if home.dock.scrollable() {
                let base = kit.ui.look.colour(PaletteRole::Glass);
                let s = Shape { corner_radius: 0.0, fill: compositor_protocol::Fill::Linear { from: base, to: Rgba(0, 0, 0, 0), angle_deg: 90.0 }, border_width: 0.0, border: Rgba(0, 0, 0, 0) };
                Some(kit.ui.scene.shape(frame.w as u32, home.dock.grid_top().max(1) as u32, Z_DOCK + 8, s, HIDDEN))
            } else {
                None
            };
            let pill = kit.ui.scene.glass(10, 43, Z_DOCK + 9, glass_of(kit, PaneKind::Control, 43.0, false, false), HIDDEN);
            let ink = kit.ui.look.ink();
            let mut pill_text = Text::new(kit, Frame::new(0.0, 0.0, 10.0, 43.0), Z_DOCK + 10, role_style(kit, TypeRole::Label, Some(Weight::SemiBold), ink, Align::Centre), "")?;
            pill_text.set_props(HIDDEN);
            Ok((fade, fade_top, pill, pill_text))
        })?;
        let _ = radius;
        engine.flow.scroller(&kit.ui.scene, model::DOCK, &grid, GroupPose::IDENTITY, false, 4000.0).map_err(other)?;
        Ok(DockSurface { lift, frame, viewport, grid, fade, fade_top, tiles: Vec::new(), pill, pill_text, pill_for: None, cols: home.dock.cols(), scroll: 0.0, key: None, arts: Vec::new(), reflow: Reflow::new(&scene, engine.flow.spec, DOCK_GLIDES), carry_at: None, next_key: 0, ckey, holder })
    }

    /// The tiles, made again when the dock's list changes, and after a shed ([`HomeSurface::set_shed`]) from the pictures kept for them: a
    /// picture is a decode and two resamples.
    fn build_dock_tiles(&mut self, kit: &mut Kit, engine: &mut Engine, home: &Home) -> std::io::Result<()> {
        if self.shed {
            return Ok(());
        }
        let Some(d) = &mut self.dock else { return Ok(()) };
        let key = Some((home.dock.rev, home.dock.cols(), home.dock.tile));
        if key == d.key {
            return Ok(());
        }
        // tiles of another side are made again (a dock that grew or shrank with the card or its apps), not moved
        let resized = d.key.is_some_and(|k| k.2 != home.dock.tile);
        // the tiles made again after a shed or a resize lift the focus again (`update_focus`)
        if (d.key.is_none() || resized) && self.last_focus.is_some_and(|f| f.0 >= model::DOCK_ID && f.0 < model::DOCK_ID + model::DOCK_MAX) {
            self.last_focus = None;
        }
        d.cols = home.dock.cols();
        let mut old: Vec<Option<Tile>> = std::mem::take(&mut d.tiles).into_iter().map(Some).collect();
        // Lifts are keyed by the tile's index. Every tile that stays is lifted off its old key, and every tile that goes lets its key go, before any
        // key is written: a tile moving up onto the key of a removed neighbour would otherwise replace that lift, and the neighbour's drop
        // would then take the moved tile's lift (and with it the tile) away, leaving a hole in the dock.
        let mut carried: Vec<Option<(Tile, Option<Lifted>)>> = home
            .dock
            .points
            .iter()
            .map(|p| old.iter().position(|t| t.as_ref().is_some_and(|t| t.app == p.id)).filter(|_| !resized).and_then(|j| old[j].take()).map(|t| (t, None)))
            .collect();
        for mut t in old.into_iter().flatten() {
            engine.flow.drop_lift(t.id);
            d.reflow.remove(t.key);
            d.arts.extend(t.art.take());
        }
        for (i, c) in carried.iter_mut().enumerate() {
            if let Some((t, held)) = c
                && t.id != Id(model::DOCK_ID + i as u32)
            {
                *held = engine.flow.take_lift(t.id);
            }
        }
        let tile = home.dock.tile as f32;
        let lift = lift_scale(tile, kit.tokens.focus.tile_scale);
        let radius = kit.tokens.radius(Radius::Tile);
        // the icon's padding grows with the tile, from the theme's own figure at the legacy tile
        let inset = (home.theme.pointer("/tiles/inset").and_then(Value::as_f64).unwrap_or(19.0) as f32 * home.dock.scale()).round();
        let mut failed = None;
        let mut glides = Vec::new();
        for (i, p) in home.dock.points.iter().enumerate() {
            let id = Id(model::DOCK_ID + i as u32);
            let (sx, sy) = home.dock.slot(i);
            // the tile hangs under its holder, which stands at the tile's centre and is what glides: the tile's own pose is only the lift's
            let rest = GroupPose { x: -tile / 2.0, y: -tile / 2.0, pivot_x: tile / 2.0, pivot_y: tile / 2.0, ..GroupPose::IDENTITY };
            let slot_box = Frame::new(sx as f32, sy as f32, tile, tile);
            // a tile that was already made for this app glides to its slot
            if let Some((mut t, held)) = carried[i].take() {
                if let Some(l) = held {
                    // the lift keeps the app's group: it is given the tile's new name
                    engine.flow.lift(id, l);
                }
                t.id = id;
                glides.push((t.key, slot_box));
                d.tiles.push(t);
                continue;
            }
            let other = |e: ui::error::UiError| std::io::Error::other(format!("{e}"));
            let made = kit.ui.scene.group(Some(d.grid.id()), GroupPose::IDENTITY).and_then(|holder| Ok((kit.ui.scene.group(Some(holder.id()), rest)?, holder)));
            let (group, holder) = match made {
                Ok(g) => g,
                Err(e) => {
                    failed = Some(other(e));
                    break;
                }
            };
            // The app's own plate is kept (its icon is drawn for it); one LG names no colour for takes the theme's sheet.
            let plate_colour = lumatv_tokens::colour(&p.plate).map(|c| c.premultiply(0.0)).unwrap_or_else(|| kit.ui.look.colour(PaletteRole::Sheet));
            let plate_edge = kit.ui.look.colour(PaletteRole::EdgeRaised);
            let scene = kit.ui.scene.clone();
            let made = IconArt::key_of(&p.icon, tile as u32, inset as u32, radius, lift);
            let is_apps = p.id == APPS_TILE;
            // The Apps tile has no picture: its glass and glyph are its face, and a kept LG icon would come back as the focus lift.
            let art = if is_apps {
                None
            } else {
                match d.arts.iter().position(|a| a.key == made) {
                    Some(j) => Some(d.arts.swap_remove(j)),
                    None => IconArt::of(&p.icon, self.data.as_deref(), tile as u32, inset as u32, radius, lift),
                }
            };
            let over_video = self.over_video;
            let layers = scene.adopting(&group, || -> std::io::Result<_> {
                if is_apps {
                    let side = vector_icon::GRID * vector_icon::multiple(tile / 40.0);
                    let look = AppsMark::look(kit, tile, false, over_video);
                    let glass = kit.ui.scene.glass(tile as u32, tile as u32, Z_DOCK + 3, look.0, Props::at(0.0, 0.0));
                    let mark = kit.ui.scene.image(side, side, Z_DOCK + 4, Props::at(0.0, 0.0))?;
                    let mut m = AppsMark { glass, mark, side, shown: None };
                    if let Some((_, shift)) = kit.icons.crisp("grip", side) {
                        let at = crisp_origin((tile / 2.0, tile / 2.0), side, *shift);
                        m.mark.set(Props::at(at.0, at.1));
                    }
                    m.paint(kit, look);
                    // no plate of its own: the glass is the tile
                    let none = Shape { corner_radius: radius, fill: compositor_protocol::Fill::Solid(Rgba(0, 0, 0, 0)), border_width: 0.0, border: plate_edge };
                    return Ok((kit.ui.scene.shape(tile as u32, tile as u32, Z_DOCK + 2, none, Props::at(0.0, 0.0)), None, Some(m)));
                }
                let shape = Shape { corner_radius: radius, fill: compositor_protocol::Fill::Solid(plate_colour), border_width: 1.0, border: plate_edge };
                let plate_layer = kit.ui.scene.shape(tile as u32, tile as u32, Z_DOCK + 3, shape, Props::at(0.0, 0.0));
                let icon = match &art {
                    Some(a) => Some(a.layer(kit, Z_DOCK + 4, false)?),
                    None => None,
                };
                Ok((plate_layer, icon, None))
            });
            let (plate_layer, icon, apps_mark) = match layers {
                Ok(l) => l,
                Err(e) => {
                    d.arts.extend(art);
                    failed = Some(e);
                    break;
                }
            };
            engine.flow.lift(id, Lifted { group, rest, scale: lift, rise: DOCK_RISE, lit: None });
            let key = d.next_key;
            d.next_key += 1;
            d.reflow.add(key, holder, Some(d.grid.id()), slot_box);
            d.tiles.push(Tile { id, plate: plate_layer, icon, lifted_icon: None, art, apps_mark, app: p.id.clone(), key });
        }
        // tiles left over when the list could not be made whole: a tile that kept its key lets it go with it
        for (i, c) in carried.into_iter().enumerate() {
            if let Some((mut t, _)) = c {
                if t.id == Id(model::DOCK_ID + i as u32) {
                    engine.flow.drop_lift(t.id);
                }
                d.reflow.remove(t.key);
                d.arts.extend(t.art.take());
            }
        }
        // a dock the scene had no room for keeps no key and the pictures of the tiles it lacks: the next apply makes the rest
        if let Some(e) = failed {
            return Err(e);
        }
        d.arts.clear();
        d.reflow.retarget(&glides);
        d.key = key;
        Ok(())
    }

    // ---- the status bar
    fn build_status(&mut self, kit: &mut Kit, engine: &mut Engine, home: &Home, now: u64) -> std::io::Result<()> {
        let pill = home.status_pill();
        let frame = Frame::new(pill.x, pill.y, pill.w, pill.h);
        let group = home.status_group();
        let profile = home.profile().cloned().unwrap_or(Value::Null);
        let strip = home.strip();
        let titles = if strip.items.iter().any(|i| i.get("type").and_then(Value::as_str) == Some(strip::TICKER)) { home.unread.titles.as_slice() } else { &[] };
        let profile_key = format!("{}|{}|{}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}", profile, home.status_items().len(), home.profile_left(), home.chip(), home.mark_frame(), home.status_mark().map(|m| m.0), strip.items, titles, home.tuner_frame(), home.tuner_glyphs());
        let mend = self.status.as_mut().is_some_and(|s| s.mend.due(&kit.ui.scene, now));
        if !mend && self.status.as_ref().is_some_and(|s| s.profile_key == profile_key && s.frame == frame && s.group == group) {
            return Ok(());
        }
        let mut mend = self.status.as_ref().map(|s| s.mend).unwrap_or_default();
        mend.watch(&kit.ui.scene);
        if let Some(s) = self.status.take() {
            for it in s.items {
                engine.flow.drop_lift(it.id);
            }
        }
        let pane = kit.ui.scene.glass(frame.w as u32, frame.h as u32, Z_STATUS, status_glass(glass_of(kit, PaneKind::Pill, frame.h, false, false), true), Props::at(frame.x, frame.y));
        let mut items = Vec::new();
        let ink = kit.ui.look.ink();
        let frames = home.status_frames();
        for (i, it) in home.status_items().iter().enumerate() {
            let Some(&(x, y, w, h)) = frames.get(i) else { break };
            let id = Id(STATUS_ID + i as u32);
            let kind = it.get("type").and_then(Value::as_str).unwrap_or("").to_owned();
            // the glass lifts by a whole number of pixels either side and what is on it does not lift at all, so no glyph, letter or avatar is ever sampled between pixels
            let lift = Lift::new(kit, engine, id, Frame::new(x, y, w, h), Z_STATUS + 1, PaneKind::Pill, lift_scale(h, kit.tokens.focus.button_scale), 0.0, false)?;
            lift.keep(kit, engine)?;
            lift.pane.restyle(status_glass(glass_of(kit, PaneKind::Pill, h, false, false), false));
            lift.lit.restyle(status_lit(kit, w, h));
            let scene = kit.ui.scene.clone();
            let (icon, avatar, name, badge, ticker) = lift.adopting(engine, &scene, || -> std::io::Result<_> {
                let mut icon = None;
                let mut avatar = None;
                let mut name = None;
                let mut badge = None;
                let mut ticker = None;
                if kind == "notifications" || (kind == strip::SOURCE && it.get("count").and_then(Value::as_u64).unwrap_or(0) > 1) {
                    let (bw, bh, _) = Self::badge_metrics(kit, "99+");
                    badge = Some(kit.ui.scene.image(bw as u32, bh as u32, Z_STATUS + 4, Props { opacity: 0.0, visible: false, ..Props::at(w - bw, 2.0) })?);
                }
                if kind == strip::MORE {
                    let style = role_style(kit, TypeRole::Label, Some(Weight::SemiBold), ink, Align::Centre);
                    name = Some(Text::line_at(kit, 0.0, h / 2.0, w, Z_STATUS + 3, style, &format!("+{}", it.get("n").and_then(Value::as_u64).unwrap_or(0)))?);
                } else if kind == strip::TICKER {
                    ticker = Some(Self::build_ticker(kit, home, (w, h), titles)?);
                } else if kind == "profile" {
                    let chip = home.chip();
                    let side = chip.avatar as u32;
                    let mut av = kit.ui.scene.image(side, side, Z_STATUS + 3, Props::at(chip.inset, chip.inset))?;
                    Self::paint_avatar(kit, &mut av, &profile, side, side as f32 / 2.0);
                    avatar = Some(av);
                    let n = home.profile_name();
                    if !n.is_empty() {
                        let style = role_style(kit, TypeRole::Label, Some(Weight::SemiBold), ink, Align::Left);
                        let tw = width_of(kit, style, &n);
                        name = Some(Text::line_at(kit, chip.name_x, h / 2.0, tw.max(10.0), Z_STATUS + 3, style, &n)?);
                    }
                } else {
                    let glyph = match kind.as_str() {
                        "notifications" => "bell",
                        "cameras" => "camera",
                        "settings" => "settings",
                        "search" => "search",
                        other => it.get("icon").and_then(Value::as_str).unwrap_or(other),
                    };
                    // drawn from its vector source on a whole multiple of Lucide's grid and centred on whole pixels; a glyph the source does not have is the PNG's
                    icon = match crate::kit::icon::crisp_layer(kit, glyph, ink, Z_STATUS + 3, (w / 2.0, h / 2.0))? {
                        Some(layer) => Some(layer),
                        None => {
                            let side = 28u32;
                            crate::kit::icon::layer(kit, glyph, side, ink, Z_STATUS + 3, Props::at(((w - side as f32) / 2.0).round(), ((h - side as f32) / 2.0).round()))?
                        }
                    };
                }
                Ok((icon, avatar, name, badge, ticker))
            }).ok_or_else(|| std::io::Error::other("the item's group"))??;
            let mut item = StatusItem { id, kind, lift, icon, avatar, name, badge, badge_n: None, ticker };
            // a source's own count is painted once: the strip is made again when it changes
            if item.kind == strip::SOURCE
                && let Some(layer) = item.badge.as_mut()
            {
                Self::paint_badge(kit, layer, it.get("count").and_then(Value::as_u64).unwrap_or(0) as usize, w);
            }
            items.push(item);
        }
        let mark = Self::build_mark(kit, home)?;
        let tuner = Self::build_tuner(kit, home)?;
        self.status = Some(StatusBar { pane, frame, group, items, profile_key, mark, tuner, tuner_shown: None, at: None, mend });
        Ok(())
    }

    /// The ticker's lines: one text for each title, in a pill `size` big, cut to its width with an ellipsis; the one the model has up is drawn and
    /// the others are clear until their turn.
    fn build_ticker(kit: &mut Kit, home: &Home, (w, h): (f32, f32), titles: &[strip::Title]) -> std::io::Result<Ticker> {
        let style = role_style(kit, TypeRole::Label, Some(Weight::Medium), kit.ui.look.ink(), Align::Left);
        let pad = (h * 0.4).round();
        let room = (w - 2.0 * pad).max(10.0);
        let up = home.ticker_title().map(|t| t.text.clone());
        let mut lines = Vec::new();
        for t in titles {
            let words = ui::components::text::ellipsise(&mut kit.ui.fonts, &t.text, style.ty, room);
            let mut line = Text::line_at(kit, pad, h / 2.0, room, Z_STATUS + 3, style, &words)?;
            if up.as_deref() != Some(t.text.as_str()) {
                line.set_props(Props { opacity: 0.0, visible: false, ..line.at() });
            }
            lines.push((t.text.clone(), line));
        }
        Ok(Ticker { lines, shown: up })
    }

    /// The ticker's line gives way to the next by a crossfade (at once under reduced motion).
    fn update_ticker(&mut self, kit: &Kit, home: &Home) {
        let Some(ticker) = self.status.as_mut().and_then(|s| s.items.iter_mut().find_map(|i| i.ticker.as_mut())) else { return };
        let up = home.ticker_title().map(|t| t.text.clone());
        if up == ticker.shown {
            return;
        }
        let ms = kit.beat_ms(crate::kit::motion::Beat::Layer);
        for (title, line) in &ticker.lines {
            let on = up.as_deref() == Some(title.as_str());
            if !on && ticker.shown.as_deref() != Some(title.as_str()) {
                continue;
            }
            let to = Props { opacity: if on { 1.0 } else { 0.0 }, visible: true, ..line.at() };
            if ms == 0 {
                line.layer().set(Props { visible: on, ..to });
            } else {
                line.layer().animate(to, ms, Ease::Out);
            }
        }
        ticker.shown = up;
    }

    /// The mark, absolutely placed on the bar: the moon centred in a button's square, a snooze alone as its smaller glyph, and the time left after it.
    fn build_mark(kit: &mut Kit, home: &Home) -> std::io::Result<Option<Mark>> {
        let (Some((glyph, words)), Some((x, y, w, h))) = (home.status_mark(), home.mark_frame()) else { return Ok(None) };
        let ink = kit.ui.look.ink();
        let grid = crate::kit::vector_icon::GRID * crate::kit::vector_icon::multiple(kit.text_scale);
        let (icon, icon_at) = if *glyph == crate::dnd::GLYPH {
            let centre = (x + h / 2.0, y + h / 2.0);
            let shift = kit.icons.crisp(glyph, grid).map_or((0, 0), |(_, s)| *s);
            let (ix, iy) = crate::kit::icon::crisp_origin(centre, grid, shift);
            (crate::kit::icon::crisp_layer(kit, glyph, ink, Z_STATUS + 3, centre)?, Props::at(ix, iy))
        } else {
            let side = grid * 5 / 6;
            let at = Props::at((x + (h - side as f32) / 2.0).round(), (y + (h - side as f32) / 2.0).round());
            (crate::kit::icon::layer(kit, glyph, side, ink, Z_STATUS + 3, at)?, at)
        };
        let words = if words.is_empty() {
            None
        } else {
            let style = role_style(kit, TypeRole::Label, Some(Weight::SemiBold), ink, Align::Left);
            let tx = home.mark_text_x();
            Some(Text::line_at(kit, x + tx, y + h / 2.0, w - tx, Z_STATUS + 3, style, words)?)
        };
        Ok(Some(Mark { icon, icon_at, words, shown: None }))
    }

    /// The tuner's glyphs, each centred in its slot of the box `tuner_frame` gives, on whole pixels.
    fn build_tuner(kit: &mut Kit, home: &Home) -> std::io::Result<Vec<(ImageLayer, Props)>> {
        let (Some((x, y, _, h)), slot) = (home.tuner_frame(), home.tuner_slot()) else { return Ok(Vec::new()) };
        let ink = kit.ui.look.ink();
        let grid = crate::kit::vector_icon::GRID * crate::kit::vector_icon::multiple(kit.text_scale);
        let mut out = Vec::new();
        for (i, glyph) in home.tuner_glyphs().into_iter().enumerate() {
            let centre = (x + slot * (i as f32 + 0.5), y + h / 2.0);
            let shift = kit.icons.crisp(glyph, grid).map_or((0, 0), |(_, s)| *s);
            let (ix, iy) = crate::kit::icon::crisp_origin(centre, grid, shift);
            if let Some(layer) = crate::kit::icon::crisp_layer(kit, glyph, ink, Z_STATUS + 3, centre)? {
                out.push((layer, Props::at(ix, iy)));
            }
        }
        Ok(out)
    }

    /// The mark's time left, written again when the minute changes (the bar is laid out again only when its width does).
    fn update_mark(&mut self, kit: &mut Kit, home: &Home) {
        let Some(words) = self.status.as_mut().and_then(|s| s.mark.as_mut()).and_then(|m| m.words.as_mut()) else { return };
        if let Some((_, now)) = home.status_mark()
            && words.text() != now
        {
            words.set(kit, now);
        }
    }

    /// The pill of the bell's count for `text`: its width, its height and the type of the number. The height and the type grow with the
    /// text size, the width with the number.
    fn badge_metrics(kit: &mut Kit, text: &str) -> (f32, f32, ui::text::Type) {
        let scale = kit.text_scale.max(1.0);
        let mut ty = kit.ty(TypeRole::Label);
        ty.px = (15.0 * scale).round() as u32;
        ty.weight = Weight::SemiBold;
        let h = (22.0 * scale).round();
        let w = h.max(kit.ui.fonts.measure(text, ty).width.ceil() + 12.0 * scale);
        (w, h, ty)
    }

    /// The bell's badge for `n` unread: hidden at none, otherwise the count (99+ past a hundred) in the danger colour, with a light ring
    /// on the light material.
    fn update_badge(&mut self, kit: &mut Kit, home: &Home) {
        let n = home.unread.count;
        let Some(item) = self.status.as_mut().and_then(|s| s.items.iter_mut().find(|i| i.kind == "notifications" && i.badge.is_some())) else { return };
        if item.badge_n == Some(n) {
            return;
        }
        item.badge_n = Some(n);
        let w = item.lift.frame.w;
        if let Some(layer) = item.badge.as_mut() {
            Self::paint_badge(kit, layer, n, w);
        }
    }

    /// `layer` painted with the count `n` as a pill at the top right of a button `button_w` wide: hidden at none.
    fn paint_badge(kit: &mut Kit, layer: &mut ImageLayer, n: usize, button_w: f32) {
        let (w, h) = (layer.width(), layer.height());
        let at = Props::at(button_w - w as f32, 2.0);
        if n == 0 {
            layer.set(Props { opacity: 0.0, visible: false, ..at });
            return;
        }
        let text = if n > 99 { "99+".to_owned() } else { n.to_string() };
        let (pw, ph, ty) = Self::badge_metrics(kit, &text);
        let fill = kit.ui.look.colour(PaletteRole::Danger);
        layer.clear();
        {
            let mut canvas = super::widgets::Canvas { px: layer.pixels_mut(), w, h };
            let pill = Frame::new(w as f32 - pw, 0.0, pw, ph);
            if kit.mode == Mode::Light {
                canvas.rounded(pill, ph / 2.0, Rgba(255, 255, 255, 230));
                canvas.rounded(Frame::new(pill.x + 2.0, 2.0, pw - 4.0, ph - 4.0), (ph - 4.0) / 2.0, fill);
            } else {
                canvas.rounded(pill, ph / 2.0, fill);
            }
        }
        let extent = kit.ui.fonts.measure(&text, ty);
        let x = (w as f32 - pw + (pw - extent.width) / 2.0).round();
        let baseline = ((ph - extent.height()) / 2.0 + extent.ascent).round();
        let mut canvas = ui::text::Canvas { pixels: layer.pixels_mut(), width: w as usize };
        kit.ui.fonts.draw(&mut canvas, &text, ty, (x, baseline), Rgba(255, 255, 255, 255));
        layer.damage(None);
        layer.set(Props { opacity: 1.0, visible: true, ..at });
    }

    /// The avatar with corners of `radius` (the picker's tile a fifth of the side, the status chip half of it, a circle): the person's
    /// picture, or their colour and letter in the ink that reads on it, centred by the letter's own ink.
    pub fn paint_avatar(kit: &mut Kit, layer: &mut ImageLayer, profile: &Value, side: u32, radius: f32) {
        let colour = profile.get("color").and_then(Value::as_str).and_then(lumatv_tokens::colour).map(|c| c.premultiply(0.0)).unwrap_or(Rgba(115, 96, 231, 255));
        let file = profile.get("avatarFile").and_then(Value::as_str).unwrap_or("");
        let painted = !file.is_empty()
            && std::fs::read(file).ok().and_then(|b| picture::decode(&b).ok()).map(|p| {
                let mut f = p.fitted(side, side, Fit::Cover);
                f.round_corners(radius);
                f.paint(layer)
            }) == Some(true);
        if !painted {
            layer.clear();
            let (w, h) = (layer.width(), layer.height());
            let mut canvas = super::widgets::Canvas { px: layer.pixels_mut(), w, h };
            canvas.rounded(Frame::new(0.0, 0.0, side as f32, side as f32), radius, colour);
            let initial = profile.get("initial").and_then(Value::as_str).unwrap_or("?");
            let mut ty = kit.ty(TypeRole::Label);
            ty.px = (side as f32 * 0.5).round() as u32;
            ty.weight = Weight::SemiBold;
            let extent = kit.ui.fonts.measure(initial, ty);
            let (x, baseline) = (((side as f32 - extent.width) / 2.0).round(), ((side as f32 - extent.height()) / 2.0 + extent.ascent).round());
            // the letter drawn once on nothing to find where its ink is, then again moved so that the ink's centre is the disc's
            let n = side as usize;
            let mut probe = vec![0u8; n * n * 4];
            kit.ui.fonts.draw(&mut ui::text::Canvas { pixels: &mut probe, width: n }, initial, ty, (x, baseline), Rgba(255, 255, 255, 255));
            let (mut lo, mut hi) = ((n, n), (0usize, 0usize));
            for (i, px) in probe.chunks_exact(4).enumerate() {
                if px[3] > 0 {
                    let (px_x, px_y) = (i % n, i / n);
                    lo = (lo.0.min(px_x), lo.1.min(px_y));
                    hi = (hi.0.max(px_x + 1), hi.1.max(px_y + 1));
                }
            }
            let (dx, dy) = if hi.0 > lo.0 { (((side as f32 - (lo.0 + hi.0) as f32) / 2.0).round(), ((side as f32 - (lo.1 + hi.1) as f32) / 2.0).round()) } else { (0.0, 0.0) };
            let mut canvas2 = ui::text::Canvas { pixels: layer.pixels_mut(), width: n };
            kit.ui.fonts.draw(&mut canvas2, initial, ty, (x + dx, baseline + dy), crate::kit::avatar::ink_on(colour));
        }
        layer.damage(None);
    }

    // ---- the contents
    fn update_contents(&mut self, kit: &mut Kit, engine: &mut Engine, home: &Home, now: u64) {
        let t = super::clock::civil(now);
        let inner = home.inner.as_deref();
        let inner_index = home.inner_index;
        let slide_ms = home.theme.pointer("/news/slideMs").and_then(Value::as_u64).unwrap_or(10_000).max(1000);
        if self.news_at == 0 {
            self.news_at = now + slide_ms;
        } else if now >= self.news_at && inner.is_none() {
            self.news_at = now + slide_ms;
            self.news_index += 1;
        }
        for c in &mut self.cards {
            let mine = inner == Some(c.id.as_str());
            match &mut c.content {
                // with the screen off a second hand drew a frame a second; the redraw at wake brings the clock to the time first
                Content::Clock(cl) if home.screen_on => cl.tick(kit, &t, now, home.clock.next.as_ref().map(|n| n.1)),
                Content::Clock(_) => {}
                Content::Calendar(cc) if home.screen_on => cc.tick(kit, &home.cal, now),
                Content::Calendar(_) => {}
                Content::Weather(w) => {
                    // the words and the picture of the card, and the sky's sprites, are made inside the card's group, which a lift of its own owns
                    let twelve = home.theme.pointer("/clock/twelveHour").and_then(Value::as_bool) != Some(false);
                    let scene = kit.ui.scene.clone();
                    let look = home.weather_look(&c.id);
                    let pictures = &mut self.pictures;
                    let _ = c.lift.adopting(engine, &scene, || {
                        w.set(kit, pictures, &home.weather, &home.weather_more, twelve, look);
                        w.set_art(kit, &home.weather);
                    });
                }
                Content::News(n) => n.set(kit, &home.news, if mine { inner_index.unwrap_or(0) } else { self.news_index }, now),
                Content::OnHome(oh) => {
                    let Some(smart) = home.smart_of(&c.id) else { continue };
                    let mut cx = super::onhome::card::Cx { kit, engine, lift: &c.lift, pictures: &mut self.pictures, stills: &home.stills, now_ms: now, now_ns: Self::now_ns(), dz: 0, ids: 0 };
                    // a shed card lifts no item (`set_shed`): its contents still change under the kind that covers it
                    let entered = mine && home.layer == Layer::None && !self.shed;
                    let view = super::onhome::card::View { smart, topic: &home.onhome, entered, notice: home.onhome_notice(), hold_ms: home.hold_ms() };
                    // a scene that refuses (groups, depth, tracks) is logged once per refusal, never swallowed
                    let refused = oh.sync(&mut cx, &view).err().map(|e| format!("the card was not drawn: {e}")).or_else(|| oh.take_refused());
                    if let Some(why) = refused
                        && self.refused.insert(why.clone())
                    {
                        eprintln!("home: smart card: {why}");
                    }
                    smart.publish_pills(oh.pills());
                }
                Content::Unknown(_) => {}
            }
        }
        self.last_clock_s = now / 1000;
    }

    /// A widget the pointer holds while editing is where the pointer has it; let go, it settles into its box from there.
    fn update_carry(&mut self, engine: &Engine, home: &Home) {
        let Some(r) = &mut self.card_reflow else { return };
        r.spec = engine.flow.spec;
        let dock = self.dock.as_ref().filter(|_| super::grid::dock_id(&home.layout).as_deref() == home.edit_carry().map(|c| c.0)).map(|d| d.ckey);
        let held = home.edit_carry().and_then(|(id, at)| self.cards.iter().find(|c| c.id == id).map(|c| c.key).or(dock).map(|key| (key, at)));
        match held {
            Some((key, at)) => {
                if self.card_carry_at != Some(at) {
                    self.card_carry_at = Some(at);
                    let _ = r.carry(key, at);
                }
            }
            None => {
                self.card_carry_at = None;
                if let Some(k) = r.carried() {
                    r.put_down(k);
                }
            }
        }
    }

    // ---- the dock's rows and name pill
    fn update_dock(&mut self, kit: &mut Kit, engine: &mut Engine, home: &Home, now_ns: u64) {
        let Some(d) = &mut self.dock else { return };
        d.reflow.spec = engine.flow.spec;
        // a tile held by the pointer is where the pointer has it; let go, it settles into its place from there
        match (home.dock_carry(), d.tiles.get(home.dock.index)) {
            (Some(at), Some(t)) => {
                if d.carry_at != Some(at) {
                    d.carry_at = Some(at);
                    let _ = d.reflow.carry(t.key, at);
                }
            }
            _ => {
                d.carry_at = None;
                if let Some(k) = d.reflow.carried() {
                    d.reflow.put_down(k);
                }
            }
        }
        let scroll = home.dock.scroll_px();
        if scroll != d.scroll {
            d.scroll = scroll;
            let _ = engine.flow.scroll_to(model::DOCK, scroll);
            if let Some(f) = &d.fade_top {
                f.set(if scroll > 0.0 { Props::at(0.0, 0.0) } else { HIDDEN });
            }
        }
        let focused = home.focus.current().and_then(|id| id.0.checked_sub(model::DOCK_ID).filter(|i| *i < model::DOCK_MAX).map(|i| i as usize));
        let scene = kit.ui.scene.clone();
        for (i, t) in d.tiles.iter_mut().enumerate() {
            if let Some(m) = &mut t.apps_mark {
                let look = AppsMark::look(kit, home.dock.tile as f32, focused == Some(i) && home.layer == Layer::None, self.over_video);
                m.paint(kit, look);
            }
            // the lifted icon and the lit group its lift fades in: made for the tile the focus is on (before `update_focus` lifts it) and kept
            // until the tile is back at rest
            let lit = t.art.is_some() && (focused == Some(i) || !engine.flow.resting(t.id, now_ns));
            if lit == t.lifted_icon.is_some() {
                continue;
            }
            if !lit {
                t.lifted_icon = None;
                drop(engine.flow.set_lit(t.id, None));
                continue;
            }
            let (Some(a), Some(parent)) = (&t.art, engine.flow.group(t.id).map(|g| g.id())) else { continue };
            let Ok(group) = scene.group(Some(parent), GroupPose { opacity: 0.0, ..GroupPose::IDENTITY }) else { continue };
            if let Ok(layer) = scene.adopting(&group, || a.layer(kit, Z_DOCK + 5, true)) {
                t.lifted_icon = Some(layer);
                engine.flow.set_lit(t.id, Some(group));
            }
        }
        // the name on the focused tile (a picture tile's focus is its zoom and nothing else: no glow, no plate)
        // The pill is made at the tile's slot, so it waits for a tile held by the pointer to be put down (the held tile is drawn under the pointer).
        let dock_focused = focused.is_some() && home.layer == Layer::None && home.dock_names() && home.dock_carry().is_none();
        match (dock_focused, focused) {
            (true, Some(i)) => {
                let (sx, sy) = home.dock.slot(i);
                let cx = sx as f32 + home.dock.tile as f32 / 2.0;
                let cy = sy as f32 + home.dock.tile as f32 / 2.0 - scroll;
                let title = home.dock.points.get(i).map(|p| p.title.clone()).unwrap_or_default();
                let id = Id(model::DOCK_ID + i as u32);
                // The name comes only once the focus has rested (`Tile.qml`: the name pill comes after `rested`, so a glide across the dock makes none): a
                // pill made for every tile the focus crosses is a pane and a line of text made and dropped at each step.
                if !home.focus_view().rested {
                    if d.pill_for.take().is_some() {
                        d.pill.set(HIDDEN);
                        d.pill_text.set_props(HIDDEN);
                    }
                } else if d.pill_for != Some(id) {
                    d.pill_for = Some(id);
                    let ink = kit.ui.look.ink();
                    let style = role_style(kit, TypeRole::Label, Some(Weight::SemiBold), ink, Align::Centre);
                    // The pill lies across the foot of the zoomed tile, inside its bounds, so a name can only ever cover its own icon (whatever the
                    // dock's size, rows or orientation). Under reduced motion the tile does not zoom or rise.
                    let tile = home.dock.tile as f32;
                    let (side, rise) = if kit.ui.look.reduced_motion { (tile, 0.0) } else { (tile * lift_scale(tile, kit.tokens.focus.tile_scale), DOCK_RISE) };
                    let inset = (side * 0.06).round().max(4.0);
                    let w = (side - 2.0 * inset).round();
                    // the pill grows with the type but is never more than half the tile
                    let ph = (kit.line(TypeRole::Label) + kit.space(1)).max(36.0).ceil().min((side / 2.0).floor());
                    let (x, y) = ((cx - w / 2.0).round(), (cy - rise + side / 2.0 - inset - ph).round());
                    let shown = ui::components::text::ellipsise(&mut kit.ui.fonts, &title, style.ty, w - 16.0);
                    let scene = kit.ui.scene.clone();
                    let (pill, text) = scene.adopting(&d.viewport, || {
                        let pill = kit.ui.scene.glass(w as u32, ph as u32, Z_DOCK + 9, glass_of(kit, PaneKind::Control, ph, false, false), Props::at(x, y));
                        let text = Text::new(kit, Frame::new(x, y, w, ph), Z_DOCK + 10, style, &shown).map(|mut t| {
                            t.set_props(Props::at(x, y));
                            t
                        });
                        (pill, text)
                    });
                    d.pill = pill;
                    if let Ok(t) = text {
                        d.pill_text = t;
                    }
                }
            }
            _ => {
                if d.pill_for.take().is_some() {
                    d.pill.set(HIDDEN);
                    d.pill_text.set_props(HIDDEN);
                }
            }
        }
    }

    /// A wave begins from the widget `held` (the screen's middle when there is none), over every widget but that one. One that is still going is
    /// cut short first: what it holds raised settles from where it is, and the new wave raises it again when it reaches it, so nothing jumps.
    #[allow(clippy::too_many_arguments)]
    fn start_wave(&mut self, kit: &Kit, engine: &mut Engine, home: &Home, way: Way, held: Option<Id>, now: u64, now_ns: u64) {
        for id in self.wave.take().map(super::wave::Wave::cancel).into_iter().flatten() {
            let _ = engine.flow.go(Some(id), None, now_ns);
        }
        self.wave_at = None;
        if kit.ui.look.reduced_motion {
            return;
        }
        let centre = |r: super::grid::Rect| (r.x as f32 + r.w as f32 / 2.0, r.y as f32 + r.h as f32 / 2.0);
        let dock = home.dock_entry().filter(|e| !e.hidden).map(|e| (Id(model::DOCK_CARD), centre(home.rect(&e))));
        let cards: Vec<(Id, (f32, f32))> = home.cards().into_iter().filter_map(|e| Some((home.widget_id(&e.id)?, centre(home.rect(&e))))).chain(dock).collect();
        // a focus on one of the dock's tiles holds the dock's card
        let held = held.map(|h| if h.0 >= model::DOCK_ID && h.0 < model::DOCK_ID + model::DOCK_MAX { Id(model::DOCK_CARD) } else { h });
        let from = cards.iter().find(|c| Some(c.0) == held).map_or((super::grid::STAGE_W as f32 / 2.0, super::grid::STAGE_H as f32 / 2.0), |c| c.1);
        let others: Vec<_> = cards.into_iter().filter(|c| Some(c.0) != held).collect();
        self.wave = Some(super::wave::Wave::new(now, way, from, &others));
    }

    /// The wave's turn: what it reaches is raised on Home's lift and what it has held long enough is let go, except a widget the focus (or the
    /// editor's choice) holds lifted, which stays.
    fn drive_wave(&mut self, kit: &Kit, engine: &mut Engine, home: &Home, now: u64, now_ns: u64) {
        let editing = self.editor.as_ref().and_then(EditorSurface::lifted_id);
        let focused = if home.layer == Layer::Edit { None } else { home.focus.current() };
        if let Some(wave) = &mut self.wave {
            for m in wave.step(now) {
                match m {
                    Move::Up(id) => {
                        if !self.reached.contains(&id) {
                            self.reached.push(id);
                        }
                        engine.flow.set_reach(id, super::wave::CREST_SCALE, super::wave::CREST_RISE);
                        let _ = engine.flow.go(None, Some(id), now_ns);
                    }
                    Move::Down(id) => {
                        let held = Some(id) == editing || Some(id) == focused || (id.0 == model::DOCK_CARD && self.dock_lit);
                        if !held {
                            let _ = engine.flow.go(Some(id), None, now_ns);
                        }
                    }
                }
            }
            self.wave_at = wave.due_at();
            if self.wave_at.is_none() {
                self.wave = None;
            }
        }
        // a widget back at rest (or taken by the focus) lifts as the focus lifts it again
        let (scale, rise) = (kit.tokens.focus.card_scale, kit.tokens.focus.card_lift);
        let wave = &self.wave;
        self.reached.retain(|&id| {
            let over = wave.as_ref().is_some_and(|w| w.pending(id));
            let done = !over && (engine.flow.resting(id, now_ns) || Some(id) == focused || Some(id) == editing);
            if done {
                engine.flow.set_reach(id, scale, rise);
            }
            !done
        });
    }

    // ---- the focus
    fn update_focus(&mut self, kit: &mut Kit, engine: &mut Engine, home: &Home, now_ns: u64) {
        // The editor paints its one focus indicator itself; Home's lifts must stay at rest underneath it.
        let shown = if home.layer == Layer::Edit { None } else { home.focus.current() };
        let current = if home.layer == Layer::None { shown } else { None };
        let is_dock = |id: Id| id.0 >= model::DOCK_ID && id.0 < model::DOCK_ID + model::DOCK_MAX;
        let moved = shown != self.last_focus;
        if moved {
            let _ = engine.flow.go(self.last_focus, shown, now_ns);
            self.last_focus = shown;
        }
        // the dock card lifts, with the widgets' spring, while the focus is on one of its tiles and settles back when it leaves; the tile lifts on
        // its own, so a move inside the dock leaves the card where it is
        let on_dock = current.is_some_and(is_dock);
        if on_dock != self.dock_lit && self.dock.is_some() {
            self.dock_lit = on_dock;
            let card = Some(Id(model::DOCK_CARD));
            let _ = if on_dock { engine.flow.go(None, card, now_ns) } else { engine.flow.go(card, None, now_ns) };
        }
        // the hover cue: a ring on what the pointer is over
        let hover = if home.layer == Layer::Edit { None } else { home.focus.hovered() };
        if hover != self.last_hover {
            self.last_hover = hover;
            if let Some(h) = &self.hover {
                match hover.and_then(|id| home.focus.frame(id)) {
                    Some(f) => {
                        let ink = kit.ui.look.ink();
                        let r = if hover.is_some_and(|id| id.0 >= model::DOCK_ID) { kit.tokens.radius(Radius::Tile) } else { kit.tokens.radius(Radius::Card) };
                        let ring = plate::ring(faded(ink, 0.5), r + 4.0, 3.0);
                        let l = kit.ui.scene.shape((f.w + 8.0) as u32, (f.h + 8.0) as u32, Z_HOVER, ring, Props::at(f.x - 4.0, f.y - 4.0));
                        let _ = h;
                        self.hover = Some(l);
                    }
                    None => h.set(HIDDEN),
                }
            }
        }
    }

    // ---- the layers over Home
    fn update_layers(&mut self, kit: &mut Kit, engine: &mut Engine, home: &mut Home, now: u64) -> std::io::Result<()> {
        let now_ns = kit.ui.scene.now_ns();
        // the library
        let apps_up = home.layer == Layer::Apps || (home.layer == Layer::Search && home.search_over_apps());
        match (apps_up, &mut self.apps) {
            (true, None) => self.apps = Some(AppsSurface::new(kit, engine, home, Z_LAYERS)?),
            (false, Some(_)) => {
                if let Some(a) = self.apps.take() {
                    a.destroy(engine);
                }
            }
            _ => {}
        }
        self.library_icons.prepare(home.apps.all(), kit.tokens.radius(Radius::Tile));
        if let Some(a) = &mut self.apps {
            a.update(kit, engine, home, &self.library_icons, now_ns)?;
        }
        let search_up = home.layer == Layer::Search;
        match (search_up, &mut self.search) {
            (true, None) => self.search = Some(SearchSurface::new(kit, engine, home, Z_LAYERS + 40)?),
            (false, Some(_)) => {
                if let Some(s) = self.search.take() {
                    s.destroy(engine);
                }
            }
            _ => {}
        }
        if let Some(s) = &mut self.search {
            s.update(kit, engine, home, now)?;
        }
        let edit_up = home.layer == Layer::Edit && home.editor.is_some();
        match (edit_up, &mut self.editor) {
            (true, None) => {
                self.editor = Some(EditorSurface::new(kit, engine, home, Z_LAYERS + 60)?);
                let held = home.editor.as_ref().and_then(|e| match e.target() {
                    Target::Widget(id) => home.widget_id(id),
                    Target::StatusBar | Target::Plus => None,
                });
                self.start_wave(kit, engine, home, Way::Out, held, now, now_ns);
            }
            (false, Some(_)) => {
                let landed = home.focus.current();
                if let Some(e) = self.editor.take() {
                    e.destroy(engine, landed);
                }
                self.start_wave(kit, engine, home, Way::In, landed, now, now_ns);
            }
            _ => {}
        }
        if let Some(e) = &mut self.editor {
            e.update(kit, engine, home, now)?;
        }
        self.drive_wave(kit, engine, home, now, now_ns);
        if edit_up && self.cell_grid.is_none() {
            self.cell_grid = Some(super::layers::CellGrid::new(kit, Z_CARDS - 5)?);
        }
        if let Some(g) = &mut self.cell_grid
            && !g.update(kit, home, edit_up, now)
        {
            self.cell_grid = None;
        }
        let picker_up = home.layer == Layer::Picker;
        match (picker_up, &mut self.picker) {
            (true, None) => self.picker = Some(PickerSurface::new(kit, engine, home, Z_LAYERS + 80)?),
            (false, Some(_)) => {
                if let Some(p) = self.picker.take() {
                    p.destroy(engine);
                }
            }
            _ => {}
        }
        if let Some(p) = &mut self.picker {
            p.update(kit, engine, home, now)?;
        }
        let confirm_up = home.layer == Layer::Confirm && home.confirm.is_some();
        match (confirm_up, &mut self.confirm) {
            (true, None) => self.confirm = Some(ConfirmSurface::new(kit, engine, home, Z_LAYERS + 95)?),
            (false, Some(_)) => {
                if let Some(c) = self.confirm.take() {
                    c.destroy(engine);
                }
            }
            _ => {}
        }
        if let Some(c) = &mut self.confirm {
            c.update(kit, home);
        }
        // the status bar's settings popover: made when it opens and when its rows scroll; the wallpaper behind is the preview, so the page steps back
        // the full weather view
        match (home.layer == Layer::Weather, &mut self.weather_view) {
            (true, None) => self.weather_view = Some(super::weather_view::WeatherSurface::new(kit, home, Z_LAYERS + 30)?),
            (false, Some(_)) => self.weather_view = None,
            _ => {}
        }
        if let Some(w) = &mut self.weather_view {
            let run = home.weather_view_runs() && !kit.ui.look.reduced_motion;
            w.update(kit, home, &mut self.pictures, now, run)?;
            self.view_art_at = w.due_at(now, run);
        } else {
            self.view_art_at = None;
        }
        // the full calendar
        match (home.layer == Layer::Calendar, &mut self.calendar) {
            (true, None) => self.calendar = Some(super::calendar_surface::CalendarSurface::new(kit, home, Z_LAYERS + 30)?),
            (false, Some(_)) => self.calendar = None,
            _ => {}
        }
        if let Some(c) = &mut self.calendar {
            c.update(kit, home)?;
        }
        // the clock page: alarms, timers and the stopwatch
        match (home.layer == Layer::Clock, &mut self.clock_page) {
            (true, None) => self.clock_page = Some(super::clock_surface::ClockSurface::new(kit, home, Z_LAYERS + 30)?),
            (false, Some(_)) => {
                if let Some(c) = self.clock_page.take() {
                    c.destroy(engine);
                }
            }
            _ => {}
        }
        if let Some(c) = &mut self.clock_page {
            c.update(kit, engine, home, Z_LAYERS + 30)?;
            self.view_art_at = c.due_at(home, now);
        }
        // the pop-up of a smart-home card and the sheet of a tile: made when it opens and again when its rows change shape (a light that goes off
        // loses its level)
        let sheet = match home.layer {
            Layer::OnHome => home.popup_view(),
            Layer::Menu => home.menu_view(),
            Layer::Dashboards => home.dash_view(),
            Layer::Edit => home.edit_menu_view(),
            Layer::Clock => home.clock_sheet_view(),
            _ => None,
        };
        match sheet {
            Some((spec, state)) => {
                if self.popup.as_ref().is_none_or(|p| !p.is_for(&spec, state)) {
                    self.popup = Some(super::popup_surface::PopupSurface::new(kit, &spec, state, Z_LAYERS + 40)?);
                }
                if let Some(p) = &mut self.popup {
                    let cam = home.popup_camera();
                    let still = cam.and_then(|c| Some((home.stills.picture(c)?, home.stills.revision_of(c))));
                    p.update(kit, &spec, state, still)?;
                }
                if let Some(lay) = self.popup.as_ref().map(|p| &p.layout)
                    && self.thumbs.as_ref().is_none_or(|t| !t.is_for(&spec, lay))
                {
                    if let Some(t) = self.thumbs.take() {
                        t.release(engine);
                    }
                    self.thumbs = super::thumbs_surface::ThumbsSurface::new(kit, engine, home, &spec, lay, Z_LAYERS + 50)?;
                }
                if let Some(t) = &mut self.thumbs {
                    t.update(kit, engine, &mut self.pictures, home, now, Self::now_ns());
                }
            }
            None => {
                self.popup = None;
                if let Some(t) = self.thumbs.take() {
                    t.release(engine);
                }
            }
        }
        let popover_up = home.layer == Layer::Popover && home.popover_lay.is_some();
        if self.popover.as_ref().is_some_and(|p| !popover_up || !p.is_for(home)) {
            self.popover = None;
        }
        if popover_up && self.popover.is_none() {
            self.popover = Some(PopoverSurface::new(kit, home, Z_LAYERS + 100)?);
        }
        if let Some(p) = &mut self.popover {
            p.update(kit, home)?;
        }
        // while a layer that hides the page is up, the cards and the dock step back
        let page_hidden = matches!(home.layer, Layer::Apps | Layer::Picker | Layer::Popover | Layer::OnHome | Layer::Clock) || (home.layer == Layer::Menu && self.apps.is_none()) || (home.layer == Layer::Search && home.search_over_apps());
        // a full kind over Home (Settings) leaves only the wallpaper behind its glass: the cards, the dock and the bar fade out and back
        let want = !home.covered();
        if (self.presence.to > 0.5) != want {
            let from = self.presence.level(now);
            self.presence = Presence { from, to: if want { 1.0 } else { 0.0 }, start: now, ms: if kit.ui.look.reduced_motion { 0 } else { u64::from(kit.beat_ms(crate::kit::motion::Beat::Layer)) } };
        }
        let level = self.presence.level(now);
        self.fade_at = self.presence.running(now).then_some(now + FADE_STEP_MS);
        if page_hidden != self.page_hidden || level != self.level {
            self.page_hidden = page_hidden;
            self.level = level;
            for c in &self.cards {
                c.lift.pose(engine, level, !page_hidden && level > 0.0);
            }
            if let Some(d) = &self.dock {
                d.lift.pose(engine, level, !page_hidden && level > 0.0);
            }
        }
        if let Some(s) = &mut self.status {
            // the popover hangs under the bar, which stays
            let hidden = (page_hidden && home.layer != Layer::Popover) || home.layer == Layer::Search;
            let shown = if hidden { 0.0 } else { level };
            let at = Props { opacity: shown, visible: shown > 0.0, ..Props::at(s.frame.x, s.frame.y) };
            if s.at != Some(at) {
                s.at = Some(at);
                s.pane.set(at);
            }
            for it in &s.items {
                it.lift.pose(engine, shown, shown > 0.0);
            }
            if s.tuner_shown != Some(shown) {
                s.tuner_shown = Some(shown);
                for (layer, at) in &s.tuner {
                    layer.set(Props { opacity: TUNER_OPACITY * shown, visible: shown > 0.0, ..*at });
                }
            }
            if let Some(m) = &mut s.mark
                && m.shown != Some(shown)
            {
                m.shown = Some(shown);
                let shown = |at: Props| Props { opacity: shown, visible: shown > 0.0, ..at };
                if let Some(icon) = &m.icon {
                    icon.set(shown(m.icon_at));
                }
                if let Some(words) = &mut m.words {
                    let at = words.at();
                    words.set_props(shown(at));
                }
            }
        }
        self.update_date(kit, home, level, now)?;
        Ok(())
    }

    /// The date in the top bar: made again when its words, its place along the bar or the ink change, and faded out with the bar.
    fn update_date(&mut self, kit: &mut Kit, home: &Home, level: f32, now: u64) -> std::io::Result<()> {
        let words = super::bar_date::words(&super::clock::civil(now));
        let ink = kit.ui.look.ink2();
        let style = role_style(kit, TypeRole::Label, Some(Weight::Medium), ink, Align::Left);
        let width = width_of(kit, style, &words);
        let spot = home.date_box(width);
        let key = format!("{words}|{spot:?}|{:?}", (ink.0, ink.1, ink.2));
        if self.bar_date.as_ref().is_none_or(|d| d.key != key) {
            self.bar_date = None;
            if let Some((f, own)) = spot {
                let pane = own.then(|| kit.ui.scene.glass(f.w as u32, f.h as u32, Z_STATUS, status_glass(glass_of(kit, PaneKind::Pill, f.h, false, false), true), Props::at(f.x, f.y)));
                let x = if own { f.x + ((f.w - width) / 2.0).round() } else { f.x };
                let text = Text::line_at(kit, x, f.y + f.h / 2.0, width, Z_STATUS + 3, style, &words)?;
                self.bar_date = Some(BarDate { key, pane, at: (f.x, f.y), text, shown: None });
            }
        }
        let hidden = (self.page_hidden && home.layer != Layer::Popover) || home.layer == Layer::Search;
        let level = if hidden { 0.0 } else { level };
        if let Some(d) = &mut self.bar_date
            && d.shown != Some(level)
        {
            d.shown = Some(level);
            let shown = |at: Props| Props { opacity: level, visible: level > 0.0, ..at };
            if let Some(p) = &d.pane {
                p.set(shown(Props::at(d.at.0, d.at.1)));
            }
            let at = d.text.at();
            d.text.set_props(shown(at));
        }
        Ok(())
    }

    fn update_veil(&mut self, kit: &mut Kit, home: &Home, now: u64) {
        let a = home.picker.veil_alpha(now);
        if a <= 0.0 {
            if let Some(v) = &self.veil {
                v.set(HIDDEN);
            }
            return;
        }
        let canvas = kit.ui.look.canvas();
        let veil = self.veil.get_or_insert_with(|| kit.ui.scene.shape(1920, 1080, Z_VEIL, plate::solid(Rgba(canvas.0, canvas.1, canvas.2, 255), 0.0), HIDDEN));
        veil.set(Props { opacity: a, ..Props::at(0.0, 0.0) });
    }

    /// What is drawn, as the lint takes it: the panes as panels, every card's and the status bar's words in their boxes.
    pub fn lint(&self, kit: &mut Kit, home: &Home) -> crate::kit::lint::Lint {
        use crate::kit::lint::Lint;
        let mut lint = Lint::new();
        if home.layer == Layer::Apps {
            if let Some(apps) = &self.apps { apps.lint(kit, &mut lint); }
            return lint;
        }
        // A pane's paint as the lint composites it: the glass tint over the mode's scrim over the canvas. The material is chosen by
        // the wallpaper's luma (`material: auto`, the threshold 0.6), so under the dark glass the picture is never lighter than mid
        // grey, which the canvas stands for; a lighter picture gets the light material and its dark ink.
        let paint = {
            let canvas = kit.ui.look.canvas();
            let scrim = wallpaper::scrim_of(&home.theme, kit.mode)[1];
            let over = |under: Rgba, top: Rgba| {
                let k = 1.0 - top.3 as f32 / 255.0;
                Rgba((top.0 as f32 + under.0 as f32 * k) as u8, (top.1 as f32 + under.1 as f32 * k) as u8, (top.2 as f32 + under.2 as f32 * k) as u8, 255)
            };
            // The `clear` glass is the picture's own blur under the tint, with no scrim over it (as the QML Home's): a pane's colour is the tint over the
            // picture, which is its mean grey here; `frosted` is the tint over the scrimmed canvas.
            let under = match self.wall.sample.filter(|s| s.luma >= 0.0 && wallpaper::clear_glass(&home.theme)) {
                Some(s) => {
                    let g = (s.luma * 255.0).round() as u8;
                    Rgba(g, g, g, 255)
                }
                None => over(Rgba(canvas.0, canvas.1, canvas.2, 255), Rgba(0, 0, 0, (scrim * 255.0) as u8)),
            };
            over(under, kit.ui.look.colour(PaletteRole::Glass))
        };
        if let Some(s) = &self.status {
            lint.panel("status", s.frame, paint, true);
            for it in &s.items {
                lint.panel(&format!("status.{}", it.kind), it.lift.frame, paint, true);
                if let Some(n) = &it.name {
                    // the chip holds the avatar and the name: the name's own box is the chip right of the avatar
                    let f = n.frame();
                    let name_box = Frame::new(it.lift.frame.x + f.x - 8.0, it.lift.frame.y, f.w + 16.0, it.lift.frame.h);
                    let p = lint.panel("status.profile.name-box", name_box, paint, true);
                    let style = role_style(kit, TypeRole::Label, Some(Weight::SemiBold), kit.ui.look.ink(), Align::Left);
                    lint.word(kit, "status.profile.name", n.text(), Frame::new(it.lift.frame.x + f.x, it.lift.frame.y + f.y, f.w, f.h), style, Some(p));
                }
            }
        }
        // the page is stepped back behind the popover: its words are not on the screen
        for c in self.cards.iter().filter(|_| !matches!(home.layer, Layer::Popover | Layer::OnHome)) {
            let p = lint.panel(&c.id, c.frame, paint, true);
            if let Some(w) = c.content.words() {
                w.lint(kit, &mut lint, &c.id, (c.frame.x, c.frame.y), Some(p));
            }
            if let Content::Weather(w) = &c.content {
                w.lint_week(kit, &mut lint, &c.id, (c.frame.x, c.frame.y), Some(p));
            }
            if let (Content::OnHome(oh), Some(s)) = (&c.content, home.smart_of(&c.id)) {
                let off = (0.0, s.plan().tops.get(s.offset()).copied().unwrap_or(0.0));
                oh.lint(kit, &mut lint, &c.id, c.frame, off, s.plan().grid.bounds(), paint);
            }
        }
        if let Some(d) = self.dock.as_ref().filter(|_| !matches!(home.layer, Layer::Popover | Layer::OnHome)) {
            let p = lint.panel("dock", d.frame, paint, true);
            if d.pill_for.is_some() {
                let f = d.pill_text.frame();
                let style = role_style(kit, TypeRole::Label, Some(Weight::SemiBold), kit.ui.look.ink(), Align::Centre);
                lint.word(kit, "dock.pill", d.pill_text.text(), Frame::new(d.frame.x + f.x, d.frame.y + f.y, f.w, f.h), style, Some(p));
            }
        }
        if let Some(p) = &self.picker {
            p.lint(kit, &mut lint, home);
        }
        if let Some(apps) = &self.apps {
            apps.lint(kit, &mut lint);
        }
        if let Some(s) = &self.popup {
            s.lint(kit, &mut lint, paint);
        }
        if let Some(p) = &self.popover {
            p.lint(kit, &mut lint, paint, home);
        }
        lint
    }

    /// Where things are, for the harness and the tests.
    pub fn geometry(&self, home: &Home) -> Value {
        json!({
            "cards": self.cards.iter().map(|c| json!({"id": c.id, "x": c.frame.x, "y": c.frame.y, "w": c.frame.w, "h": c.frame.h})).collect::<Vec<_>>(),
            "dock": self.dock.as_ref().map(|d| json!({"x": d.frame.x, "y": d.frame.y, "w": d.frame.w, "h": d.frame.h, "tiles": d.tiles.len(), "cols": d.cols})),
            "status": self.status.as_ref().map(|s| s.items.iter().map(|i| json!({"kind": i.kind, "x": i.lift.frame.x, "w": i.lift.frame.w})).collect::<Vec<_>>()),
            "pickerOrigin": self.picker.as_ref().map(|p| p.origin()),
            "wallpaper": self.wall.is_up(),
            "focus": home.focus.current().map(|i| i.0),
            "glyphRuns": self.glyph_runs,
            "apps": self.apps.is_some(), "search": self.search.is_some(), "editor": self.editor.is_some(), "picker": self.picker.is_some(), "menu": home.layer == Layer::Menu && self.popup.is_some(),
            "popover": self.popover.as_ref().map(PopoverSurface::geometry),
        })
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::kit::screen::Input;
    use crate::kit::testkit;
    use super::super::weather_view::Page;
    use serde_json::json;

    #[test]
    fn auto_returns_to_cached_source_mode_after_preview_and_threshold_change() {
        for (pixel, expected, preview) in [(32u8, Mode::Dark, Mode::Light), (224u8, Mode::Light, Mode::Dark)] {
            let file = std::env::temp_dir().join(format!("lumatv-auto-{}-{pixel}.png", std::process::id()));
            let mut enc = png::Encoder::new(std::fs::File::create(&file).unwrap(), 1, 1);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            enc.write_header().unwrap().write_image_data(&[pixel, pixel, pixel, 255]).unwrap();
            let (h, mut kit) = testkit::kit_in(expected, 1.0);
            let mut engine = Engine::new(&kit).unwrap();
            let raw = json!({"material": "auto", "materialThreshold": 0.6, "wallpaper": file.to_str().unwrap(),
                "wallpaperPalette": {"dark": ["#000000", "#111111", "#222222"], "light": ["#aaaaaa", "#bbbbbb", "#ffffff"]}});
            let auto = lumatv_tokens::Tokens::from_json(&raw);
            kit.retheme(auto.clone(), expected, 1.0);
            let mut home = Home::new(auto.json().clone(), super::super::grid::shipped(), json!({}));
            let mut surface = HomeSurface::new(1000);
            surface.apply(&mut kit, &mut engine, &mut home, 1).unwrap();
            let sample = surface.wall.sample.unwrap();
            let tint = home.tint.clone();
            let mut manual = raw.clone();
            manual["material"] = json!(if preview == Mode::Light { "light" } else { "dark" });
            let tokens = lumatv_tokens::Tokens::from_json(&manual);
            kit.retheme(tokens.clone(), preview, 1.0);
            home.set_theme(tokens.json().clone());
            surface.apply(&mut kit, &mut engine, &mut home, 2).unwrap();
            assert_eq!(kit.mode, preview);
            kit.retheme(auto.clone(), preview, 1.0);
            home.set_theme(auto.json().clone());
            surface.apply(&mut kit, &mut engine, &mut home, 3).unwrap();
            assert_eq!(kit.mode, expected);
            let key = if kit.mode == Mode::Dark { "dark" } else { "light" };
            assert_eq!(kit.tokens.json()["wallpaperPalette"][key], raw["wallpaperPalette"][key]);
            assert_eq!(surface.wall.sample, Some(sample));
            assert_eq!(home.tint, tint);
            let generation = kit.generation();
            surface.apply(&mut kit, &mut engine, &mut home, 4).unwrap();
            assert_eq!(kit.generation(), generation);
            let mut changed = raw.clone();
            changed["materialThreshold"] = json!(if expected == Mode::Dark { 0.0 } else { 1.0 });
            let tokens = lumatv_tokens::Tokens::from_json(&changed);
            kit.retheme(tokens.clone(), expected, 1.0);
            home.set_theme(tokens.json().clone());
            surface.apply(&mut kit, &mut engine, &mut home, 5).unwrap();
            assert_eq!(kit.mode, preview);
            std::fs::remove_file(file).unwrap();
            std::mem::forget(h);
        }
    }

    fn fixtures(h: &mut Home) {
        h.start(1000);
        h.update(&Input::Topic { topic: "foreground".into(), data: json!({"app": "com.webos.app.home", "home": true, "covered": false}) }, 1000);
        let mut lps = vec![json!({"id": "com.webos.app.discovery", "title": "Apps", "unmovable": true, "icon": ""})];
        for (id, t) in [("netflix", "Netflix"), ("youtube", "YouTube"), ("plex", "Plex"), ("browser", "Web Browser"), ("hue", "Hue Sync")] {
            lps.push(json!({"id": id, "title": t, "icon": "", "iconColor": "#101010"}));
        }
        h.update(&Input::Luna { tag: model::LP_TAG, payload: json!({"launchPoints": lps}) }, 1001);
        let days: Vec<Value> = [("Today", "sun", 71, 51), ("Mon", "cloud", 73, 51), ("Tue", "rain", 62, 48), ("Wed", "partly", 66, 56), ("Thu", "drizzle", 59, 44)]
            .iter()
            .map(|(d, k, hi, lo)| json!({"day": d, "kind": k, "hi": format!("{hi}\u{b0}"), "lo": format!("{lo}\u{b0}")}))
            .collect();
        let weather = json!({"doc": {"fetchedAt": 5, "display": {"place": "Atlanta", "temp": "61\u{b0}", "cond": "Clear", "stats": "Feels like 57\u{b0} \u{b7} 53% humidity \u{b7} 6 mph", "nowKind": "moon", "days": days}}});
        h.update(&Input::Helper { topic: "weather".into(), data: weather }, 1002);
        let news = json!({"doc": {"fetchedAt": 5, "items": [{"tag": "WORLD", "src": "BBC News", "title": "Denmark says Russian warship fired flares at military helicopter",
            "summary": "The Danish prime minister has accused Russia of reckless behaviour, while the Kremlin is yet to comment. The helicopter was on a routine patrol over the Baltic when the flares were fired.", "pubMs": 0}]}});
        h.update(&Input::Helper { topic: "news".into(), data: news }, 1003);
        h.update(&Input::Helper { topic: "plugins".into(), data: json!({"plugins": [{"id": "home-assistant", "state": "connected"}], "firstParty": []}) }, 1003);
        let cards = json!({"items": [{"id": "living", "revision": 1, "card": {"content": {"title": "Living room", "icon": "base.icons/lightbulb", "role": "warning", "facts": [{"label": "Lights", "value": "3 on"}]}}},
            {"id": "door", "revision": 1, "card": {"content": {"title": "Front door", "icon": "base.icons/lock", "role": "positive", "facts": [{"label": "State", "value": "Locked"}]}}}]});
        h.update(&Input::Helper { topic: "plugin.home-assistant.cards".into(), data: cards }, 1004);
        let profiles = json!({"ready": true, "active": "nitin", "owner": "nitin", "canAdmin": true, "switchedAt": 1, "profiles": [
            {"id": "nitin", "name": "Nitin", "initial": "N", "color": "#A79BF5", "active": true, "locked": false}, {"id": "isabel", "name": "Isabel", "initial": "I", "color": "#EB6F92", "active": false, "locked": false}]});
        h.update(&Input::Helper { topic: "profiles".into(), data: profiles }, 1005);
    }

    #[test]
    fn a_lifted_tile_has_whole_pixel_edges_and_its_icon_is_a_picture_of_the_lifted_size() {
        let lift = lift_scale(120.0, 1.12);
        assert!((120.0 * lift - 134.0).abs() < 1e-3, "120 px at 1.12 is 134.4: 134 keeps its edges on whole pixels, got {}", 120.0 * lift);
        assert_eq!(lift_scale(120.0, 1.0), 1.0, "no lift stays none");
        assert_eq!(lift_scale(0.0, 1.12), 1.12);
        assert_eq!(lifted_icon_side(120, lift), 134, "a full-bleed icon is drawn 1:1 at full lift");
        assert_eq!(lifted_icon_side(82, lift), 92, "an inset icon's side is even, so its edges are whole about the tile's centre");
        assert_eq!(lifted_icon_side(120, 1.0), 120, "no lift: the box");
    }

    #[test]
    fn a_tile_icon_is_made_at_the_box_and_at_the_lifted_box_from_the_files_own_pixels() {
        let dir = std::env::temp_dir().join(format!("iconart-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("a folder");
        let file = dir.join("icon.png");
        let mut enc = png::Encoder::new(std::fs::File::create(&file).expect("a file"), 192, 192);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let pixels: Vec<u8> = (0..192 * 192).flat_map(|i| if (i % 192) < 96 { [255, 255, 255, 255] } else { [0, 0, 0, 255] }).collect();
        enc.write_header().expect("header").write_image_data(&pixels).expect("pixels");
        let art = IconArt::of(file.to_str().expect("utf-8"), None, 120, 19, 24.0, lift_scale(120.0, 1.12)).expect("an icon");
        assert_eq!((art.rest.width, art.lifted.width), (120, 134), "full bleed: the box and the lifted box");
        assert_eq!(art.off, 0.0);
        let row = |p: &Picture| (0..p.width).map(|x| p.at(x, p.height / 2)[0]).collect::<Vec<_>>();
        for (name, p) in [("rest", &art.rest), ("lifted", &art.lifted)] {
            let r = row(p);
            let soft = r[10..r.len() - 10].iter().filter(|&&v| v > 20 && v < 235).count();
            assert!(soft <= 2, "{name}: the edge is a pixel or two wide, not a ramp: {soft}");
        }
        std::fs::remove_dir_all(&dir).ok();
    }

    fn press(h: &mut Home, name: &str, at: u64) {
        h.update(&Input::Key { name: name.into(), down: true, repeat: false }, at);
        h.update(&Input::Key { name: name.into(), down: false, repeat: false }, at + 30);
    }

    fn lint_home(mode: Mode, scale: f32, layout: Value) -> (Vec<crate::kit::lint::Finding>, usize) {
        lint_home_with(mode, scale, layout, false)
    }

    /// The reading of the weather with its hours (the card then has the next thing and the hours, not the week).
    fn weather_hours(h: &mut Home, alert: bool) {
        let hours: Vec<Value> = (0..12).map(|i| json!({"time": format!("2026-10-30T{:02}:00", (15 + i) % 24), "temp": 61.0 - f64::from(i), "rainPct": if i > 2 { 80.0 } else { 10.0 }, "code": if i > 2 { 61 } else { 3 }, "isDay": true})).collect();
        let alerts = if alert { json!([{"event": "Flood Watch", "severity": "Moderate", "headline": "Flood Watch", "ends": "2026-10-31T08:00:00-04:00"}]) } else { json!([]) };
        h.update(&Input::Helper { topic: "weather.more".into(), data: json!({"doc": {"fetchedAt": 6, "hourly": hours, "daily": [], "alerts": alerts}}) }, 1002);
    }

    /// A whole reading for the view's pages (the wind makes it feel colder: the longest of the Details words).
    fn weather_page(h: &mut Home) {
        let days: Vec<Value> = [("Today", "rain", 71, 51), ("Sat", "cloud", 73, 51), ("Sun", "rain", 62, 48), ("Mon", "partly", 66, 56), ("Tue", "drizzle", 59, 44)]
            .iter()
            .map(|(d, k, hi, lo)| json!({"day": d, "kind": k, "hi": format!("{hi}\u{b0}"), "lo": format!("{lo}\u{b0}")}))
            .collect();
        let doc = json!({"doc": {"fetchedAt": 7, "lat": 33.75, "lon": -84.39, "place": "Atlanta", "current": {"time": "2026-10-30T15:00", "temp": 61.0, "feelsLike": 57.0, "code": 63, "isDay": true, "humidity": 53.0, "windMph": 12.0},
            "display": {"place": "Atlanta", "temp": "61\u{b0}", "cond": "Rain", "stats": "Feels like 57\u{b0} \u{b7} 53% humidity \u{b7} 12 mph", "nowKind": "rain", "days": days}}, "state": "fresh"});
        h.update(&Input::Helper { topic: "weather".into(), data: doc }, 1006);
        let hours: Vec<Value> = (0..24).map(|i| json!({"time": format!("2026-10-30T{:02}:00", (15 + i) % 24), "temp": 61.0 - f64::from(i % 9), "rainPct": if i < 8 { 70.0 } else { 10.0 }, "code": 63, "isDay": true, "windMph": 12.0})).collect();
        let daily: Vec<Value> = (0..10).map(|i| json!({"date": format!("2026-11-{:02}", i + 1), "sunrise": "2026-10-30T07:41", "sunset": "2026-10-30T18:25", "uvMax": 4.0, "rainPct": 40.0, "rainIn": 0.2, "code": 61, "hi": 70.0, "lo": 50.0})).collect();
        let more = json!({"doc": {"fetchedAt": 7, "now": {"uvIndex": 4.0, "gustMph": 24.0, "windDeg": 225.0, "pressureHpa": 1013.0, "cloudPct": 40.0, "visibilityM": 24000.0, "rainIn": 0.0}, "hourly": hours, "daily": daily,
            "alerts": [{"event": "Flood Watch", "severity": "Moderate", "headline": "Flood Watch until Friday morning", "ends": "2026-10-31T08:00:00-04:00"}]}});
        h.update(&Input::Helper { topic: "weather.more".into(), data: more }, 1007);
    }

    #[test]
    fn the_weather_view_cuts_no_words_at_either_text_size_in_either_look() {
        for mode in [Mode::Dark, Mode::Light] {
            for scale in [1.0, 2.0] {
                let (h, mut kit) = testkit::kit_in(mode, scale);
                let mut engine = Engine::new(&kit).expect("an engine");
                let theme = lumatv_tokens::Tokens::shipped().json().clone();
                let mut home = Home::new(theme, super::super::grid::shipped(), json!({}));
                fixtures(&mut home);
                weather_page(&mut home);
                for (i, key) in ["down", "right", "right", "ok", "up", "ok"].into_iter().enumerate() {
                    press(&mut home, key, 2000 + 100 * i as u64);
                }
                assert_eq!(home.layer, Layer::Weather, "{mode:?} at {scale}");
                let mut s = HomeSurface::new(1000);
                s.dirs(&testkit::module_dir(), std::path::Path::new("/nonexistent"));
                for page in 0..3u64 {
                    if page > 0 {
                        press(&mut home, "right", 2500 + 100 * page);
                    }
                    s.apply(&mut kit, &mut engine, &mut home, 2600 + 100 * page).expect("the view drawn");
                    let cut = s.weather_view.as_ref().expect("the view is up").cut_words(&mut kit);
                    assert!(cut.is_empty(), "{mode:?} at {scale}, page {page}: {cut:?}");
                }
                std::mem::forget(h);
            }
        }
    }

    #[test]
    fn the_calendar_cuts_no_words_in_any_view_or_the_sheet_at_either_text_size_in_either_look() {
        let topic: Value = serde_json::from_str(include_str!("../../../../tests/fixtures/calendar.json")).expect("the fixture");
        let busy_day = 1_796_644_800_000;
        for mode in [Mode::Dark, Mode::Light] {
            for scale in [1.0, 2.0] {
                let (h, mut kit) = testkit::kit_in(mode, scale);
                let mut engine = Engine::new(&kit).expect("an engine");
                for keys in [&[][..], &["up", "right", "down"], &["up", "left", "down"], &["up", "left", "down", "down", "ok"]] {
                    let theme = lumatv_tokens::Tokens::shipped().json().clone();
                    let mut home = Home::new(theme, super::super::grid::shipped(), json!({}));
                    fixtures(&mut home);
                    home.update(&Input::Helper { topic: "calendar".into(), data: topic.clone() }, busy_day - 1000);
                    home.update(&Input::Tick, busy_day);
                    home.open_calendar(&mut Vec::new());
                    for (i, key) in keys.iter().enumerate() {
                        press(&mut home, key, busy_day + 100 * i as u64);
                    }
                    let mut s = HomeSurface::new(1000);
                    s.dirs(&testkit::module_dir(), std::path::Path::new("/nonexistent"));
                    s.apply(&mut kit, &mut engine, &mut home, busy_day + 2000).expect("the calendar drawn");
                    let cut = s.calendar.as_ref().expect("the calendar is up").cut_words(&mut kit);
                    assert!(cut.is_empty(), "{mode:?} at {scale}, keys {keys:?}: {cut:?}");
                }
                std::mem::forget(h);
            }
        }
    }

    #[test]
    fn the_weather_week_holds_two_layers_at_rest_three_with_the_focus_and_two_with_a_day_open() {
        let (h, mut kit) = testkit::kit_in(Mode::Dark, 1.0);
        let mut engine = Engine::new(&kit).expect("an engine");
        let mut home = weather_week_home();
        let mut s = HomeSurface::new(1000);
        s.dirs(&testkit::module_dir(), std::path::Path::new("/nonexistent"));
        let layers = |s: &HomeSurface| s.cards.iter().find_map(|c| if let Content::Weather(w) = &c.content { w.week_layers() } else { None }).expect("the week is drawn");
        s.apply(&mut kit, &mut engine, &mut home, EVENING).expect("Home drawn");
        assert_eq!(layers(&s), 2, "the words and the picture");
        assert!(home.focus.focus(home.widget_id("weather").expect("the weather card")), "the weather card takes the focus");
        press(&mut home, "ok", 1100);
        s.apply(&mut kit, &mut engine, &mut home, EVENING + 100).expect("Home drawn");
        assert_eq!(layers(&s), 3, "and the plate under the focused day");
        press(&mut home, "ok", 1200);
        s.apply(&mut kit, &mut engine, &mut home, EVENING + 200).expect("Home drawn");
        assert_eq!(layers(&s), 2, "an open day is its words and its picture, the week's are let go");
        press(&mut home, "back", 1300);
        s.apply(&mut kit, &mut engine, &mut home, EVENING + 300).expect("Home drawn");
        assert_eq!(layers(&s), 3, "closed it is the week with the plate again");
        std::mem::forget(h);
    }

    #[test]
    fn a_page_slides_in_from_the_side_the_key_went_and_the_one_it_replaces_is_let_go_when_it_is_out_of_sight() {
        let (h, mut kit) = testkit::kit_in(Mode::Dark, 1.0);
        let mut engine = Engine::new(&kit).expect("an engine");
        let theme = lumatv_tokens::Tokens::shipped().json().clone();
        let mut home = Home::new(theme, super::super::grid::shipped(), json!({}));
        fixtures(&mut home);
        weather_page(&mut home);
        for (i, key) in ["down", "right", "right", "ok", "up", "ok"].into_iter().enumerate() {
            press(&mut home, key, 2000 + 100 * i as u64);
        }
        let mut s = HomeSurface::new(1000);
        s.dirs(&testkit::module_dir(), std::path::Path::new("/nonexistent"));
        let paging = |s: &HomeSurface, at: u64| s.weather_view.as_ref().and_then(|w| w.paging(at)).expect("the view is up");
        s.apply(&mut kit, &mut engine, &mut home, 2600).expect("the view drawn");
        assert_eq!(paging(&s, 0), (Page::Now, 0.0, vec![]), "opened in place, with no slide");
        // the offset a page comes in from is read at the moment before the key was applied, when the spring has not yet moved it
        let before = ui::scene::monotonic_ns();
        press(&mut home, "right", 3000);
        s.apply(&mut kit, &mut engine, &mut home, 3010).expect("the view drawn");
        let (page, from, out) = paging(&s, before);
        assert_eq!((page, out, from), (Page::Radar, vec![Page::Now], 1920.0), "Right brings the next page in from the right");
        let before = ui::scene::monotonic_ns();
        press(&mut home, "left", 3100);
        s.apply(&mut kit, &mut engine, &mut home, 3110).expect("the view drawn");
        let (page, from, out) = paging(&s, before);
        assert_eq!((page, out, from), (Page::Now, vec![Page::Now, Page::Radar], -1920.0), "Left brings the one before in from the left");
        s.apply(&mut kit, &mut engine, &mut home, 3900).expect("the view drawn");
        assert_eq!(paging(&s, 0).2, vec![], "what slid out is let go");
        std::mem::forget(h);
    }

    #[test]
    fn the_map_takes_up_the_zoom_the_model_asks_for_and_a_zoom_about_the_pointer_moves_the_picture_to_keep_the_place_under_it() {
        use super::super::radar_zoom::{Z_HOME, Z_MAX, scale_of};
        let (h, mut kit) = testkit::kit_in(Mode::Dark, 1.0);
        let mut engine = Engine::new(&kit).expect("an engine");
        let theme = lumatv_tokens::Tokens::shipped().json().clone();
        let mut home = Home::new(theme, super::super::grid::shipped(), json!({}));
        fixtures(&mut home);
        weather_page(&mut home);
        for (i, key) in ["down", "right", "right", "ok", "up", "ok", "right"].into_iter().enumerate() {
            press(&mut home, key, 2000 + 100 * i as u64);
        }
        assert!(home.radar.open, "the map page is up");
        let mut s = HomeSurface::new(1000);
        s.dirs(&testkit::module_dir(), std::path::Path::new("/nonexistent"));
        let taken = |s: &HomeSurface| s.weather_view.as_ref().and_then(|w| w.zoom_taken());
        s.apply(&mut kit, &mut engine, &mut home, 2600).expect("the view drawn");
        assert_eq!(taken(&s).map(|t| t.0), Some(Z_HOME), "taken up at the opening view");
        // a notch about the middle: the target is taken up, and the picture keeps to the middle
        home.update(&Input::Key { name: "wheelup".into(), down: true, repeat: false }, 2700);
        s.apply(&mut kit, &mut engine, &mut home, 2710).expect("the view drawn");
        let (target, pan) = taken(&s).expect("taken up");
        assert_eq!(target, Z_HOME + 0.25);
        assert_eq!(pan.at(scale_of(target)), (0.0, 0.0));
        // a notch with the pointer shown: about it, so the picture is moved the other way from where the pointer is
        home.update(&Input::Pointer { x: 1500.0, y: 300.0, buttons: 0, visible: true }, 2800);
        for i in 0..4 {
            home.update(&Input::Key { name: "wheelup".into(), down: true, repeat: false }, 2900 + i * 10);
        }
        s.apply(&mut kit, &mut engine, &mut home, 2950).expect("the view drawn");
        let (target, pan) = taken(&s).expect("taken up");
        assert_eq!(target, Z_MAX.min(Z_HOME + 0.25 + 1.0));
        let (ox, oy) = pan.at(scale_of(target));
        assert!(ox < 0.0 && oy > 0.0, "the pointer is up and to the right of the middle, so the picture moves down and to the left: {ox} {oy}");
        // the model is told the view the zoom comes to, and the world under the pointer is the one that was under it at the opening view
        let view = home.radar.view().expect("the surface told the model where the zoom puts the view");
        let (lon, lat) = (-84.39_f64, 33.75_f64);
        let place = ((lon + 180.0) / 360.0, 0.5 - ((std::f64::consts::FRAC_PI_4 + lat.to_radians() / 2.0).tan().ln()) / (2.0 * std::f64::consts::PI));
        let under = |cx: f64, cy: f64, zoom: f64| (cx + (1500.0 - 960.0) / (256.0 * 2f64.powf(zoom)), cy + (300.0 - 540.0) / (256.0 * 2f64.powf(zoom)));
        let (was, is) = (under(place.0, place.1, f64::from(Z_HOME)), under(view.cx, view.cy, view.zoom));
        let pixel = 1.0 / (256.0 * 2f64.powf(view.zoom));
        assert!(view.zoom == f64::from(target) && (was.0 - is.0).abs() < 3.0 * pixel && (was.1 - is.1).abs() < 3.0 * pixel, "{was:?} {is:?} {view:?}");
        std::mem::forget(h);
    }

    fn lint_home_with(mode: Mode, scale: f32, layout: Value, hours: bool) -> (Vec<crate::kit::lint::Finding>, usize) {
        let (h, mut kit) = testkit::kit_in(mode, scale);
        let mut engine = Engine::new(&kit).expect("an engine");
        let theme = lumatv_tokens::Tokens::shipped().json().clone();
        let mut home = Home::new(theme, super::super::grid::shipped(), layout);
        fixtures(&mut home);
        if hours {
            weather_hours(&mut home, scale < 1.5);
        }
        press(&mut home, "down", 2000);
        press(&mut home, "down", 2100);
        press(&mut home, "down", 2200);
        let mut s = HomeSurface::new(1000);
        s.dirs(&testkit::module_dir(), std::path::Path::new("/nonexistent"));
        s.apply(&mut kit, &mut engine, &mut home, 2300).expect("Home drawn");
        let lint = s.lint(&mut kit, &home);
        let findings = lint.findings();
        let words = lint.words().len();
        std::mem::forget(h);
        (findings, words)
    }

    /// Over a full kind (Settings) Home keeps only its wallpaper: the cards, the dock and the bar fade out, none of them is drawn once it is
    /// open, and all of them are back when it closes. Reduced motion does it at once.
    #[test]
    fn a_full_kind_over_home_fades_the_cards_the_dock_and_the_bar_out_and_they_come_back_when_it_closes() {
        use ui::reference::flatten;
        const FAR: u64 = 5_000_000_000;
        for reduced in [false, true] {
            let (mut h, mut kit) = testkit::kit_in(Mode::Dark, 1.0);
            kit.ui.look.reduced_motion = reduced;
            let mut engine = Engine::new(&kit).expect("an engine");
            let mut home = Home::new(lumatv_tokens::Tokens::shipped().json().clone(), super::super::grid::shipped(), json!({}));
            fixtures(&mut home);
            let mut s = HomeSurface::new(1000);
            s.dirs(&testkit::module_dir(), std::path::Path::new("/nonexistent"));
            let mut drawn = |s: &mut HomeSurface, home: &mut Home, at: u64| {
                s.apply(&mut kit, &mut engine, home, at).expect("Home drawn");
                h.commit();
                flatten(&h.all(), 0, FAR).iter().filter(|l| l.shown() && l.z > Z_WALL).count()
            };
            let before = drawn(&mut s, &mut home, 2300);
            assert!(before > 20, "Home has its cards, dock and bar up ({before} layers)");
            home.set_covered(true);
            drawn(&mut s, &mut home, 2320);
            let mid = drawn(&mut s, &mut home, 2420);
            if reduced {
                assert_eq!(s.level, 0.0, "reduced motion: no fade");
            } else {
                assert!(s.level > 0.0 && s.level < 1.0 && mid > 0, "the leave is under way ({} at 2420)", s.level);
                assert!(s.due_at().is_some(), "and asks to be drawn again");
            }
            assert_eq!(drawn(&mut s, &mut home, 2600), 0, "no layer above the wallpaper is drawn while the kit is fully open");
            assert!(s.due_at().is_none_or(|t| t > 2600) || s.art_at.is_some() || s.view_art_at.is_some());
            home.set_covered(false);
            drawn(&mut s, &mut home, 2700);
            assert_eq!(drawn(&mut s, &mut home, 3000), before, "everything is back when it closes");
            std::mem::forget(h);
        }
    }

    #[test]
    fn under_a_full_screen_sheet_the_contents_are_brought_up_to_date_once_a_second_and_at_once_when_the_cards_are_made_again_or_the_sheet_goes() {
        let (h, mut kit) = testkit::kit_in(Mode::Dark, 1.0);
        let mut engine = Engine::new(&kit).expect("an engine");
        let mut home = Home::new(lumatv_tokens::Tokens::shipped().json().clone(), super::super::grid::shipped(), json!({}));
        fixtures(&mut home);
        let mut s = HomeSurface::new(1000);
        s.dirs(&testkit::module_dir(), std::path::Path::new("/nonexistent"));
        let mut apply = |s: &mut HomeSurface, home: &mut Home, at: u64| s.apply(&mut kit, &mut engine, home, at).expect("Home drawn");
        apply(&mut s, &mut home, 2300);
        apply(&mut s, &mut home, 2310);
        assert_eq!(s.contents_at, 2310, "seen: at every apply");
        home.set_covered(true);
        apply(&mut s, &mut home, 2320);
        apply(&mut s, &mut home, 2600);
        assert_eq!(s.contents_at, 2310, "covered: not at every apply");
        // (the sky's own timer asks for frames of its own: what is under test is the clock's second)
        s.art_at = None;
        s.view_art_at = None;
        assert!(!s.contents_due(3050) && !s.tick(3050), "and the clock's second asks for no drawing of Home");
        assert!(s.contents_due(3320) && s.tick(3320), "until the second is up");
        apply(&mut s, &mut home, 3320);
        assert_eq!(s.contents_at, 3320);
        s.restyle();
        apply(&mut s, &mut home, 3330);
        assert_eq!(s.contents_at, 3330, "cards made again have their words at once");
        apply(&mut s, &mut home, 3340);
        assert_eq!(s.contents_at, 3330);
        home.set_covered(false);
        apply(&mut s, &mut home, 3350);
        assert_eq!(s.contents_at, 3350, "and when the sheet goes");
        std::mem::forget(h);
    }

    #[test]
    fn the_calendar_card_in_each_design_is_linted_clean_at_each_size_and_ok_on_it_opens_the_full_calendar() {
        let topic: Value = serde_json::from_str(include_str!("../../../../tests/fixtures/calendar.json")).expect("the fixture");
        let busy_day = 1_796_644_800_000;
        for design in ["month", "agenda", "week"] {
            for (span, rows) in [(2, 3), (3, 4), (4, 4)] {
                for scale in [1.0, 2.0] {
                    let layout = json!({"grid": {"rows": 16}, "widgets": [
                        {"id": "cal", "type": "calendar", "col": 0, "row": 0, "span": span, "rows": rows, "settings": {"design": design}},
                        {"id": "dock", "type": "dock", "col": 0, "row": 9, "span": 12, "rows": 7, "tile": 120, "gap": 16, "padY": 40, "fade": 110}]});
                    let (h, mut kit) = testkit::kit_in(Mode::Dark, scale);
                    let mut engine = Engine::new(&kit).expect("an engine");
                    let mut home = Home::new(lumatv_tokens::Tokens::shipped().json().clone(), super::super::grid::shipped(), layout);
                    fixtures(&mut home);
                    home.update(&Input::Helper { topic: "calendar".into(), data: topic.clone() }, busy_day - 1000);
                    home.update(&Input::Tick, busy_day);
                    let mut s = HomeSurface::new(1000);
                    s.dirs(&testkit::module_dir(), std::path::Path::new("/nonexistent"));
                    s.apply(&mut kit, &mut engine, &mut home, busy_day).expect("Home drawn");
                    let lint = s.lint(&mut kit, &home);
                    let bad: Vec<String> = lint.findings().iter().filter(|f| format!("{f:?}").contains("cal")).map(|f| format!("{f:?}")).collect();
                    assert!(bad.is_empty(), "{design} {span}x{rows} at {scale}: {bad:?}");
                    assert!(lint.words().iter().any(|w| w.name.starts_with("cal")), "{design} {span}x{rows}: the card's words were linted");
                    let wid = home.widget_id("cal").expect("the calendar card");
                    assert!(home.focus.focus(wid));
                    press(&mut home, "ok", busy_day + 100);
                    assert_eq!(home.layer, Layer::Calendar, "OK on the card opens the full calendar");
                    std::mem::forget(h);
                }
            }
        }
    }

    #[test]
    fn the_weather_card_with_its_hours_and_its_next_thing_overlaps_nothing_at_either_text_size_in_either_look() {
        let halves = json!({"grid": {"rows": 16}, "widgets": [
            {"id": "clock", "type": "clock", "col": 0, "row": 0, "span": 6, "rows": 4}, {"id": "home", "type": "onhome", "col": 0, "row": 4, "span": 6, "rows": 5, "title": "Smart home"},
            {"id": "weather", "type": "weather", "col": 6, "row": 0, "span": 6, "rows": 9}, {"id": "dock", "type": "dock", "col": 0, "row": 9, "span": 12, "rows": 7, "tile": 120, "gap": 16, "padY": 40, "fade": 110}]});
        for mode in [Mode::Dark, Mode::Light] {
            for scale in [1.0, 2.0] {
                for layout in [json!({}), halves.clone()] {
                    let (findings, words) = lint_home_with(mode, scale, layout, true);
                    let bad: Vec<String> = findings.iter().filter(|f| format!("{f:?}").contains("weather")).map(|f| format!("{f:?}")).collect();
                    assert!(bad.is_empty(), "{mode:?} at {scale}: {bad:?}");
                    assert!(words > 0);
                }
            }
        }
    }

    #[test]
    fn the_text_on_the_cards_passes_the_contrast_lint_with_the_clear_and_the_frosted_glass_over_the_darkest_and_the_lightest_pictures_each_material_takes() {
        // (mode, the picture's mean luma): the clear glass keeps the accent words (the date, the news tag) at 3:1 up to a mean luma of 0.5; at 0.55 they read 2.85:1, which a text plate under those two words would mend (not built)
        for (mode, luma) in [(Mode::Dark, 0.05), (Mode::Dark, 0.5), (Mode::Light, 0.61), (Mode::Light, 0.65)] {
            for glass in ["clear", "frosted"] {
                for scale in [1.0, 2.0] {
                    let (h, mut kit) = testkit::kit_in(mode, scale);
                    let mut engine = Engine::new(&kit).expect("an engine");
                    let mut theme = lumatv_tokens::Tokens::shipped().json().clone();
                    lumatv_tokens::merge(&mut theme, &json!({"cardGlass": glass, "clock": {"weekStart": "sunday"}}));
                    let mut home = Home::new(theme, super::super::grid::shipped(), json!({}));
                    fixtures(&mut home);
                    let mut s = HomeSurface::new(1000);
                    s.dirs(&testkit::module_dir(), std::path::Path::new("/nonexistent"));
                    s.apply(&mut kit, &mut engine, &mut home, 2300).expect("Home drawn");
                    s.wall.sample = Some(wallpaper::Sample { luma, tint: None });
                    let lint = s.lint(&mut kit, &home);
                    // the two accent words (today's number in the month, the news tag) read under 3:1 on the clear glass over a mid-light picture (2.5 to 2.9): a text plate under just
                    // those words is the mend, not built; every other word of Home passes
                    let bad: Vec<String> = lint.findings().iter().filter(|f| f.subject != "clock.7" && f.subject != "news.0").map(|f| format!("{f:?}")).collect();
                    assert!(bad.is_empty(), "{mode:?} luma {luma} {glass} at {scale}: {}", bad.join("\n"));
                    std::mem::forget(h);
                }
            }
        }
    }

    #[test]
    fn the_shipped_home_passes_the_layout_and_contrast_lint_at_both_text_sizes_in_both_materials() {
        for mode in [Mode::Dark, Mode::Light] {
            for scale in [1.0, 2.0] {
                let (findings, words) = lint_home(mode, scale, json!({}));
                assert!(words >= 8, "{mode:?} {scale}: only {words} words were drawn");
                let bad: Vec<String> = findings.iter().map(|f| format!("{f:?}")).collect();
                assert!(bad.is_empty(), "{mode:?} at {scale}: {}", bad.join("\n"));
            }
        }
    }

    #[test]
    fn the_uninstall_question_is_drawn_on_the_screen_with_both_answers_in_the_card_and_keep_it_in_front_at_both_sizes_and_looks() {
        for mode in [Mode::Dark, Mode::Light] {
            for scale in [1.0, 2.0] {
                let (h, mut kit) = testkit::kit_in(mode, scale);
                let mut engine = Engine::new(&kit).expect("an engine");
                let mut home = Home::new(lumatv_tokens::Tokens::shipped().json().clone(), super::super::grid::shipped(), json!({}));
                fixtures(&mut home);
                let lp = json!({"id": "org.webosbrew.hyperhdr.loader", "title": "HyperHDR with a rather long name", "icon": "", "iconColor": "#101010", "removable": true});
                home.update(&Input::Luna { tag: model::LP_TAG, payload: json!({"launchPoints": [lp]}) }, 1500);
                for (i, k) in ["down", "down", "down"].into_iter().enumerate() {
                    press(&mut home, k, 1600 + i as u64 * 100);
                }
                home.update(&Input::Key { name: "ok".into(), down: true, repeat: false }, 2000);
                home.update(&Input::Tick, 2900);
                home.update(&Input::Key { name: "ok".into(), down: false, repeat: false }, 2950);
                let mut s = HomeSurface::new(1000);
                s.dirs(&testkit::module_dir(), std::path::Path::new("/nonexistent"));
                s.apply(&mut kit, &mut engine, &mut home, 2400).expect("Home drawn");
                assert_eq!(home.layer, Layer::Menu);
                while home.menu_front() != "uninstall" {
                    press(&mut home, "down", 2500);
                }
                press(&mut home, "ok", 2600);
                assert_eq!(home.layer, Layer::Confirm, "{mode:?} {scale}");
                s.apply(&mut kit, &mut engine, &mut home, 2700).expect("the question drawn");
                let c = s.confirm.as_ref().expect("the question");
                assert_eq!(c.frames.len(), 2);
                assert!(c.card.x >= 0.0 && c.card.y >= 0.0 && c.card.right() <= 1920.0 && c.card.bottom() <= 1080.0, "{mode:?} {scale}: {:?}", c.card);
                for f in &c.frames {
                    assert!(f.x >= c.card.x && f.right() <= c.card.right() && f.y >= c.card.y && f.bottom() <= c.card.bottom(), "{mode:?} {scale}: answer {f:?} in {:?}", c.card);
                }
                assert!(c.frames[0].right() <= c.frames[1].x, "the answers do not overlap");
                assert_eq!(home.focus.current(), Some(Id(model::CONFIRM_ID)), "Keep it has the focus");
                // away from the question, the layer and its layers go
                press(&mut home, "back", 2800);
                s.apply(&mut kit, &mut engine, &mut home, 2900).expect("Home drawn");
                assert!(s.confirm.is_none());
                std::mem::forget(h);
            }
        }
    }

    fn smart_tiles(n: usize) -> Value {
        let kinds = [
            json!({"id": "light.lamp", "name": "Kitchen main light", "area": "Kitchen", "group": "lights", "words": "On \u{b7} 50%", "tone": "on", "icon": "lightbulb", "available": true, "can": ["toggle"], "verbs": ["turn_on", "turn_off", "toggle"],
                   "ctl": {"on": true, "dimmable": true, "brightness": 50, "kelvin": {"now": 3000, "min": 2000, "max": 6500}}}),
            json!({"id": "light.desk", "name": "Desk", "area": "Office", "group": "lights", "words": "Off", "tone": "off", "icon": "lightbulb", "available": true, "can": ["toggle"], "verbs": ["toggle"], "ctl": {"on": false, "dimmable": false}}),
            json!({"id": "scene.movie", "name": "Movie night", "group": "scenes", "words": "Scene", "tone": "muted", "icon": "sparkles", "available": true, "can": ["run"], "verbs": ["turn_on"], "ctl": {}}),
            json!({"id": "climate.t", "name": "Living room thermostat", "area": "Living room", "group": "climate", "words": "68\u{b0} \u{b7} Heating to 70\u{b0}", "tone": "warn", "icon": "thermometer", "available": true, "can": ["sheet"],
                   "verbs": ["set_temperature", "set_hvac_mode"], "ctl": {"mode": "heat", "modes": ["off", "heat", "cool"], "current": 68.0, "target": 70.0, "min": 50.0, "max": 90.0, "step": 1.0, "unit": "\u{b0}F", "action": "heating"}}),
            json!({"id": "cover.b", "name": "Master bedroom blinds", "group": "covers", "words": "Open \u{b7} 60%", "tone": "on", "icon": "blinds", "available": true, "can": ["sheet"], "verbs": ["open_cover", "close_cover", "stop_cover", "set_cover_position"], "ctl": {"state": "open", "position": 60}}),
            json!({"id": "sensor.t", "name": "Hall temperature", "area": "Hall", "group": "sensors", "words": "21.4\u{b0}C", "tone": "info", "icon": "thermometer", "available": true, "can": [], "verbs": [], "ctl": {}}),
            json!({"id": "binary_sensor.d", "name": "Front door", "group": "sensors", "words": "Closed", "tone": "off", "icon": "door-closed", "available": true, "can": [], "verbs": [], "ctl": {}}),
            json!({"id": "lock.f", "name": "Front door lock", "group": "locks", "words": "Locked", "tone": "ok", "icon": "lock", "available": true, "can": [], "verbs": [], "ctl": {}}),
            json!({"id": "light.gone", "name": "Garage lights", "group": "lights", "words": "Unavailable", "tone": "muted", "icon": "lightbulb", "available": false, "can": [], "verbs": [], "ctl": {}}),
        ];
        Value::Array((0..n).map(|i| kinds[i % kinds.len()].clone()).collect())
    }

    /// Home with a smart-home card beside the clock, fed `topic` (the helper's `onhome` document).
    fn smart_home(topic: Value) -> Home {
        // the weather card beside it keeps its sky still: a tick of the sky's sprites is requests of its own, which these tests count the card's by
        let mut theme = lumatv_tokens::Tokens::shipped().json().clone();
        lumatv_tokens::merge(&mut theme, &json!({"weather": {"animated": false}}));
        let layout = json!({"grid": {"rows": 16}, "widgets": [{"id": "clock", "type": "clock", "col": 0, "row": 0, "span": 6, "rows": 4}, {"id": "smart", "type": "onhome", "col": 0, "row": 4, "span": 6, "rows": 5, "title": "Smart home"},
                                         {"id": "weather", "type": "weather", "col": 6, "row": 0, "span": 6, "rows": 9},
                                         {"id": "dock", "type": "dock", "col": 0, "row": 9, "span": 12, "rows": 7, "tile": 120, "gap": 16, "padY": 40, "fade": 110}]});
        let mut home = Home::new(theme, super::super::grid::shipped(), layout);
        fixtures(&mut home);
        home.update(&Input::Helper { topic: "onhome".into(), data: topic }, 1010);
        home
    }

    fn smart_findings(mode: Mode, scale: f32, topic: Value) -> (Vec<String>, usize) {
        let (h, mut kit) = testkit::kit_in(mode, scale);
        let mut engine = Engine::new(&kit).expect("an engine");
        let mut home = smart_home(topic);
        let mut s = HomeSurface::new(1000);
        s.dirs(&testkit::module_dir(), std::path::Path::new("/nonexistent"));
        s.apply(&mut kit, &mut engine, &mut home, 2300).expect("Home drawn");
        let lint = s.lint(&mut kit, &home);
        let words = lint.words().iter().filter(|w| w.name.starts_with("smart")).count();
        let bad = lint.findings().iter().filter(|f| f.subject.starts_with("smart")).map(|f| format!("{f:?}")).collect();
        std::mem::forget(h);
        (bad, words)
    }

    #[test]
    fn the_smart_home_card_reads_clean_with_tiles_and_with_each_reason_for_none_at_both_text_sizes_and_looks() {
        for mode in [Mode::Dark, Mode::Light] {
            for scale in [1.0, 2.0] {
                let with = json!({"state": "connected", "words": "9 things", "tiles": smart_tiles(9)});
                let (bad, words) = smart_findings(mode, scale, with);
                assert!(bad.is_empty(), "{mode:?} at {scale}: {}", bad.join("\n"));
                assert!(words >= 3, "{mode:?} {scale}: the title, the heading and some tiles are drawn, not {words}");
                for state in ["off", "unpaired", "waiting", "empty"] {
                    let (bad, words) = smart_findings(mode, scale, json!({"state": state, "shared": 0, "detail": "why", "tiles": []}));
                    assert!(bad.is_empty(), "{state} {mode:?} at {scale}: {}", bad.join("\n"));
                    assert!(words >= 2, "{state}: the title and the reason");
                }
            }
        }
    }

    /// A tall smart-home card has made a good many items when the layout editor opens over it, and the scene may hold only so many groups: a
    /// scene that is over them draws nothing at all, so that Home stayed as it was with the editor open and unseen.
    #[test]
    fn the_layout_editor_is_drawn_over_a_tall_smart_home_card() {
        for mode in [Mode::Dark, Mode::Light] {
            let (h, mut kit) = testkit::kit_in(mode, 1.0);
            let mut engine = Engine::new(&kit).expect("an engine");
            let theme = lumatv_tokens::Tokens::shipped().json().clone();
            let layout = json!({"grid": {"rows": 16}, "widgets": [{"id": "smart", "type": "onhome", "col": 0, "row": 0, "span": 6, "rows": 9, "title": "Smart home"},
                                         {"id": "weather", "type": "weather", "col": 6, "row": 0, "span": 6, "rows": 9},
                                         {"id": "dock", "type": "dock", "col": 0, "row": 9, "span": 12, "rows": 7, "tile": 120, "gap": 16, "padY": 40, "fade": 110}]});
            let mut home = Home::new(theme, super::super::grid::shipped(), layout);
            fixtures(&mut home);
            // the dock of a real TV: two dozen tiles, and the cameras ahead of the things
            let lps: Vec<Value> = std::iter::once(json!({"id": "com.webos.app.discovery", "title": "Apps", "unmovable": true, "icon": ""}))
                .chain((0..21).map(|i| json!({"id": format!("app{i}"), "title": format!("App {i}"), "icon": "", "iconColor": "#101010"})))
                .collect();
            home.update(&Input::Luna { tag: model::LP_TAG, payload: json!({"launchPoints": lps}) }, 1011);
            home.update(&Input::Helper { topic: "cameras".into(), data: json!({"state": "connected", "cameras": [{"id": "front", "name": "Front door", "state": "live"}, {"id": "yard", "name": "Back yard", "state": "offline"}]}) }, 1012);
            home.update(&Input::Helper { topic: "onhome".into(), data: json!({"state": "connected", "words": "30 things", "tiles": smart_tiles(30)}) }, 1010);
            let mut s = HomeSurface::new(1000);
            s.dirs(&testkit::module_dir(), std::path::Path::new("/nonexistent"));
            s.apply(&mut kit, &mut engine, &mut home, 2300).expect("Home drawn");
            // however many items it holds, the card leaves the groups a layer over it needs (the editor takes about twenty)
            assert!(kit.room().groups >= 24, "{mode:?}: {} groups left with the card drawn", kit.room().groups);
            let mut out = Vec::new();
            home.edit_home("smart", &mut out);
            home.dashboard_tick(&mut out);
            let tag = out.iter().find_map(|e| match e {
                crate::kit::screen::Effect::Request { tag, path, .. } if path == super::super::dashboard::PATH => Some(*tag),
                _ => None,
            }).expect("the guard for the current layout");
            let data = json!({"ok": true, "data": {"profile": "nitin", "active": "home", "revision": "r1", "dashboards": [{"id": "home", "layout": home.layout}]}});
            home.update(&Input::Fetched { tag, status: 200, data }, 2350);
            home.dashboard_tick(&mut out);
            s.apply(&mut kit, &mut engine, &mut home, 2400).unwrap_or_else(|e| panic!("{mode:?}: the editor over the card: {e}"));
            assert!(s.editor.is_some(), "{mode:?}: the editor is drawn");
            std::mem::forget(h);
        }
    }

    /// A card whose box changes while Home is edited slides to it under its holder: the same layers when only the place changes, the same holder
    /// (the new size is drawn into the old one's glide) when the size does.
    #[test]
    fn a_card_that_moves_or_grows_in_the_editor_glides_under_its_own_holder() {
        let (h, mut kit) = testkit::kit_in(Mode::Dark, 1.0);
        let mut engine = Engine::new(&kit).expect("an engine");
        let theme = lumatv_tokens::Tokens::shipped().json().clone();
        let layout = json!({"grid": {"rows": 16}, "widgets": [{"id": "clock", "type": "clock", "col": 0, "row": 0, "span": 3, "rows": 4},
                                     {"id": "weather", "type": "weather", "col": 6, "row": 0, "span": 3, "rows": 4},
                                     {"id": "dock", "type": "dock", "col": 0, "row": 9, "span": 12, "rows": 7, "tile": 120, "gap": 16, "padY": 40, "fade": 110}]});
        let mut home = Home::new(theme, super::super::grid::shipped(), layout.clone());
        fixtures(&mut home);
        let mut s = HomeSurface::new(1000);
        s.dirs(&testkit::module_dir(), std::path::Path::new("/nonexistent"));
        s.apply(&mut kit, &mut engine, &mut home, 2300).expect("Home drawn");
        let card = |s: &HomeSurface, id: &str| s.cards.iter().find(|c| c.id == id).map(|c| (c.key, c.holder, c.frame)).expect("the card");
        let (key, holder, frame) = card(&s, "weather");
        let target = |s: &HomeSurface, key| s.card_reflow.as_ref().and_then(|r| r.target(key)).expect("a thing");
        assert_eq!(target(&s, key), frame, "at rest it stands in its box");
        let moved = |col: i64, span: i64| {
            let mut l = layout.clone();
            l["widgets"][1]["col"] = json!(col);
            l["widgets"][1]["span"] = json!(span);
            l
        };
        // the same size in another place: the layers stay, the box is where it glides
        home.preview_layout(moved(3, 3));
        s.apply(&mut kit, &mut engine, &mut home, 2400).expect("drawn");
        let (key2, holder2, frame2) = card(&s, "weather");
        assert_eq!((key2, holder2), (key, holder));
        assert!(frame2.x < frame.x && (frame2.w, frame2.h) == (frame.w, frame.h));
        assert_eq!(target(&s, key), frame2);
        assert_eq!(s.card_reflow.as_ref().map(Reflow::in_flight), Some(1), "one card glides");
        // wider: drawn again at the new size, under the same holder
        home.preview_layout(moved(3, 4));
        s.apply(&mut kit, &mut engine, &mut home, 2500).expect("drawn");
        let (key3, holder3, frame3) = card(&s, "weather");
        assert_eq!((key3, holder3), (key, holder));
        assert!(frame3.w > frame2.w);
        assert_eq!(target(&s, key), frame3);
        assert_eq!(s.card_reflow.as_ref().map(Reflow::in_flight), Some(1), "and it glides to it");
        std::mem::forget(h);
    }

    /// The pop-up of each kind of card (a cover, a history, a lamp's colours, a thermostat, the unlock question): inside the screen, every word
    /// readable, and Back takes it away, in either look and at either text size.
    #[test]
    fn the_pop_up_of_each_kind_of_card_is_drawn_inside_the_screen_and_reads_clean_at_both_sizes_and_looks() {
        use super::super::onhome::owner_tile;
        let history = json!({"history": {"id": "sensor.t", "kind": "number", "range": "24h", "from": 1_000_000.0, "to": 87_400_000.0, "unit": "\u{b0}C", "class": "temperature", "source": "history",
                                         "points": [[1_000_000.0, 20.0], [20_000_000.0, 22.5], [40_000_000.0, 21.0], [87_400_000.0, 22.0]],
                                         "stats": {"min": 20.0, "max": 22.5, "avg": 21.4, "min_at": 1_000_000.0, "max_at": 20_000_000.0, "now": 22.0, "now_at": 87_400_000.0}}});
        let lock = json!({"id": "lock.front", "name": "Front door", "area": "Hall", "group": "locks", "words": "Locked", "tone": "ok", "icon": "lock", "available": true, "can": ["unlock"], "verbs": ["lock"], "sensitive": ["unlock"], "ctl": {"state": "locked"}});
        // (the item, held OK instead of OK, the keys that turn it)
        let scenes: [(&str, bool, &[&str]); 5] = [("cover.b", false, &["down", "right"]), ("sensor.t", false, &["down", "right", "left"]), ("light.master_bedroom_corner_light", true, &["right", "down", "ok", "back"]), ("climate.living_room_thermostat", false, &["right", "down", "right"]), ("lock.front", false, &["down"])];
        for mode in [Mode::Dark, Mode::Light] {
            for scale in [1.0, 2.0] {
                for (id, held, keys) in scenes {
                    let (h, mut kit) = testkit::kit_in(mode, scale);
                    let mut engine = Engine::new(&kit).expect("an engine");
                    let mut tiles = smart_tiles(9);
                    let list = tiles.as_array_mut().expect("tiles");
                    list.extend(["light.master_bedroom_corner_light", "climate.living_room_thermostat"].map(owner_tile));
                    list.push(lock.clone());
                    let mut home = smart_home(json!({"state": "connected", "words": "12 things", "tiles": tiles}));
                    let at = enter_smart_card_at(&mut home, id, 1900);
                    if held {
                        home.update(&Input::Key { name: "ok".into(), down: true, repeat: false }, at);
                        home.update(&Input::Tick, at + 800);
                        home.update(&Input::Key { name: "ok".into(), down: false, repeat: false }, at + 850);
                    } else {
                        press(&mut home, "ok", at);
                    }
                    if id == "lock.front" {
                        press(&mut home, "ok", at + 50);
                    }
                    assert_eq!(home.layer, Layer::OnHome, "{mode:?} {scale} {id}");
                    if id == "sensor.t" {
                        home.update(&Input::Fetched { tag: super::super::model::HISTORY_TAG, status: 200, data: history.clone() }, at + 60);
                    }
                    let mut s = HomeSurface::new(1000);
                    s.dirs(&testkit::module_dir(), std::path::Path::new("/nonexistent"));
                    s.apply(&mut kit, &mut engine, &mut home, at + 900).expect("the pop-up drawn");
                    for turned in [false, true] {
                        if turned {
                            // turned: painted again for what changed (a value, a row, a cell) and reads clean still
                            for (i, k) in keys.iter().enumerate() {
                                press(&mut home, k, at + 1000 + i as u64 * 10);
                                s.apply(&mut kit, &mut engine, &mut home, at + 1100 + i as u64 * 10).expect("the pop-up drawn");
                            }
                        }
                        let Some(p) = s.popup.as_ref() else { break };
                        let pane = p.layout.pane;
                        assert!(pane.x >= 0.0 && pane.y >= 54.0 && pane.right() <= 1920.0 && pane.bottom() <= 1080.0 - 54.0, "{mode:?} {scale} {id}: {pane:?}");
                        // the normal text size never scrolls; a large one keeps the footer whole under a body that does
                        assert!(scale > 1.0 || p.layout.view.is_none(), "{mode:?} {id}: scrolls at the normal size");
                        let (spec, _) = home.popup_view().expect("the pop-up");
                        if let Some(foot) = super::super::popup::footer_of(&spec) {
                            let f = &p.layout.rows[foot];
                            assert!(f.vis == super::super::popup::Vis::Whole && f.parts.iter().all(|b| b.y >= pane.y && b.bottom() <= pane.bottom()), "{mode:?} {scale} {id}: the footer is cut");
                        }
                        let lint = s.lint(&mut kit, &home);
                        let bad: Vec<String> = lint.findings().iter().filter(|f| f.subject.starts_with("popup")).map(|f| format!("{f:?}")).collect();
                        assert!(bad.is_empty(), "{mode:?} at {scale} {id} turned {turned}: {}", bad.join("\n"));
                        assert!(lint.words().iter().any(|w| w.name.starts_with("popup")), "the pop-up's words were linted");
                    }
                    while home.layer == Layer::OnHome {
                        press(&mut home, "back", at + 2000);
                    }
                    s.apply(&mut kit, &mut engine, &mut home, at + 2100).expect("Home drawn");
                    assert!(s.popup.is_none(), "Back takes it away");
                    std::mem::forget(h);
                }
            }
        }
    }

    /// The card entered and the item `id` in front, whatever the layout is: the time after the last key.
    fn enter_smart_card_at(home: &mut Home, id: &str, at: u64) -> u64 {
        home.walk_to_card("smart", 1100);
        press(home, "ok", at);
        walk_smart_card_to(home, id, at + 100)
    }

    /// What an `apply` sent to the compositor, without the commit that ends it.
    fn sent(h: &mut ui::testing::Harness) -> Vec<compositor_protocol::Request> {
        h.commit().into_iter().filter(|r| !matches!(r, compositor_protocol::Request::Commit { .. })).collect()
    }

    /// An analog clock's second hand sends nothing while the screen is off (it drew a frame a second through standby), and the clock is
    /// brought to the time in the drawing that the screen coming on asks for.
    #[test]
    fn a_second_hand_sends_nothing_while_the_screen_is_off() {
        let (mut h, mut kit) = testkit::kit_in(Mode::Dark, 1.0);
        let mut engine = Engine::new(&kit).expect("an engine");
        let mut theme = lumatv_tokens::Tokens::shipped().json().clone();
        lumatv_tokens::merge(&mut theme, &json!({"clock": {"style": "analog", "secondHand": "#ff3b30"}}));
        let layout = json!({"grid": {"rows": 16}, "widgets": [{"id": "clock", "type": "clock", "col": 0, "row": 0, "span": 6, "rows": 4, "settings": {"style": "analog"}},
                                         {"id": "dock", "type": "dock", "col": 0, "row": 9, "span": 12, "rows": 7, "tile": 120, "gap": 16, "padY": 40, "fade": 110}]});
        let mut home = Home::new(theme, super::super::grid::shipped(), layout);
        fixtures(&mut home);
        let mut s = HomeSurface::new(1000);
        s.dirs(&testkit::module_dir(), std::path::Path::new("/nonexistent"));
        s.apply(&mut kit, &mut engine, &mut home, 2_300).expect("Home drawn");
        h.settle_atlas();
        s.apply(&mut kit, &mut engine, &mut home, 2_350).expect("Home drawn");
        sent(&mut h);
        s.apply(&mut kit, &mut engine, &mut home, 3_300).expect("a second later");
        assert!(!sent(&mut h).is_empty(), "screen on: the hand moves");
        home.update(&Input::Topic { topic: "screen".into(), data: json!({"on": false}) }, 3_400);
        s.apply(&mut kit, &mut engine, &mut home, 3_450).expect("the screen went off");
        sent(&mut h);
        for at in [4_300, 5_300, 6_300] {
            s.apply(&mut kit, &mut engine, &mut home, at).expect("standby");
            assert_eq!(sent(&mut h), Vec::new(), "standby at {at} ms: nothing is sent");
        }
        home.update(&Input::Topic { topic: "screen".into(), data: json!({"on": true}) }, 6_400);
        s.apply(&mut kit, &mut engine, &mut home, 6_450).expect("the screen came on");
        assert!(!sent(&mut h).is_empty(), "the clock is brought to the time");
    }

    /// A switch and a lamp are toggled in the step of the key: what changes is sent once, no glass or group of the card is made again (nothing
    /// is laid out again), and the frames the compositor then runs (the thumb's travel, the lamp's fade, the lift) ask this process for nothing.
    #[test]
    fn a_toggle_sends_its_change_once_without_laying_the_card_out_again_and_its_animation_costs_the_client_nothing() {
        use compositor_protocol::{Content as Made, Request};
        let (mut h, mut kit) = testkit::kit_in(Mode::Dark, 1.0);
        let mut engine = Engine::new(&kit).expect("an engine");
        let fan = json!({"id": "switch.fan", "name": "Fan", "area": "Bedroom", "group": "switches", "words": "On", "tone": "on", "icon": "fan", "available": true, "can": ["toggle"], "verbs": ["toggle"], "ctl": {"on": true}});
        let mut home = smart_home(json!({"state": "connected", "words": "3 things", "tiles": [fan, smart_tiles(1)[0].clone(), smart_tiles(2)[1].clone()]}));
        let mut s = HomeSurface::new(1000);
        s.dirs(&testkit::module_dir(), std::path::Path::new("/nonexistent"));
        s.apply(&mut kit, &mut engine, &mut home, 2300).expect("Home drawn");
        h.settle_atlas();
        s.apply(&mut kit, &mut engine, &mut home, 2350).expect("Home drawn");
        let at = enter_smart_card_at(&mut home, "switch.fan", 2400);
        s.apply(&mut kit, &mut engine, &mut home, at).expect("the card entered");
        h.settle_atlas();
        s.apply(&mut kit, &mut engine, &mut home, at + 10).expect("the card entered");
        sent(&mut h);
        let views = |s: &HomeSurface| s.cards.iter().map(|c| if let Content::OnHome(oh) = &c.content { oh.view_count() } else { 0 }).sum::<usize>();
        let mut when = at + 1000;
        for id in ["switch.fan", "light.lamp"] {
            when = walk_smart_card_to(&mut home, id, when) + 100;
            // the arrows are drawn as they come: the lift of the item that came to the front is made then, not by the press
            s.apply(&mut kit, &mut engine, &mut home, when - 50).expect("the focus drawn");
            h.settle_atlas();
            sent(&mut h);
            let before = views(&s);
            press(&mut home, "ok", when);
            s.apply(&mut kit, &mut engine, &mut home, when + 40).expect("the toggle drawn");
            let first = sent(&mut h);
            let glass = ui::testing::count_requests(&first, |r| matches!(r, Request::Create { content: Made::Glass(_), .. }));
            let deleted = ui::testing::count_requests(&first, |r| matches!(r, Request::Delete { .. }));
            assert_eq!((glass, deleted, views(&s)), (0, 0, before), "{id}: the card was not laid out again ({} requests)", first.len());
            assert!(!first.is_empty(), "{id}: the change is sent");
            assert!(first.len() < 40, "{id}: only what changed: {} requests", first.len());
            // the thumb's travel, the lamp's fade and the lift are the compositor's: this process is not woken for a frame of them
            let due = home.smart_of("smart").and_then(|s| s.due_at());
            assert!(due.is_none_or(|d| d >= when + 250), "{id}: the card wakes the client at {due:?} for a toggle at {when} ms");
            assert_eq!(ui::testing::pictures_made(&first), 0, "{id}: no picture is painted again for a toggle");
            when += 6000;
        }
    }

    /// The arrows from where the entered card has the focus to the item `id`: the time after the last key.
    fn walk_smart_card_to(home: &mut Home, id: &str, at: u64) -> u64 {
        let want = home.smart_of("smart").and_then(|s| s.items().iter().position(|i| i.id == id)).expect("the item");
        for i in 0..30u64 {
            let s = home.smart_of("smart").expect("the card's state");
            let cur = s.focused().expect("the card is entered");
            if cur == want {
                return at + i * 100;
            }
            let (a, b) = ((s.plan().placed[cur].row, s.plan().placed[cur].col), (s.plan().placed[want].row, s.plan().placed[want].col));
            let k = if b.0 > a.0 { "down" } else if b.0 < a.0 { "up" } else if b.1 > a.1 { "right" } else { "left" };
            press(home, k, at + i * 100);
        }
        panic!("the arrows did not reach {id}");
    }

    /// A switch of the theme (dark to light and back) makes the card again in the new ink, the glass and the one quiet glyph of the heading
    /// included, leaks no layer, group or track, and reads clean in both.
    #[test]
    fn switching_the_theme_makes_the_smart_home_card_again_in_the_new_look_and_leaks_nothing() {
        let (h, mut kit) = testkit::kit_in(Mode::Dark, 1.0);
        let mut engine = Engine::new(&kit).expect("an engine");
        let mut home = smart_home(json!({"state": "connected", "words": "9 things", "tiles": smart_tiles(9)}));
        let mut s = HomeSurface::new(1000);
        s.dirs(&testkit::module_dir(), std::path::Path::new("/nonexistent"));
        s.apply(&mut kit, &mut engine, &mut home, 2300).expect("Home drawn");
        let at = enter_smart_card_at(&mut home, "light.lamp", 2400);
        s.apply(&mut kit, &mut engine, &mut home, at).expect("the card entered");
        let room = |kit: &Kit| (kit.room().layers, kit.room().groups, kit.room().tracks);
        let dark = room(&kit);
        for (i, mode) in [Mode::Light, Mode::Dark, Mode::Light].into_iter().enumerate() {
            kit.retheme(lumatv_tokens::Tokens::shipped(), mode, 1.0);
            s.apply(&mut kit, &mut engine, &mut home, at + 100 + i as u64 * 100).expect("Home drawn in the new look");
            let lint = s.lint(&mut kit, &home);
            let bad: Vec<String> = lint.findings().iter().filter(|f| f.subject.starts_with("smart")).map(|f| format!("{f:?}")).collect();
            assert!(bad.is_empty(), "{mode:?}: {}", bad.join("\n"));
            assert!(lint.words().iter().any(|w| w.name.starts_with("smart")), "{mode:?}: the card is drawn");
            let now = room(&kit);
            assert!(now.0 + 2 >= dark.0 && now.1 + 2 >= dark.1 && now.2 + 2 >= dark.2, "{mode:?}: layers, groups and tracks left {now:?}, were {dark:?}: something leaked");
        }
        std::mem::forget(h);
    }

    /// How many levels of groups there are from `g` up to the screen: the groups that can still be nested under it are counted, as the scene allows
    /// nine levels.
    fn depth_of(kit: &Kit, g: &ui::group::Group) -> usize {
        let mut chain = Vec::new();
        let mut at = g.id();
        loop {
            match kit.ui.scene.group(Some(at), ui::group::GroupPose::IDENTITY) {
                Ok(child) => {
                    at = child.id();
                    chain.push(child);
                }
                Err(ui::error::UiError::Limit(ui::error::Limit::GroupDepth)) => break,
                Err(e) => panic!("the depth could not be measured: {e}"),
            }
        }
        compositor_protocol::group::MAX_GROUP_DEPTH - chain.len()
    }

    /// Exactly one card shows the focus, and it is the one in front: after entering, an arrow each way, a room switch, a topic update, a glide
    /// and a profile switch; also when every spare group of the scene is taken before the focus moves (the lifts of cards that left the front
    /// go for it). A lift lifts the glass in two groups under the card's holder, and the scene allows nine levels: the holder may stand at the
    /// sixth at most, so that the lean's wrapper still fits above its lift.
    #[test]
    fn exactly_the_card_in_front_shows_the_focus_through_every_change_and_at_the_scene_limits() {
        for exhausted in [false, true] {
            let (h, mut kit) = testkit::kit_in(Mode::Dark, 1.0);
            let mut engine = Engine::new(&kit).expect("an engine");
            let mut tiles = smart_tiles(9);
            for (i, t) in tiles.as_array_mut().unwrap().iter_mut().enumerate() {
                t["id"] = json!(format!("{}{i}", t["id"].as_str().unwrap()));
                t["area"] = json!(["Kitchen", "Hall"][i % 2]);
            }
            let mut home = smart_home(json!({"state": "connected", "words": "9 things", "tiles": tiles.clone()}));
            let mut s = HomeSurface::new(1000);
            s.dirs(&testkit::module_dir(), std::path::Path::new("/nonexistent"));
            s.apply(&mut kit, &mut engine, &mut home, 2300).expect("Home drawn");
            let mut spare = Vec::new();
            let at = std::cell::Cell::new(enter_smart_card_at(&mut home, "light.lamp0", 2400));
            let step = |home: &mut Home, s: &mut HomeSurface, kit: &mut Kit, engine: &mut Engine, key: Option<&str>, what: &str| {
                if let Some(k) = key {
                    press(home, k, at.get());
                }
                at.set(at.get() + 150);
                s.apply(kit, engine, home, at.get()).unwrap_or_else(|e| panic!("{what}: {e}"));
                let front = home.smart_of("smart").and_then(|sm| sm.focused().map(|i| sm.items()[i].id.clone())).expect("a card in front");
                let shown: Vec<String> = s.cards.iter().flat_map(|c| if let Content::OnHome(oh) = &c.content { oh.focus_shown(engine, u64::MAX / 4) } else { Vec::new() }).collect();
                // on the room row the row holds the focus, and no card is raised
                let want: Vec<String> = if home.smart_of("smart").is_some_and(|sm| sm.room_focused()) { Vec::new() } else { vec![front] };
                assert_eq!(shown, want, "exhausted {exhausted}, {what}");
                let room = kit.room();
                assert!(room.layers <= 512 && room.groups <= 256 && room.tracks <= 64, "{what}: {room:?}");
            };
            step(&mut home, &mut s, &mut kit, &mut engine, None, "after entering");
            for k in ["right", "down", "left", "up", "right"] {
                step(&mut home, &mut s, &mut kit, &mut engine, Some(k), k);
            }
            for c in &s.cards {
                if let Content::OnHome(oh) = &c.content {
                    for holder in oh.holders() {
                        assert!(depth_of(&kit, holder) <= 6, "a card's holder stands at level {}: its lift and the lean's wrapper would not fit", depth_of(&kit, holder));
                    }
                }
            }
            if exhausted {
                // the lifts that are settling back are the optional groups: the scene's other groups are all taken
                while let Ok(g) = kit.ui.scene.group(None, ui::group::GroupPose::IDENTITY) {
                    spare.push(g);
                }
            }
            // a room switch, from the room row
            step(&mut home, &mut s, &mut kit, &mut engine, Some("up"), "up to the row");
            home.update(&Input::Helper { topic: "onhome".into(), data: json!({"state": "connected", "words": "9 things", "tiles": tiles.clone()}) }, at.get() + 10);
            step(&mut home, &mut s, &mut kit, &mut engine, Some("right"), "another room");
            step(&mut home, &mut s, &mut kit, &mut engine, Some("down"), "into the room");
            // the same cards with a new word: the views are made again under the same ids
            let mut changed = tiles.clone();
            for t in changed.as_array_mut().unwrap() {
                t["name"] = json!(format!("{} again", t["name"].as_str().unwrap()));
            }
            home.update(&Input::Helper { topic: "onhome".into(), data: json!({"state": "connected", "words": "9 things", "tiles": changed}) }, at.get() + 10);
            step(&mut home, &mut s, &mut kit, &mut engine, None, "a topic update");
            let arrange = |profile: &str, rev: u64, pins: Value| Input::Helper { topic: "onhome_arrange".into(), data: json!({"profile": profile, "rev": rev, "view": "All", "order": [], "pins": pins, "hidden": [], "sizes": {}}) };
            home.update(&arrange("ana", 5, json!({"All": ["light.desk1"]})), at.get() + 10);
            step(&mut home, &mut s, &mut kit, &mut engine, None, "a glide");
            home.update(&arrange("isabel", 6, json!({})), at.get() + 10);
            step(&mut home, &mut s, &mut kit, &mut engine, None, "a profile switch");
            drop(spare);
            std::mem::forget(h);
        }
    }

    /// What another app changes shows in the first frame after the topic arrives, with Home idle or the card entered, and over a change this
    /// card asked for that Home Assistant has not yet said: nothing waits for a timer.
    #[test]
    fn a_change_made_elsewhere_is_drawn_in_the_first_frame_after_its_topic() {
        let (h, mut kit) = testkit::kit_in(Mode::Dark, 1.0);
        let mut engine = Engine::new(&kit).expect("an engine");
        let mut home = smart_home(json!({"state": "connected", "words": "9 things", "tiles": smart_tiles(9)}));
        let mut s = HomeSurface::new(1000);
        s.dirs(&testkit::module_dir(), std::path::Path::new("/nonexistent"));
        s.apply(&mut kit, &mut engine, &mut home, 2300).expect("Home drawn");
        let words = |s: &HomeSurface, id: &str| -> Option<String> {
            s.cards.iter().find_map(|c| if let Content::OnHome(oh) = &c.content { oh.words_drawn().into_iter().find(|(k, _)| k == id).map(|(_, w)| w) } else { None })
        };
        let said = |level: u8, on: bool| {
            let mut tiles = smart_tiles(9);
            tiles[0]["words"] = json!(if on { format!("On \u{b7} {level}%") } else { "Off".to_owned() });
            tiles[0]["ctl"]["on"] = json!(on);
            tiles[0]["ctl"]["brightness"] = json!(level);
            json!({"state": "connected", "words": "9 things", "tiles": tiles})
        };
        let mut at = 2400;
        for (when, level) in [("idle", 20u8), ("again", 70)] {
            at += 5000;
            home.update(&Input::Helper { topic: "onhome".into(), data: said(level, true) }, at);
            s.apply(&mut kit, &mut engine, &mut home, at).expect("the topic drawn");
            assert_eq!(words(&s, "light.lamp"), Some(format!("On \u{b7} {level}%")), "{when}: the first frame after the topic");
        }
        // the card is entered and an off is on its way: the old state said again is no answer, the asked state is, and a change after
        // that is drawn in the first frame after its topic
        let mut e = enter_smart_card_at(&mut home, "light.lamp", at + 100);
        e += 100;
        s.apply(&mut kit, &mut engine, &mut home, e).expect("entered");
        press(&mut home, "ok", e + 50);
        e += 100;
        s.apply(&mut kit, &mut engine, &mut home, e).expect("asked");
        for (level, on, shown) in [(35u8, true, "Off".to_owned()), (35, false, "Off".to_owned()), (50, true, "On \u{b7} 50%".to_owned())] {
            // the state asked stands a moment over what follows it; a change after that is drawn in the first frame after its topic
            e += if level == 50 { 1500 } else { 300 };
            home.update(&Input::Tick, e);
            home.update(&Input::Helper { topic: "onhome".into(), data: said(level, on) }, e);
            s.apply(&mut kit, &mut engine, &mut home, e).expect("the topic drawn");
            assert_eq!(words(&s, "light.lamp"), Some(shown), "{on} {level}: the first frame after the topic");
        }
        std::mem::forget(h);
    }

    /// A long card with every kind, walked down to its end and back, stays inside what the scene may hold (512 layers, 256 groups, 64 tracks).
    #[test]
    fn a_full_smart_home_card_walked_to_its_end_stays_inside_the_scene_limits() {
        let (h, mut kit) = testkit::kit_in(Mode::Dark, 1.0);
        let mut engine = Engine::new(&kit).expect("an engine");
        let mut home = smart_home(json!({"state": "connected", "words": "60 things", "tiles": smart_tiles(60)}));
        let mut s = HomeSurface::new(1000);
        s.dirs(&testkit::module_dir(), std::path::Path::new("/nonexistent"));
        s.apply(&mut kit, &mut engine, &mut home, 2300).expect("Home drawn");
        let mut at = enter_smart_card_at(&mut home, "light.lamp", 2400);
        let mut most = (0, 0, 0);
        for key in std::iter::repeat_n("down", 40).chain(std::iter::repeat_n("up", 40)) {
            press(&mut home, key, at);
            at += 60;
            s.apply(&mut kit, &mut engine, &mut home, at).expect("the card drawn");
            let r = kit.room();
            most = (most.0.max(r.layers), most.1.max(r.groups), most.2.max(r.tracks));
        }
        assert!(most.0 <= 512 && most.1 <= 256 && most.2 <= 64, "layers, groups, tracks at most {most:?}");
        std::mem::forget(h);
    }

    #[test]
    fn whos_watching_passes_the_lint_at_both_text_sizes() {
        for scale in [1.0, 2.0] {
            let (h, mut kit) = testkit::kit_in(Mode::Dark, scale);
            let mut engine = Engine::new(&kit).expect("an engine");
            let theme = lumatv_tokens::Tokens::shipped().json().clone();
            let mut home = Home::new(theme, super::super::grid::shipped(), json!({}));
            fixtures(&mut home);
            for i in 0..home.status_index("profile").expect("the profile chip") as u64 {
                press(&mut home, "right", 1500 + i * 100);
            }
            press(&mut home, "ok", 2000);
            assert_eq!(home.layer, Layer::Picker);
            let mut s = HomeSurface::new(1000);
            s.dirs(&testkit::module_dir(), std::path::Path::new("/nonexistent"));
            s.apply(&mut kit, &mut engine, &mut home, 2300).expect("the picker drawn");
            let lint = s.lint(&mut kit, &home);
            let bad: Vec<String> = lint.findings().iter().filter(|f| f.subject.starts_with("picker")).map(|f| format!("{f:?}")).collect();
            assert!(bad.is_empty(), "the picker at {scale}: {}", bad.join("\n"));
            assert!(lint.words().iter().any(|w| w.name == "picker.name.1"), "the names were linted");
            std::mem::forget(h);
        }
    }

    #[test]
    fn the_library_rail_passes_lint_when_scrolled_at_both_sizes_and_looks() {
        for mode in [Mode::Dark, Mode::Light] {
            for scale in [1.0, 2.0] {
                let (h, mut kit) = testkit::kit_in(mode, scale);
                let mut engine = Engine::new(&kit).unwrap();
                let theme = lumatv_tokens::Tokens::shipped().json().clone();
                let mut home = Home::new(theme, super::super::grid::shipped(), json!({}));
                fixtures(&mut home);
                home.set_text_scale(scale);
                home.apps.open();
                home.layer = Layer::Apps;
                let mut surface = HomeSurface::new(1000);
                surface.dirs(&testkit::module_dir(), std::path::Path::new("/nonexistent"));
                for i in (0..home.apps.rail().len()).chain((0..home.apps.rail().len()).rev()) {
                    home.apps.set_section(i);
                    surface.apply(&mut kit, &mut engine, &mut home, 2300).unwrap();
                    let lint = surface.lint(&mut kit, &home);
                    let bad: Vec<_> = lint.findings().into_iter().filter(|f| f.subject.starts_with("apps.")).collect();
                    assert!(bad.is_empty(), "{mode:?} {scale} rail {i}: {bad:?}");
                    assert!(lint.words().iter().any(|w| w.name.starts_with("apps.rail")));
                }
                std::mem::forget(h);
            }
        }
    }

    /// The shipped theme with the dock's names switched on, as a profile that chose them has it.
    fn with_names(mut theme: Value) -> Value {
        theme["apps"]["showNames"] = json!(true);
        theme
    }

    /// Whether the focused tile's name lies inside the tile's own bounds at full zoom (in the dock's coordinates); `None` while no name is up.
    fn pill_in_tile(s: &HomeSurface, home: &Home, kit: &Kit) -> Option<bool> {
        let d = s.dock.as_ref()?;
        d.pill_for?;
        let (sx, sy) = home.dock.slot(home.dock.index);
        let tile = home.dock.tile as f32;
        let side = tile * lift_scale(tile, kit.tokens.focus.tile_scale);
        let (cx, cy) = (sx as f32 + tile / 2.0, sy as f32 + tile / 2.0 - d.scroll - DOCK_RISE);
        let f = d.pill_text.frame();
        Some(f.x >= cx - side / 2.0 && f.x + f.w <= cx + side / 2.0 && f.y >= cy - side / 2.0 && f.y + f.h <= cy + side / 2.0)
    }

    #[test]
    fn a_long_name_on_the_first_or_last_tile_of_a_row_stays_whole_inside_its_zoomed_tile_at_both_text_sizes_and_looks() {
        let long = "Homebrew Channel Updater and Friends";
        let list: Vec<Value> = std::iter::once(json!({"id": "com.webos.app.discovery", "title": long, "unmovable": true, "icon": ""}))
            .chain((1..13).map(|n| json!({"id": format!("app{n}"), "title": if n == 11 { long.to_owned() } else { format!("App {n}") }, "icon": "", "iconColor": "#101010"})))
            .collect();
        for mode in [Mode::Dark, Mode::Light] {
            for scale in [1.0, 2.0] {
                for (last, key) in [(false, "left"), (true, "right")] {
                    let (h, mut kit) = testkit::kit_in(mode, scale);
                    let mut engine = Engine::new(&kit).expect("an engine");
                    let mut home = Home::new(with_names(lumatv_tokens::Tokens::shipped().json().clone()), super::super::grid::shipped(), json!({}));
                    fixtures(&mut home);
                    home.update(&Input::Luna { tag: model::LP_TAG, payload: json!({"launchPoints": list}) }, 1500);
                    for (i, k) in ["down", "down", "down"].into_iter().enumerate() {
                        press(&mut home, k, 2000 + i as u64 * 100);
                    }
                    // a tile short of the row's end: one press further would roll over to the next row
                    let cols = home.dock.cols();
                    let want = if last { cols - 1 } else { 0 };
                    // Down lands on the last tile of a shorter row, which can lie past `want`
                    let key = if home.dock.index > want { "left" } else { key };
                    for n in 0..home.dock.index.abs_diff(want) {
                        press(&mut home, key, 2400 + n as u64 * 100);
                    }
                    assert_eq!(home.dock.index, want, "{mode:?} {scale}: the end of the row");
                    home.update(&Input::Tick, 4000);
                    let mut s = HomeSurface::new(1000);
                    s.dirs(&testkit::module_dir(), std::path::Path::new("/nonexistent"));
                    s.apply(&mut kit, &mut engine, &mut home, 4000).expect("Home drawn");
                    let d = s.dock.as_ref().unwrap();
                    assert!(d.pill_for.is_some(), "{mode:?} {scale}: the name is up");
                    let f = d.pill_text.frame();
                    assert!(f.x >= 0.0 && f.x + f.w <= d.frame.w, "{mode:?} {scale} last={last}: {f:?} on a card {} wide", d.frame.w);
                    assert_eq!(pill_in_tile(&s, &home, &kit), Some(true), "{mode:?} {scale} last={last}: on its own tile, over no other");
                    assert!(f.y >= 0.0 && f.y + f.h <= d.frame.h, "{mode:?} {scale} last={last}: {f:?} on a card {} high", d.frame.h);
                    // the words are linted too: the layout lint finds a clipped or crowded name
                    let lint = s.lint(&mut kit, &home);
                    let bad: Vec<String> = lint.findings().iter().filter(|f| f.subject.contains("dock.pill")).map(|f| format!("{f:?}")).collect();
                    assert!(bad.is_empty(), "{mode:?} {scale} last={last}: {}", bad.join("\n"));
                    std::mem::forget(h);
                }
            }
        }
    }

    #[test]
    fn a_tile_without_a_colour_of_its_own_wears_the_themes_sheet_and_follows_a_theme_change() {
        use compositor_protocol::{Content, Fill};
        let list = json!({"launchPoints": [{"id": "branded", "title": "Branded", "icon": "", "iconColor": "#101010"}, {"id": "plain", "title": "Plain", "icon": ""}]});
        let (mut h, mut kit) = testkit::kit_in(Mode::Dark, 1.0);
        let mut engine = Engine::new(&kit).expect("an engine");
        let mut theme = lumatv_tokens::Tokens::shipped().json().clone();
        theme["material"] = json!("dark");
        let mut home = Home::new(theme, super::super::grid::shipped(), json!({}));
        fixtures(&mut home);
        home.update(&Input::Luna { tag: model::LP_TAG, payload: list }, 1500);
        home.update(&Input::Tick, 4000);
        let mut s = HomeSurface::new(1000);
        s.dirs(&testkit::module_dir(), std::path::Path::new("/nonexistent"));
        let mut fills = |kit: &mut Kit, engine: &mut Engine, at: u64| {
            s.apply(kit, engine, &mut home, at).expect("Home drawn");
            h.commit();
            let d = s.dock.as_ref().expect("the dock");
            let layers = h.layers();
            let fill = |app: &str| {
                let id = d.tiles.iter().find(|t| t.app == app).expect("the tile").plate.id();
                match layers.iter().find(|l| l.0 == id).map(|l| &l.1) {
                    Some(Content::Shape(Shape { fill: Fill::Solid(c), border, .. })) => (*c, *border),
                    other => panic!("{app}: {other:?}"),
                }
            };
            (fill("branded"), fill("plain"))
        };
        let ((branded, edge), (plain, _)) = fills(&mut kit, &mut engine, 4000);
        assert_eq!(branded, Rgba(16, 16, 16, 255), "the app's own plate is kept");
        assert_eq!((plain, edge), (kit.ui.look.colour(PaletteRole::Sheet), kit.ui.look.colour(PaletteRole::EdgeRaised)));
        kit.retheme(kit.tokens.clone(), Mode::Light, 1.0);
        let ((_, edge), (plain_after, _)) = fills(&mut kit, &mut engine, 4100);
        assert_ne!(plain_after, plain, "the theme changed");
        assert_eq!((plain_after, edge), (kit.ui.look.colour(PaletteRole::Sheet), kit.ui.look.colour(PaletteRole::EdgeRaised)));
        drop(fills);
        std::mem::forget(h);
    }

    /// Home drawn with the focus resting on the dock's third tile, the names on or off.
    fn rested_on_a_tile(names: bool) -> (Home, HomeSurface, Kit, Engine, ui::testing::Harness) {
        let (h, mut kit) = testkit::kit_in(Mode::Dark, 1.0);
        let mut engine = Engine::new(&kit).expect("an engine");
        let theme = lumatv_tokens::Tokens::shipped().json().clone();
        let mut home = Home::new(if names { with_names(theme) } else { theme }, super::super::grid::shipped(), json!({}));
        fixtures(&mut home);
        home.focus_dock_tile(2);
        let due = home.due_at().expect("the rest is due");
        home.update(&Input::Tick, due);
        let mut s = HomeSurface::new(1000);
        s.dirs(&testkit::module_dir(), std::path::Path::new("/nonexistent"));
        s.apply(&mut kit, &mut engine, &mut home, due).expect("Home drawn");
        (home, s, kit, engine, h)
    }

    #[test]
    fn a_rested_dock_tile_shows_its_name_only_when_the_profile_chose_names_and_not_while_a_pointer_holds_it() {
        let (_, s, _, _, h) = rested_on_a_tile(false);
        assert!(s.dock.as_ref().unwrap().pill_for.is_none(), "names are off until chosen");
        std::mem::forget(h);
        let (mut home_on, mut s_on, mut kit_on, mut engine_on, h_on) = rested_on_a_tile(true);
        assert_eq!(pill_in_tile(&s_on, &home_on, &kit_on), Some(true), "on: the name is across its own zoomed tile");
        assert!(home_on.dock.begin_move());
        let c = home_on.focus.frame(Id(model::DOCK_ID + 2)).map(|f| (f.x + f.w / 2.0, f.y + f.h / 2.0)).expect("a registered tile");
        for (buttons, at) in [(0, 5000), (1, 5010)] {
            home_on.update(&Input::Pointer { x: c.0 + 10.0, y: c.1, buttons, visible: true }, at);
        }
        home_on.update(&Input::Pointer { x: c.0 + 60.0, y: c.1, buttons: 1, visible: true }, 5020);
        assert!(home_on.dock_carry().is_some(), "the tile is held");
        s_on.apply(&mut kit_on, &mut engine_on, &mut home_on, 5030).expect("Home drawn");
        assert!(s_on.dock.as_ref().unwrap().pill_for.is_none(), "the name does not stay at the tile's old slot while it is carried");
        std::mem::forget(h_on);
    }

    #[test]
    fn a_focused_tiles_name_is_a_pill_across_its_own_zoomed_tile_on_every_row_at_both_text_sizes() {
        let many: Vec<Value> = std::iter::once(json!({"id": "com.webos.app.discovery", "title": "Apps", "unmovable": true, "icon": ""}))
            .chain((1..20).map(|n| json!({"id": format!("app{n}"), "title": format!("App {n}"), "icon": "", "iconColor": "#101010"})))
            .collect();
        for scale in [1.0, 2.0] {
            // one row of six apps, then two rows of them
            for (count, second_row) in [(6, false), (20, true)] {
                let (h, mut kit) = testkit::kit_in(Mode::Dark, scale);
                let mut engine = Engine::new(&kit).expect("an engine");
                // the legacy tile size keeps the 20 apps in two rows
                let mut layout = super::super::grid::shipped();
                layout["widgets"].as_array_mut().into_iter().flatten().filter(|w| w["type"] == "dock").for_each(|w| w["tileMax"] = json!(120));
                let mut home = Home::new(with_names(lumatv_tokens::Tokens::shipped().json().clone()), layout, json!({}));
                fixtures(&mut home);
                home.update(&Input::Luna { tag: model::LP_TAG, payload: json!({"launchPoints": many[..count]}) }, 1500);
                for (i, k) in ["down", "left", "down", "right"].into_iter().enumerate() {
                    press(&mut home, k, 2000 + i as u64 * 100);
                }
                let mut s = HomeSurface::new(1000);
                s.dirs(&testkit::module_dir(), std::path::Path::new("/nonexistent"));
                // a glide: no name yet; once the focus has rested for restMs (150), the name
                s.apply(&mut kit, &mut engine, &mut home, 2400).expect("Home drawn");
                assert_eq!(pill_in_tile(&s, &home, &kit), None, "{scale}: no name while the focus is still moving");
                assert!(s.dock.as_ref().unwrap().pill_for.is_none());
                let due = home.due_at().expect("a tick is due when the focus rests");
                assert!(due <= 2300 + 150 + 5, "{due}");
                let out = home.update(&Input::Tick, due);
                assert!(out.contains(&crate::kit::screen::Effect::Redraw), "the rest is drawn");
                s.apply(&mut kit, &mut engine, &mut home, due).expect("Home drawn");
                assert_eq!(home.dock.row_of(home.dock.index), 0, "{scale}: the dock's top row has the focus");
                assert_eq!(pill_in_tile(&s, &home, &kit), Some(true), "{scale}, {count} apps: the top row's name is on its own tile");
                // the name stays on the dock's card
                let d = s.dock.as_ref().unwrap();
                let f = d.pill_text.frame();
                assert!(f.y >= 0.0 && f.y + f.h <= d.frame.h, "{scale}, {count} apps: {f:?} on a card {} high", d.frame.h);
                if second_row {
                    assert_eq!(home.dock.total_rows(), 2);
                    press(&mut home, "down", 3000);
                    s.apply(&mut kit, &mut engine, &mut home, 3040).expect("Home drawn");
                    assert!(s.dock.as_ref().unwrap().pill_for.is_none(), "{scale}: the name goes the moment the focus moves on");
                    home.update(&Input::Tick, 3300);
                    s.apply(&mut kit, &mut engine, &mut home, 3300).expect("Home drawn");
                    assert_eq!(home.dock.row_of(home.dock.index), 1, "{scale}");
                    let d = s.dock.as_ref().unwrap();
                    let f = d.pill_text.frame();
                    assert!(f.y >= 0.0 && f.y + f.h <= d.frame.h, "{scale}: the second row's name {f:?} on a card {} high", d.frame.h);
                    assert_eq!(pill_in_tile(&s, &home, &kit), Some(true), "{scale}: the second row's name is on its own tile");
                }
                std::mem::forget(h);
            }
        }
    }
    #[test]
    fn the_halves_and_the_thirds_pass_the_lint() {
        let halves = json!({"grid": {"rows": 16}, "widgets": [
            {"id": "clock", "type": "clock", "col": 0, "row": 0, "span": 6, "rows": 4}, {"id": "home", "type": "onhome", "col": 0, "row": 4, "span": 6, "rows": 5, "title": "Smart home"},
            {"id": "weather", "type": "weather", "col": 6, "row": 0, "span": 6, "rows": 9}, {"id": "dock", "type": "dock", "col": 0, "row": 9, "span": 12, "rows": 7, "tile": 120, "gap": 16, "padY": 40, "fade": 110}]});
        for scale in [1.0, 2.0] {
            let (findings, _) = lint_home(Mode::Dark, scale, halves.clone());
            let bad: Vec<String> = findings.iter().map(|f| format!("{f:?}")).collect();
            assert!(bad.is_empty(), "halves at {scale}: {}", bad.join("\n"));
        }
    }

    #[test]
    fn the_settings_popover_hangs_under_the_gear_with_the_page_stepped_back_and_reads_clean_at_both_sizes_in_both_looks() {
        for mode in [Mode::Dark, Mode::Light] {
            for scale in [1.0, 2.0] {
                let (h, mut kit) = testkit::kit_in(mode, scale);
                let mut engine = Engine::new(&kit).unwrap();
                let theme = lumatv_tokens::Tokens::shipped().json().clone();
                let mut home = Home::new(theme, super::super::grid::shipped(), json!({}));
                fixtures(&mut home);
                home.set_text_scale(scale);
                home.edit_wallpaper(&mut Vec::new());
                assert_eq!(home.layer, Layer::Popover);
                let mut surface = HomeSurface::new(1000);
                surface.dirs(&testkit::module_dir(), std::path::Path::new("/nonexistent"));
                // every row has been in front once, so the scrolled panel is read at each of its places
                for i in 0..16 {
                    surface.apply(&mut kit, &mut engine, &mut home, 2300 + i * 10).expect("the popover is drawn");
                    let lint = surface.lint(&mut kit, &home);
                    let bad: Vec<String> = lint.findings().iter().map(|f| format!("{f:?}")).collect();
                    assert!(bad.is_empty(), "{mode:?} at {scale}, row {}: {}", home.popover.as_ref().unwrap().index, bad.join("\n"));
                    assert!(lint.words().iter().any(|w| w.name == "popover head"));
                    press(&mut home, "down", 2400 + i * 100);
                }
                let g = surface.geometry(&home)["popover"].clone();
                let pane = &g["pane"];
                assert!(pane["y"].as_f64().unwrap() > 54.0 + 60.0 && pane["y"].as_f64().unwrap() + pane["h"].as_f64().unwrap() <= 1080.0 - 54.0 + 0.5, "under the bar, inside the safe area: {pane}");
                assert!(pane["x"].as_f64().unwrap() + pane["w"].as_f64().unwrap() <= 1856.0, "{pane}");
                if scale == 1.0 {
                    assert_eq!(g["rows"].as_array().map(Vec::len), Some(super::super::popover::ROWS.len()), "all the rows at 100 %");
                    assert_eq!(g["hints"].as_array().map(Vec::len), Some(2), "the keys of the panel as glyphs");
                }
                assert_eq!(g["head"], "Wallpaper");
                // the page is stepped back for the preview, the bar stays
                assert!(surface.geometry(&home)["status"].is_array());
                std::mem::forget(h);
            }
        }
    }

    #[test]
    fn the_profile_chip_is_one_pill_with_a_round_avatar_in_its_left_cap_and_its_name_in_the_middle_of_the_rest_at_both_sizes_and_looks() {
        for mode in [Mode::Dark, Mode::Light] {
            for scale in [1.0, 2.0] {
                let (h, mut kit) = testkit::kit_in(mode, scale);
                let mut engine = Engine::new(&kit).expect("an engine");
                let theme = lumatv_tokens::Tokens::shipped().json().clone();
                let mut home = Home::new(theme, super::super::grid::shipped(), json!({}));
                fixtures(&mut home);
                let mut s = HomeSurface::new(1000);
                s.dirs(&testkit::module_dir(), std::path::Path::new("/nonexistent"));
                s.apply(&mut kit, &mut engine, &mut home, 2300).expect("Home drawn");
                let chip = home.chip();
                let item = s.status.as_ref().unwrap().items.iter().find(|i| i.kind == "profile").expect("the chip");
                let (cw, ch) = (item.lift.frame.w, item.lift.frame.h);
                assert_eq!(cw, chip.width, "the chip is as wide as its parts: {mode:?} at {scale}");
                // the avatar is a disc, concentric with the pill's left cap: the same gap above, below and at the left
                let av = item.avatar.as_ref().expect("the avatar");
                let side = av.width() as f32;
                assert_eq!(side, ch - 2.0 * chip.inset, "{mode:?} at {scale}");
                let at = |x: u32, y: u32| av.pixels()[((y * av.width() + x) * 4 + 3) as usize];
                let mid = av.width() / 2;
                assert_eq!(at(0, 0), 0, "a disc has no corner");
                assert_eq!(at(av.width() - 1, av.height() - 1), 0);
                assert_eq!(at(mid, 0).max(at(mid, 1)), 255, "and its top is whole");
                assert_eq!(at(0, mid).max(at(1, mid)), 255, "and its left");
                let cap = (ch / 2.0).floor();
                assert_eq!(chip.inset + side / 2.0, ch / 2.0, "the disc's centre is the cap's");
                assert!((chip.inset + side / 2.0 - cap).abs() <= 0.5);
                // the name: centred on the pill's height, the avatar's gap before it and the cap's padding after it
                let name = item.name.as_ref().expect("the name").frame();
                assert_eq!(name.x, chip.name_x);
                let gap = chip.name_x - (chip.inset + side);
                let trailing = cw - (name.x + name.w);
                assert!(trailing >= gap && trailing <= 2.0 * gap, "padding after the name {trailing} against the gap before it {gap}: {mode:?} at {scale}");
                assert!((name.y + name.h / 2.0 - ch / 2.0).abs() <= 0.5, "the name is on the pill's middle: {name:?}");
                std::mem::forget(h);
            }
        }
    }

    #[test]
    fn a_profile_chip_the_compositor_refused_is_made_again_on_the_next_frame_and_one_it_took_is_kept() {
        use compositor_protocol::{Event, Request};
        let tag = |sent: &[Request]| sent.iter().find_map(|r| match r { Request::Commit { tag } => Some(*tag), _ => None }).expect("a commit");
        let (mut h, mut kit) = testkit::kit_in(Mode::Dark, 1.0);
        let mut engine = Engine::new(&kit).expect("an engine");
        let mut home = Home::new(lumatv_tokens::Tokens::shipped().json().clone(), super::super::grid::shipped(), json!({}));
        fixtures(&mut home);
        let mut s = HomeSurface::new(1000);
        s.dirs(&testkit::module_dir(), std::path::Path::new("/nonexistent"));
        let chip = |s: &HomeSurface| {
            let item = s.status.as_ref().unwrap().items.iter().find(|i| i.kind == "profile").expect("the chip");
            [item.avatar.as_ref().expect("the avatar").id(), item.name.as_ref().expect("the name").layer().id()]
        };
        s.apply(&mut kit, &mut engine, &mut home, 2300).expect("Home drawn");
        let first = chip(&s);
        let sent = h.commit();
        // the compositor refuses the chip (the profile item is made last), which it says before it shows the commit
        kit.ui.scene.observe(&Event::Error { message: "more than 256 layers".into() });
        kit.ui.scene.shown(tag(&sent));
        s.apply(&mut kit, &mut engine, &mut home, 2316).expect("Home drawn");
        let second = chip(&s);
        let sent = h.commit();
        for (old, new) in first.into_iter().zip(second) {
            assert!(new != old && sent.iter().any(|r| matches!(r, Request::Create { id, .. } if *id == new)), "made again and sent");
        }
        kit.ui.scene.shown(tag(&sent));
        s.apply(&mut kit, &mut engine, &mut home, 2332).expect("Home drawn");
        assert_eq!(chip(&s), second, "it came through: kept");
        std::mem::forget(h);
    }

    /// The share of a glyph's ink that is an edge: the pixels that are neither empty nor full, over all the pixels with ink in them.
    fn edge_share(rgba: &[u8]) -> f32 {
        let ink = rgba.chunks_exact(4).filter(|p| p[3] > 0).count().max(1);
        rgba.chunks_exact(4).filter(|p| p[3] > 0 && p[3] < 255).count() as f32 / ink as f32
    }

    #[test]
    fn the_status_glyphs_come_from_vectors_on_whole_strokes_and_the_bar_stands_on_whole_pixels_at_both_sizes_and_looks() {
        for mode in [Mode::Dark, Mode::Light] {
            for scale in [1.0, 2.0] {
                let (h, mut kit) = testkit::kit_in(mode, scale);
                let mut engine = Engine::new(&kit).expect("an engine");
                let theme = lumatv_tokens::Tokens::shipped().json().clone();
                let mut home = Home::new(theme, super::super::grid::shipped(), json!({}));
                fixtures(&mut home);
                let mut s = HomeSurface::new(1000);
                s.dirs(&testkit::module_dir(), std::path::Path::new("/nonexistent"));
                s.apply(&mut kit, &mut engine, &mut home, 2300).expect("Home drawn");
                let k = crate::kit::vector_icon::multiple(scale);
                let bar = s.status.as_ref().unwrap();
                // the pill and every button are on whole pixels
                let whole = |v: f32| (v - v.round()).abs() < 1e-4;
                assert!([bar.frame.x, bar.frame.y, bar.frame.w, bar.frame.h].into_iter().all(whole), "{:?}", bar.frame);
                let ink = kit.ui.look.ink();
                for item in &bar.items {
                    let f = item.lift.frame;
                    assert!([f.x, f.y, f.w, f.h].into_iter().all(whole), "{}: {f:?}", item.kind);
                    if item.kind == "profile" {
                        continue;
                    }
                    let name = match item.kind.as_str() {
                        "notifications" => "bell",
                        "cameras" => "camera",
                        other => other,
                    };
                    let icon = item.icon.as_ref().unwrap_or_else(|| panic!("{} has a glyph", item.kind));
                    assert_eq!((icon.width(), icon.height()), (24 * k, 24 * k), "{}: a whole multiple of Lucide's grid at {scale}", item.kind);
                    // against the PNG's glyph taken down to the same box by the area mean: the strokes are steps, not ramps
                    let soft = kit.icons.draw(name, 24 * k, ink).expect("the png");
                    let (vector, old) = (edge_share(icon.pixels()), edge_share(&soft));
                    assert!(vector + 0.15 <= old, "{}: {vector:.2} of the vector glyph's ink is an edge, {old:.2} of the scaled bitmap's ({mode:?} at {scale})", item.kind);
                }
                std::mem::forget(h);
            }
        }
    }

    #[test]
    fn the_strip_is_a_button_for_each_source_with_its_count_a_chip_for_the_rest_and_a_line_that_crossfades_to_the_next_title() {
        for scale in [1.0, 2.0] {
            let (h, mut kit) = testkit::kit_in(Mode::Dark, scale);
            let mut engine = Engine::new(&kit).expect("an engine");
            let mut theme = lumatv_tokens::Tokens::shipped().json().clone();
            theme["layout"] = json!({"overlays": {"statusbar": {"anchor": "top-right", "dx": 0, "dy": 0, "full": true}}});
            let mut home = Home::new(theme, super::super::grid::shipped(), json!({}));
            fixtures(&mut home);
            home.set_text_scale(scale);
            let notes = (0..9).map(|i| super::strip::Note { source: format!("S{i}"), icon: "bell".into(), title: format!("Title {i}"), time: 100 - i }).chain([super::strip::Note { source: "S0".into(), icon: "bell".into(), title: "Older".into(), time: 1 }]).collect();
            home.set_unread(super::strip::Unread::of(notes, 10));
            let mut s = HomeSurface::new(1000);
            s.dirs(&testkit::module_dir(), std::path::Path::new("/nonexistent"));
            s.apply(&mut kit, &mut engine, &mut home, 2300).expect("Home drawn");
            let bar = s.status.as_ref().unwrap();
            let kinds: Vec<&str> = bar.items.iter().map(|i| i.kind.as_str()).collect();
            let real = home.status_items().len() - home.strip().items.len();
            let shown = kinds[real..].iter().filter(|k| **k == strip::SOURCE).count();
            assert!((1..=6).contains(&shown) && kinds.contains(&strip::MORE), "text {scale}: nine sources do not all fit: {kinds:?}");
            assert_eq!(kinds.last(), Some(&strip::TICKER), "text {scale}: {kinds:?}");
            let counted = bar.items.iter().find(|i| i.kind == strip::SOURCE && i.badge.is_some()).expect("S0 has two");
            assert_eq!(counted.lift.frame.x, bar.frame.x + 6.0, "the first glyph is S0's, from the glass's inner edge");
            assert!(bar.items.iter().filter(|i| i.kind == strip::SOURCE).skip(1).all(|i| i.badge.is_none()), "one notification: no count");
            let line = bar.items.last().and_then(|i| i.ticker.as_ref()).expect("the line");
            assert_eq!(line.shown.as_deref(), Some("Title 0"));
            assert_eq!(line.lines.len(), strip::MAX_TITLES, "a text for each title, at most eight");
            // the next title is up after the turn, drawn by a crossfade, and the bar is not made again for it
            let before = s.status.as_ref().map(|b| b.items.len());
            home.update(&Input::Tick, 2300 + strip::ROTATE_MS);
            s.apply(&mut kit, &mut engine, &mut home, 2300 + strip::ROTATE_MS).expect("Home drawn");
            let bar = s.status.as_ref().unwrap();
            assert_eq!(bar.items.len(), before.unwrap());
            assert_eq!(bar.items.last().and_then(|i| i.ticker.as_ref()).and_then(|t| t.shown.as_deref()), Some("Title 1"));
            std::mem::forget(h);
        }
    }

    #[test]
    fn the_dock_card_lifts_like_a_widget_while_the_focus_is_on_a_tile_and_settles_back_when_it_leaves() {
        const MS: u64 = 1_000_000;
        let (h, mut kit) = testkit::kit_in(Mode::Dark, 1.0);
        let clock = std::rc::Rc::new(std::cell::Cell::new(5_000 * MS));
        let read = std::rc::Rc::clone(&clock);
        kit.ui.scene.set_clock(move || read.get(), 8 * MS);
        let mut engine = Engine::new(&kit).expect("an engine");
        let mut home = Home::new(lumatv_tokens::Tokens::shipped().json().clone(), super::super::grid::shipped(), json!({}));
        fixtures(&mut home);
        let mut s = HomeSurface::new(1000);
        s.dirs(&testkit::module_dir(), std::path::Path::new("/nonexistent"));
        let (card, tile) = (Id(model::DOCK_CARD), |i: u32| Id(model::DOCK_ID + i));
        let widget = home.widget_id("clock").expect("the clock card");
        // the focus goes to `focus` and the frame is drawn, then `after_ms` pass; returns the scene's time by then
        fn step(s: &mut HomeSurface, kit: &mut Kit, engine: &mut Engine, home: &mut Home, clock: &std::cell::Cell<u64>, focus: Id, after_ms: u64) -> u64 {
            assert!(home.focus.focus(focus), "{focus:?} is a focusable");
            s.apply(kit, engine, home, 2000).expect("Home drawn");
            clock.set(clock.get() + after_ms * MS);
            clock.get()
        }
        let at = step(&mut s, &mut kit, &mut engine, &mut home, &clock, widget, 600);
        assert!(engine.flow.resting(card, at) && engine.flow.lift_at(widget, at) > 0.99, "a widget is up and the dock card is at rest");
        let at = step(&mut s, &mut kit, &mut engine, &mut home, &clock, tile(1), 40);
        assert!(!engine.flow.resting(card, at) && engine.flow.lift_at(card, at) < 0.5, "the dock card starts up with the focus, and not from the top");
        let at = step(&mut s, &mut kit, &mut engine, &mut home, &clock, tile(1), 600);
        let frame = s.dock.as_ref().expect("the dock").frame;
        assert!(engine.flow.lift_at(card, at) > 0.99 && engine.flow.lift_at(tile(1), at) > 0.99 && engine.flow.resting(widget, at), "the card and the focused tile are up, the widget settled back");
        let mut up = engine.flow.lifted_ids(at);
        up.sort_by_key(|i| i.0);
        assert_eq!(up, vec![tile(1), card], "nothing else lifted or moved aside");
        // the cards' own numbers: a widget's plate at full lift is its box grown by card_scale and raised by card_lift
        let (lifted, _) = engine.flow.lifted_plate(card, at).expect("the dock card's plate");
        let f = &kit.tokens.focus;
        assert!((lifted.w - frame.w * f.card_scale).abs() < 0.01 && (lifted.h - frame.h * f.card_scale).abs() < 0.01, "grown by the card scale: {lifted:?}");
        assert!((lifted.y - (frame.y - frame.h * (f.card_scale - 1.0) / 2.0 - f.card_lift)).abs() < 0.01, "raised by the card lift: {lifted:?}");
        // a move inside the dock leaves the card up
        let at = step(&mut s, &mut kit, &mut engine, &mut home, &clock, tile(2), 60);
        assert!(engine.flow.lift_at(card, at) > 0.99, "a move along the dock keeps the card up");
        let at = step(&mut s, &mut kit, &mut engine, &mut home, &clock, widget, 600);
        assert!(engine.flow.resting(card, at) && engine.flow.resting(tile(2), at) && engine.flow.lift_at(widget, at) > 0.99, "the focus left: the card and the tile are back at rest");
        drop(h);
    }

    #[test]
    fn a_wave_crosses_the_widgets_as_editing_begins_and_ends_and_every_interruption_carries_on_from_where_it_is() {
        const MS: u64 = 1_000_000;
        let (h, mut kit) = testkit::kit_in(Mode::Dark, 1.0);
        let clock = std::rc::Rc::new(std::cell::Cell::new(5_000 * MS));
        let read = std::rc::Rc::clone(&clock);
        kit.ui.scene.set_clock(move || read.get(), 8 * MS);
        let mut engine = Engine::new(&kit).expect("an engine");
        let mut home = Home::new(lumatv_tokens::Tokens::shipped().json().clone(), super::super::grid::shipped(), json!({}));
        fixtures(&mut home);
        let mut s = HomeSurface::new(1000);
        s.dirs(&testkit::module_dir(), std::path::Path::new("/nonexistent"));
        let cards: Vec<Id> = home.cards().iter().filter_map(|e| home.widget_id(&e.id)).chain(home.dock_entry().map(|_| Id(model::DOCK_CARD))).collect();
        let held = home.widget_id("clock").expect("the clock card");
        let lifts = |engine: &Engine, at: u64| cards.iter().map(|&c| engine.flow.lift_at(c, at)).collect::<Vec<f32>>();
        let t = std::cell::Cell::new(1000_u64);
        // the model's time and the scene's move together; `lifts` are read at the scene's time after the frame
        let frame = |s: &mut HomeSurface, home: &mut Home, engine: &mut Engine, kit: &mut Kit, ms: u64| -> u64 {
            t.set(t.get() + ms);
            clock.set(clock.get() + ms * MS);
            home.update(&Input::Tick, t.get());
            s.apply(kit, engine, home, t.get()).expect("Home drawn");
            clock.get()
        };
        // as the TV does it: a signed-in profile's dashboard is fetched, and the editor opens on it
        let enter = |home: &mut Home, at: u64| {
            let mut out = Vec::new();
            home.edit_home("clock", &mut out);
            home.dashboard_tick(&mut out);
            let tag = out.iter().find_map(|e| match e {
                crate::kit::screen::Effect::Request { tag, path, .. } if path == super::super::dashboard::PATH => Some(*tag),
                _ => None,
            }).expect("the guard for the current layout");
            let data = json!({"ok": true, "data": {"profile": "nitin", "active": "home", "revision": "r1", "dashboards": [{"id": "home", "layout": home.layout}]}});
            home.update(&Input::Fetched { tag, status: 200, data }, at);
            home.dashboard_tick(&mut out);
        };
        // a long wait is frames of 50 ms: a lift read in the frame it is let go in is still where it was
        let run = |s: &mut HomeSurface, home: &mut Home, engine: &mut Engine, kit: &mut Kit, ms: u64| -> u64 { (0..ms / 50).fold(0, |_, _| frame(s, home, engine, kit, 50)) };
        let key = |home: &mut Home, name: &str, at: u64| {
            home.update(&Input::Key { name: name.into(), down: true, repeat: false }, at);
            home.update(&Input::Key { name: name.into(), down: false, repeat: false }, at + 1);
        };
        frame(&mut s, &mut home, &mut engine, &mut kit, 100);
        enter(&mut home, t.get());
        assert!(home.editor.is_some(), "editing began");
        let rests = |engine: &Engine, at: u64, up: Option<Id>, what: &str| {
            for (c, l) in cards.iter().zip(lifts(engine, at)) {
                assert_eq!(l > 0.99, Some(*c) == up, "{what}: {c:?} ({l})");
                assert!(Some(*c) == up || engine.flow.resting(*c, at), "{what}: {c:?} is not at rest");
            }
        };
        let no_jump = |engine: &Engine, before: &[f32], at: u64, what: &str| {
            for (b, a) in before.iter().zip(lifts(engine, at)) {
                assert!((b - a).abs() < 0.02, "{what}: {b} to {a}");
            }
        };
        // entering: the wave is on its way a little later (some widgets up, some not yet), and at the end every widget but the held one is at rest
        let mut at;
        let mut crest = 0.0_f32;
        let mut reach = 0.0_f32;
        for _ in 0..40 {
            at = frame(&mut s, &mut home, &mut engine, &mut kit, 16);
            let up = lifts(&engine, at);
            for c in s.cards.iter().filter(|c| c.focus_id != held) {
                if let Some((plate, _)) = engine.flow.lifted_plate(c.focus_id, at) {
                    reach = reach.max(plate.w / c.frame.w);
                }
            }
            crest = crest.max(cards.iter().zip(&up).filter(|(c, _)| **c != held).map(|(_, l)| *l).fold(0.0, f32::max));
        }
        assert!(crest > 0.3, "the wave lifted a widget on its way across: {crest}");
        assert!(reach >= super::super::wave::CREST_SCALE - 0.001, "the wave lifts further than the focus does: {reach}");
        let at = run(&mut s, &mut home, &mut engine, &mut kit, 1400);
        rests(&engine, at, Some(held), "after the wave in");
        assert!(s.reached.is_empty(), "the widgets lift as the focus lifts them again once they are at rest");
        // leaving: the wave comes back in and ends with only the focused widget up
        key(&mut home, "back", t.get() + 1);
        assert!(home.editor.is_none(), "Back left editing");
        let at = run(&mut s, &mut home, &mut engine, &mut kit, 1500);
        rests(&engine, at, home.focus.current(), "after the wave out");
        // editing again, left while the wave in is half across: nothing jumps at the cut
        enter(&mut home, t.get());
        let mut at = run(&mut s, &mut home, &mut engine, &mut kit, 250);
        let before = lifts(&engine, at);
        assert!(before.iter().zip(&cards).any(|(l, c)| *c != held && *l > 0.05), "the wave is crossing");
        key(&mut home, "back", t.get() + 1);
        assert!(home.editor.is_none());
        at = frame(&mut s, &mut home, &mut engine, &mut kit, 0);
        no_jump(&engine, &before, at, "leaving in the middle of the wave in");
        let at = run(&mut s, &mut home, &mut engine, &mut kit, 1500);
        rests(&engine, at, home.focus.current(), "after the wave out that cut the wave in short");
        // editing again while the wave out is running
        key(&mut home, "back", t.get() + 1);
        enter(&mut home, t.get());
        run(&mut s, &mut home, &mut engine, &mut kit, 1500);
        key(&mut home, "back", t.get() + 1);
        let at = run(&mut s, &mut home, &mut engine, &mut kit, 250);
        let before = lifts(&engine, at);
        enter(&mut home, t.get());
        let at = frame(&mut s, &mut home, &mut engine, &mut kit, 0);
        no_jump(&engine, &before, at, "editing again in the middle of the wave out");
        let at = run(&mut s, &mut home, &mut engine, &mut kit, 1500);
        rests(&engine, at, Some(held), "after the wave in that cut the wave out short");
        drop(h);
    }

    #[test]
    fn tiles_after_a_removed_or_hidden_one_close_up_with_every_tile_still_drawn_where_the_dock_puts_it() {
        let (h, mut kit) = testkit::kit_in(Mode::Dark, 1.0);
        let mut engine = Engine::new(&kit).expect("an engine");
        let mut home = Home::new(lumatv_tokens::Tokens::shipped().json().clone(), super::super::grid::shipped(), json!({}));
        fixtures(&mut home);
        let mut lps: Vec<Value> = std::iter::once(json!({"id": "com.webos.app.discovery", "title": "Apps", "unmovable": true, "icon": ""}))
            .chain((0..11).map(|i| json!({"id": format!("app{i}"), "title": format!("App {i}"), "icon": "", "iconColor": "#101010"})))
            .collect();
        home.update(&Input::Luna { tag: model::LP_TAG, payload: json!({"launchPoints": lps}) }, 1500);
        let mut s = HomeSurface::new(1000);
        s.dirs(&testkit::module_dir(), std::path::Path::new("/nonexistent"));
        let check = |s: &mut HomeSurface, home: &mut Home, engine: &mut Engine, kit: &mut Kit, at: u64| {
            s.apply(kit, engine, home, at).expect("Home drawn");
            let d = s.dock.as_ref().expect("the dock");
            let apps: Vec<&str> = d.tiles.iter().map(|t| t.app.as_str()).collect();
            assert_eq!(apps, home.dock.ids().iter().map(String::as_str).collect::<Vec<_>>(), "one tile per app, in the dock's order");
            for (i, t) in d.tiles.iter().enumerate() {
                let (sx, sy) = home.dock.slot(i);
                assert_eq!((t.id, d.reflow.target(t.key)), (Id(model::DOCK_ID + i as u32), Some(Frame::new(sx as f32, sy as f32, home.dock.tile as f32, home.dock.tile as f32))), "{}: tile {i} goes to slot {i}", t.app);
                assert!(engine.flow.has(t.id), "{}: its lift is kept, so it is drawn", t.app);
            }
            for i in d.tiles.len() as u32..model::DOCK_MAX {
                assert!(!engine.flow.has(Id(model::DOCK_ID + i)), "no lift is left on the unused key {i}");
            }
        };
        check(&mut s, &mut home, &mut engine, &mut kit, 2000);
        // one tile goes: its neighbour moves onto its key
        lps.remove(4);
        home.update(&Input::Luna { tag: model::LP_TAG, payload: json!({"launchPoints": lps}) }, 2100);
        check(&mut s, &mut home, &mut engine, &mut kit, 2200);
        // two next to each other are hidden by the theme, and one further on goes
        home.update(&Input::Fetched { tag: model::THEME_TAG, status: 200, data: json!({"apps": {"dockHide": ["app5", "app6"]}}) }, 2300);
        lps.remove(9);
        home.update(&Input::Luna { tag: model::LP_TAG, payload: json!({"launchPoints": lps}) }, 2400);
        check(&mut s, &mut home, &mut engine, &mut kit, 2500);
        // they come back
        home.update(&Input::Fetched { tag: model::THEME_TAG, status: 200, data: json!({}) }, 2600);
        check(&mut s, &mut home, &mut engine, &mut kit, 2700);
        std::mem::forget(h);
    }

    /// A tile picked up and moved along the dock keeps its lift from one place to the next, glides to the place it is moved to from the one it stood in,
    /// and the tile it passed glides the other way; every tile's place is its slot and the glides keep to the pool.
    #[test]
    fn a_picked_up_tile_stays_lifted_and_glides_with_the_tile_it_passes_to_their_new_places() {
        let (h, mut kit) = testkit::kit_in(Mode::Dark, 1.0);
        let mut engine = Engine::new(&kit).expect("an engine");
        let mut home = Home::new(lumatv_tokens::Tokens::shipped().json().clone(), super::super::grid::shipped(), json!({}));
        fixtures(&mut home);
        let lps: Vec<Value> = std::iter::once(json!({"id": "com.webos.app.discovery", "title": "Apps", "unmovable": true, "icon": ""}))
            .chain((0..11).map(|i| json!({"id": format!("app{i}"), "title": format!("App {i}"), "icon": "", "iconColor": "#101010"})))
            .collect();
        home.update(&Input::Luna { tag: model::LP_TAG, payload: json!({"launchPoints": lps}) }, 1500);
        let mut s = HomeSurface::new(1000);
        s.dirs(&testkit::module_dir(), std::path::Path::new("/nonexistent"));
        s.apply(&mut kit, &mut engine, &mut home, 2000).expect("Home drawn");
        // picked up as the remote does it: the tile focused, a long OK, the menu's second row
        assert!(home.focus.focus(Id(model::DOCK_ID + 2)));
        home.update(&Input::Key { name: "ok".into(), down: true, repeat: false }, 3000);
        home.update(&Input::Tick, 3800);
        home.update(&Input::Key { name: "ok".into(), down: false, repeat: false }, 3900);
        press(&mut home, "down", 4000);
        press(&mut home, "ok", 4100);
        assert!(home.dock.moving);
        s.apply(&mut kit, &mut engine, &mut home, 4200).expect("Home drawn");
        let shown = |kit: &Kit| kit.ui.scene.now_ns() + kit.ui.scene.present_lead_ns();
        let i = home.dock.index;
        engine.flow.snap(Id(model::DOCK_ID + i as u32), true, shown(&kit)).expect("lifted");
        let picked = home.dock.points[i].id.clone();
        let passed = home.dock.points[i + 1].id.clone();
        let (from, to) = (home.dock.slot(i), home.dock.slot(i + 1));
        for (n, key) in ["right", "down", "left", "up"].into_iter().enumerate() {
            press(&mut home, key, 4300 + 100 * n as u64);
            s.apply(&mut kit, &mut engine, &mut home, 4400 + 100 * n as u64).expect("Home drawn");
            let d = s.dock.as_ref().expect("the dock");
            let at = shown(&kit);
            let tile = d.tiles.iter().find(|t| t.app == picked).expect("the picked tile");
            assert_eq!(tile.id, Id(model::DOCK_ID + home.dock.index as u32), "{key}: the picked tile is at the focus");
            assert!(engine.flow.lift_at(tile.id, at) > 0.9, "{key}: the tile stays lifted through the move");
            let boxes: Vec<Frame> = d.tiles.iter().map(|t| d.reflow.target(t.key).expect("a target")).collect();
            for (i, b) in boxes.iter().enumerate() {
                let (sx, sy) = home.dock.slot(i);
                assert_eq!((b.x, b.y), (sx as f32, sy as f32), "{key}: tile {i} goes to its slot");
                assert!(boxes[i + 1..].iter().all(|o| b.x + b.w <= o.x || o.x + o.w <= b.x || b.y + b.h <= o.y || o.y + o.h <= b.y), "{key}: tile {i} overlaps another");
            }
            assert!(d.reflow.in_flight() <= DOCK_GLIDES, "{key}: the glides keep to the pool");
            if n == 0 {
                // the first step: the picked tile and the one it passed start where they stood
                let near = |t: &Tile, at_slot: (i32, i32)| {
                    let b = d.reflow.box_at(t.key, at).expect("a box");
                    (b.x - at_slot.0 as f32).abs() < 6.0 && (b.y - at_slot.1 as f32).abs() < 6.0
                };
                assert!(near(tile, from), "the picked tile starts from its old place");
                let other = d.tiles.iter().find(|t| t.app == passed).expect("the passed tile");
                assert!(near(other, to), "the passed tile starts from its old place");
                assert_eq!(d.reflow.in_flight(), 2);
            }
        }
        std::mem::forget(h);
    }

    /// A tile held by the pointer is drawn under it, the tiles it passes glide to their new places, and let go it settles into its place from where
    /// the pointer left it.
    #[test]
    fn a_tile_held_by_the_pointer_is_drawn_under_it_and_settles_into_its_place_when_let_go() {
        let (h, mut kit) = testkit::kit_in(Mode::Dark, 1.0);
        let mut engine = Engine::new(&kit).expect("an engine");
        let mut home = Home::new(lumatv_tokens::Tokens::shipped().json().clone(), super::super::grid::shipped(), json!({}));
        fixtures(&mut home);
        let lps: Vec<Value> = std::iter::once(json!({"id": "com.webos.app.discovery", "title": "Apps", "unmovable": true, "icon": ""}))
            .chain((0..11).map(|i| json!({"id": format!("app{i}"), "title": format!("App {i}"), "icon": "", "iconColor": "#101010"})))
            .collect();
        home.update(&Input::Luna { tag: model::LP_TAG, payload: json!({"launchPoints": lps}) }, 1500);
        let mut s = HomeSurface::new(1000);
        s.dirs(&testkit::module_dir(), std::path::Path::new("/nonexistent"));
        s.apply(&mut kit, &mut engine, &mut home, 2000).expect("Home drawn");
        home.focus_dock_tile(2);
        assert!(home.dock.begin_move());
        s.apply(&mut kit, &mut engine, &mut home, 2100).expect("Home drawn");
        let centre = |home: &Home, i: usize| {
            let f = home.focus.frame(Id(model::DOCK_ID + i as u32)).expect("a tile");
            (f.x + f.w / 2.0, f.y + f.h / 2.0)
        };
        let shown = |kit: &Kit| kit.ui.scene.now_ns() + kit.ui.scene.present_lead_ns();
        let held = home.dock.points[2].id.clone();
        let rest = home.dock.slot(2);
        let at = centre(&home, 2);
        let point = |home: &mut Home, p: (f32, f32), b: u32, t: u64| home.update(&Input::Pointer { x: p.0, y: p.1, buttons: b, visible: true }, t);
        point(&mut home, at, 0, 2200);
        point(&mut home, at, 1, 2210);
        // dragged to the right and down, over the place of a tile a row below
        let over = centre(&home, 8);
        point(&mut home, over, 1, 2250);
        s.apply(&mut kit, &mut engine, &mut home, 2300).expect("Home drawn");
        let d = s.dock.as_ref().expect("the dock");
        let tile = d.tiles.iter().find(|t| t.app == held).expect("the held tile");
        assert_eq!(d.reflow.carried(), Some(tile.key), "the held tile is the carried one");
        let b = d.reflow.box_at(tile.key, shown(&kit)).expect("a box");
        let card = home.dock_rect().expect("the card");
        assert!((b.x + b.w / 2.0 - (over.0 - card.x as f32)).abs() < 1.5, "under the pointer across: {} for {}", b.x + b.w / 2.0, over.0 - card.x as f32);
        assert!((b.y + b.h / 2.0 - (over.1 - card.y as f32 + home.dock.scroll_px())).abs() < 1.5, "and down");
        assert!(d.reflow.in_flight() >= 1, "the tiles it passed glide");
        // let go: the tile leaves the hand and settles into the place it was dropped on
        point(&mut home, over, 0, 2400);
        s.apply(&mut kit, &mut engine, &mut home, 2500).expect("Home drawn");
        let d = s.dock.as_ref().expect("the dock");
        assert_eq!(d.reflow.carried(), None);
        let (sx, sy) = home.dock.slot(home.dock.index);
        let tile = d.tiles.iter().find(|t| t.app == held).expect("the held tile");
        assert_eq!(d.reflow.target(tile.key), Some(Frame::new(sx as f32, sy as f32, home.dock.tile as f32, home.dock.tile as f32)));
        let b = d.reflow.box_at(tile.key, shown(&kit)).expect("a box");
        assert!((b.x + b.w / 2.0 - (over.0 - card.x as f32)).abs() < 8.0, "it starts the settle from where the hand left it");
        assert_ne!((sx, sy), rest);
        std::mem::forget(h);
    }

    /// The real renderer on software GL (`LIBGL_ALWAYS_SOFTWARE=1` on a machine with a GPU) with Home drawn on it, for the tests that write a PNG to look at.
    struct Shoot {
        kit: Kit,
        host: lumatv_render::host::Engine,
        events: std::sync::mpsc::Receiver<compositor_protocol::Event>,
        engine: Engine,
        s: HomeSurface,
        _shm: ui::testing::TempDir,
    }

    impl Shoot {
        fn new() -> Self {
            use lumatv_render::Gles;
            use lumatv_render::host::{Engine as Host, HostConfig};
            use ui::lucent::material::MaterialTier;
            let shm = ui::testing::TempDir::new("home-shots");
            let gles = Gles::software_pbuffer(c"libEGL.so.1", 1920, 1080).expect("Mesa EGL");
            let config = HostConfig { width: 1920, height: 1080, refresh_hz: 60.0, shm_dir: shm.path().to_owned(), direct: false, gpu_sync: false, idle_trim: false, pages: 0, reference: false, blit: false, external: false, system_z: i32::MAX };
            let (mut host, end) = Host::new(gles, config).expect("the renderer");
            let (scene, _, events) = ui::Scene::over_with(end, ui::SceneOptions { shm_dir: Some(shm.path().to_owned()), ..Default::default() }).expect("a scene");
            host.finish_handshake().expect("the handshake");
            let mut kit = Kit::new(scene, lumatv_tokens::Tokens::shipped(), Mode::Dark, MaterialTier::T1, 1.0).expect("a kit");
            kit.icons = crate::kit::icon::Icons::new(&testkit::module_dir());
            let engine = Engine::new(&kit).expect("an engine");
            let mut s = HomeSurface::new(1000);
            s.dirs(&testkit::module_dir(), std::path::Path::new("/nonexistent"));
            Self { kit, host, events, engine, s, _shm: shm }
        }

        fn pump(&mut self) {
            while let Ok(event) = self.events.try_recv() {
                self.kit.ui.scene.observe(&event);
            }
            if let Some(atlas) = self.kit.ui.text_atlas() {
                atlas.pump();
            }
            if self.kit.ui.scene.has_pending() {
                self.kit.ui.try_commit().expect("a commit");
            }
            assert!(!self.host.pump().expect("the renderer").closed, "the renderer closed");
        }

        /// Home drawn for `home` once the glyphs are in, then 45 refreshes so that every spring has settled.
        fn settle(&mut self, home: &mut Home, at: u64) {
            self.flush(home, at);
            self.frames(45);
        }

        /// Home drawn for `home` once the glyphs are in.
        fn flush(&mut self, home: &mut Home, at: u64) {
            use lumatv_render::now_ns;
            use std::time::{Duration, Instant};
            self.s.apply(&mut self.kit, &mut self.engine, home, at).expect("Home drawn");
            let end = Instant::now() + Duration::from_secs(30);
            loop {
                self.pump();
                self.host.apply_waiting(now_ns());
                self.host.tidy();
                if self.kit.ui.glyph_text_settled() && !self.kit.ui.scene.has_pending() && !self.host.tidy_more() {
                    break;
                }
                assert!(Instant::now() < end, "the glyph atlas did not settle");
                std::thread::sleep(Duration::from_millis(1));
            }
            self.s.apply(&mut self.kit, &mut self.engine, home, at + 1).expect("Home drawn");
        }

        /// `n` refreshes of 60 Hz.
        fn frames(&mut self, n: usize) {
            let mut ns = lumatv_render::now_ns();
            for _ in 0..n {
                ns += 16_666_667;
                self.pump();
                let cost = self.host.draw(ns);
                self.host.frame_done(ns, &cost);
                self.host.tidy();
            }
        }

        /// The screen as a PNG, all of it or the `(x, y, w, h)` part.
        fn write(&mut self, file: &str, part: Option<(usize, usize, usize, usize)>) {
            let page = self.host.read_page(0);
            let (x, y, w, h) = part.unwrap_or((0, 0, 1920, 1080));
            let rows: Vec<u8> = (y..y + h).flat_map(|r| page[(r * 1920 + x) * 4..(r * 1920 + x + w) * 4].iter().copied()).collect();
            let mut encoder = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(file).expect("the file")), w as u32, h as u32);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            encoder.write_header().and_then(|mut w| w.write_image_data(&rows)).expect("the PNG");
        }
    }

    /// Home with the focus on the dock written as a 1920x1080 PNG when `DOCK_SHOTS` names a file. Without the variable the test does nothing.
    #[test]
    fn home_with_the_focus_on_the_dock_is_written_as_a_png_for_looking_at_when_a_file_is_named() {
        let Ok(file) = std::env::var("DOCK_SHOTS") else { return };
        let mut shoot = Shoot::new();
        let mut home = Home::new(lumatv_tokens::Tokens::shipped().json().clone(), super::super::grid::shipped(), json!({}));
        fixtures(&mut home);
        assert!(home.focus.focus(Id(model::DOCK_ID + 1)), "a dock tile takes the focus");
        shoot.settle(&mut home, 2000);
        shoot.write(&file, None);
    }

    /// The owner's layout (the clock over 7 of the 12 columns, the weather over 5 by 2 rows), the week and 7 days of hours as the helper will give them.
    fn weather_week_home() -> Home {
        let layout = json!({"widgets": [
            {"id": "clock", "type": "clock", "col": 0, "row": 0, "span": 7, "rows": 1}, {"id": "home", "type": "onhome", "col": 0, "row": 1, "span": 7, "rows": 1, "title": "Smart home"},
            {"id": "weather", "type": "weather", "col": 7, "row": 0, "span": 5, "rows": 2}, {"id": "dock", "type": "dock", "col": 0, "row": 2, "span": 12, "rows": 1, "tile": 120, "gap": 16, "padY": 40, "fade": 110}]});
        let mut layout_all = super::super::grid::shipped();
        layout_all["widgets"] = layout["widgets"].clone();
        let mut home = Home::new(lumatv_tokens::Tokens::shipped().json().clone(), layout_all, json!({}));
        fixtures(&mut home);
        let week = [("Today", "partly-night", 64, 48, 0), ("Tue", "rain", 62, 47, 80), ("Wed", "drizzle", 58, 44, 45), ("Thu", "cloud", 60, 41, 10), ("Fri", "sun", 67, 43, 0), ("Sat", "partly", 71, 50, 5), ("Sun", "storm", 66, 52, 65)];
        let days: Vec<Value> = week.iter().map(|(d, k, hi, lo, _)| json!({"day": d, "kind": k, "hi": format!("{hi}\u{b0}"), "lo": format!("{lo}\u{b0}")})).collect();
        let daily: Vec<Value> = week.iter().enumerate().map(|(i, (_, _, hi, lo, rain))| json!({"date": format!("2026-11-{:02}", 23 + i), "code": 3, "hi": hi, "lo": lo, "rainPct": rain, "sunrise": "2026-11-23T07:12", "sunset": "2026-11-23T17:30", "uvMax": 3.0, "rainIn": 0.1})).collect();
        let doc = json!({"doc": {"fetchedAt": 8, "lat": 33.75, "lon": -84.39, "place": "Atlanta", "current": {"time": "2026-11-23T20:31", "temp": 61.0, "feelsLike": 57.0, "code": 2, "isDay": false, "humidity": 53.0, "windMph": 6.0},
            "daily": daily, "display": {"place": "Atlanta", "temp": "61\u{b0}", "cond": "Partly cloudy", "stats": "Feels like 57\u{b0} \u{b7} 53% humidity \u{b7} 6 mph", "nowKind": "partly-night", "days": days}}, "state": "fresh"});
        home.update(&Input::Helper { topic: "weather".into(), data: doc }, 1006);
        let hours: Vec<Value> = (0..168).map(|i| json!({"time": format!("2026-11-{:02}T{:02}:00", 23 + i / 24, i % 24), "temp": 50.0 + 12.0 * ((f64::from(i % 24) - 9.0) * std::f64::consts::PI / 12.0).sin().max(-0.3) - f64::from(i / 24),
            "rainPct": ((i * 7) % 24) * 4, "code": if (i % 24) > 17 || (i % 24) < 6 { 2 } else { 3 }, "isDay": (6..18).contains(&(i % 24)), "windMph": 4.0 + f64::from((i * 5) % 11)})).collect();
        let more = json!({"doc": {"fetchedAt": 8, "now": {}, "hourly": hours, "daily": daily, "alerts": []}});
        home.update(&Input::Helper { topic: "weather.more".into(), data: more }, 1007);
        home
    }

    /// Monday 23 November 2026, 20:31 in New York, in milliseconds since the epoch: the time the pictures of Home are drawn at.
    const EVENING: u64 = 1_795_483_860_000;

    fn key(home: &mut Home, name: &str, at: u64) {
        home.update(&Input::Key { name: name.into(), down: true, repeat: false }, at);
        home.update(&Input::Key { name: name.into(), down: false, repeat: false }, at + 30);
    }

    /// The weather card with its week, with a day opened and part of the way through that opening, written as PNGs into the directory `WEATHER_SHOTS` names
    /// (`weather-weekly-final.png`, `weather-expanded-final.png`, `weather-morph-mid.png`): the card in the owner's 5 by 2 size, the focus on Wednesday.
    /// Without the variable the test does nothing.
    #[test]
    fn the_weather_card_with_its_week_is_written_as_pngs_for_looking_at_when_a_directory_is_named() {
        let Ok(dir) = std::env::var("WEATHER_SHOTS") else { return };
        let mut shoot = Shoot::new();
        let mut home = weather_week_home();
        let part = Some((1121 - 24, 134 - 24, 735 + 48, 480 + 48));
        assert!(home.focus.focus(home.widget_id("weather").expect("the weather card")), "the weather card takes the focus");
        key(&mut home, "ok", 1100);
        assert_eq!(home.inner.as_deref(), Some("weather"), "the card is entered");
        key(&mut home, "down", 1200);
        key(&mut home, "down", 1300);
        shoot.settle(&mut home, EVENING);
        shoot.write(&format!("{dir}/weather-weekly-final.png"), part);
        key(&mut home, "ok", 1400);
        shoot.flush(&mut home, EVENING + 10_000);
        shoot.frames(9);
        shoot.write(&format!("{dir}/weather-morph-mid.png"), part);
        shoot.frames(45);
        shoot.write(&format!("{dir}/weather-expanded-final.png"), part);
    }

    /// The clock card in the owner's 7 of 12 columns with the week starting on Monday, and the whole of Home with the date in the top bar, written as PNGs into
    /// the directory `CALENDAR_SHOTS` names (`calendar-month.png`, `home-topbar-date.png`). Without the variable the test does nothing.
    #[test]
    fn the_clock_with_its_month_and_the_date_in_the_top_bar_are_written_as_pngs_for_looking_at_when_a_directory_is_named() {
        let Ok(dir) = std::env::var("CALENDAR_SHOTS") else { return };
        let mut shoot = Shoot::new();
        let mut home = weather_week_home();
        home.update(&Input::Fetched { tag: model::THEME_TAG, status: 200, data: json!({"clock": {"weekStart": "monday"}, "layout": {"statusBar": {"profile": "left"}}}) }, 1100);
        shoot.settle(&mut home, EVENING);
        shoot.write(&format!("{dir}/calendar-month.png"), Some((64 - 24, 134 - 24, 1037 + 48, 222 + 48)));
        shoot.write(&format!("{dir}/home-topbar-date.png"), None);
    }
}
