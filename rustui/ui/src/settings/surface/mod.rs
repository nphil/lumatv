//! The Settings surface: the model's [`View`] drawn with the kit. The chrome (a scrim, the bar with the way back, the hints and what is
//! true now, the rail of sections, the pane of the page with its head, its tabs and its list of rows) is made once for a look and a
//! text size and kept; what changes (the clock, the hints, a row's switch, the chosen segment, the focus) is set in place; the rows
//! of a page are built where they can be seen (`list`). Everything hangs under one root group, so Settings fades in and out as one
//! thing on the layer beat. The focus is the kit's: the model decides where it is, and the engine's flowing lift shows each move.

pub mod chrome;
pub mod code;
pub mod figure;
pub mod layout;
pub mod list;
pub mod paint;
pub mod rows;
pub mod sheets;

use self::chrome::{Bar, Head, Tabs};
use self::figure::{FigureArt, FigureGeo};
use self::layout::{Sizes, tab_height};
use self::list::{ListArt, row_of};
use self::paint::Paint;
use self::rows::other;
use self::sheets::Sheets;
use super::model::Target;
use super::row::{Arg, Kind, Op};
use super::view::{PageView, SheetView, StopView, View, Zone};
use crate::kit::focus::{Id, Region, Scope};
use crate::kit::hint::glyph_side;
use crate::kit::pane::{Pane, PaneKind};
use crate::kit::pointer::{Gesture, Pointer};
use crate::kit::{Engine, Kit, z};
use compositor_protocol::{Ease, GroupPose, Props};
use lumatv_tokens::TypeRole;
use ui::components::plate;
use ui::geometry::Frame;
use ui::group::Group;
use ui::motion::{Motion, MotionBounds, MotionToken, Settle, Units};
use ui::scene::{ImageLayer, Scene, ShapeLayer};

pub const RAIL_ID: u32 = 1_000;
pub const TAB_ID: u32 = 3_000;
pub const BACK_ID: u32 = 3_100;
pub const BAR_BACK_ID: u32 = 3_101;
pub const SHEET_ID: u32 = 3_200;
pub const PICK_ID: u32 = 4_000;
pub const REGION_RAIL: Region = Region(1);
pub const REGION_PAGE: Region = Region(2);
pub const REGION_TABS: Region = Region(3);
pub const REGION_HEAD: Region = Region(4);
pub const REGION_SHEET: Region = Region(5);
pub const SHEET_SCOPE: Scope = Scope(7);

pub(crate) const HIDDEN: Props = Props { opacity: 0.0, visible: false, ..Props::at(0.0, 0.0) };

/// The screen's measures, as the QML Settings lays them out and as the text size scales them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Geometry {
    pub bar: Frame,
    pub rail: Frame,
    pub page: Frame,
    pub rail_list: Frame,
    pub content: Frame,
}

impl Geometry {
    pub fn of(kit: &mut Kit, sz: &Sizes) -> Self {
        let title = kit.line(TypeRole::Title);
        let glyph = glyph_side(kit, TypeRole::Caption) as f32;
        let bar_h = sz.target.max(title + sz.s2).max(glyph + sz.s2).ceil();
        let bar = Frame::new(64.0, 56.0, 1792.0, bar_h);
        let top = bar.bottom() + 17.0;
        let h = 1020.0 - top;
        // nine rows share the rail's height at any text size, so no title may wrap: at a large text size the rail grows to hold the longest
        // (434-450 px of the four long ones at 200%, which the 446 px rail's 306 px of text leaves no room for)
        let ty = kit.ty(TypeRole::Label);
        let widest = crate::settings::pages::sections::SECTIONS.iter().map(|s| kit.ui.fonts.measure(s.title, ty).width).fold(0.0f32, f32::max);
        let rail_w = (widest.ceil() + sz.s6 * 2.0 + sz.tile + sz.s5 + sz.s3 * 2.0 + 2.0).max(446.0);
        let rail = Frame::new(64.0, top, rail_w, h);
        let page_x = 536.0 + (rail_w - 446.0);
        let page = Frame::new(page_x, top, 1856.0 - page_x, h);
        let rail_list = Frame::new(rail.x + sz.s3, rail.y + sz.s3, rail.w - 2.0 * sz.s3, rail.h - 2.0 * sz.s3);
        let content = Frame::new(page.x + sz.s6, page.y + sz.s5, page.w - 2.0 * sz.s6, page.h - 2.0 * sz.s5);
        Geometry { bar, rail, page, rail_list, content }
    }
}

/// What is made for a look and a text size.
struct Built {
    z: i32,
    generation: u64,
    scale_bits: u32,
    paint: Paint,
    sz: Sizes,
    geo: Geometry,
    root: Group,
    fade: Motion,
    _scrim: ShapeLayer,
    bar: Bar,
    _rail_pane: Pane,
    _page_pane: Pane,
    rail: Option<ListArt>,
    /// The page the model names: on screen, or made in the dark while `outgoing` is the one that is still on screen.
    page: PageArt,
    outgoing: Option<PageArt>,
    chevrons: Option<(ImageLayer, ImageLayer)>,
    sheets: Sheets,
    over_video: bool,
    /// Whether the rail's rows carry no second line: at a large text size nine rows with one do not fit the list, and the rail never scrolls.
    /// Decided with the first rows the look is given.
    rail_plain: Option<bool>,
}

/// What belongs to a page: its head, its tabs, the picture over its rows and its rows. Made for a page and a tab and set in place for what changes
/// while the model names it. A page made in the dark hangs under a group of its own, inert until the page shows; any other hangs under Settings' own, so
/// the first page takes the scene's groups it always took.
struct PageArt {
    /// The page and the tab the pieces were made for (empty before there are any).
    sig: String,
    group: Option<Group>,
    head: Option<Head>,
    tabs: Option<Tabs>,
    figure: Option<FigureArt>,
    /// Where the page's rows are on the screen (what a picker keeps to, so the picture over them stays in sight).
    viewport: Frame,
    list: Option<ListArt>,
    /// Made in the dark: when it is whole and its textures have had the time to reach the compositor (ms).
    ready_at: Option<u64>,
}

impl PageArt {
    fn new(scene: &Scene, root: &Group, inert: bool) -> std::io::Result<Self> {
        let group = if inert {
            let group = scene.group(Some(root.id()), GroupPose::IDENTITY).map_err(other)?;
            group.set_inert(true);
            Some(group)
        } else {
            None
        };
        Ok(PageArt { sig: String::new(), group, head: None, tabs: None, figure: None, viewport: Frame::new(0.0, 0.0, 0.0, 0.0), list: None, ready_at: None })
    }

    /// What the pieces hang under.
    fn parent<'a>(&'a self, root: &'a Group) -> &'a Group {
        self.group.as_ref().unwrap_or(root)
    }

    /// Lets a page made in the dark be seen.
    fn show(&self) {
        if let Some(group) = &self.group {
            group.set_inert(false);
        }
    }

    /// Gives the engine back what the pieces hold of it (the rows' focus and lifts, the scroller, the way back, the tabs) while they stay in sight as they are.
    fn retire(&self, engine: &mut Engine) {
        if let Some(l) = &self.list {
            l.retire(engine);
        }
        for i in 0..16 {
            engine.focus.unregister(Id(TAB_ID + i));
        }
        engine.focus.unregister(Id(BACK_ID));
    }

    /// The pieces go; the group stays, empty.
    fn release(&mut self, engine: &mut Engine) {
        self.retire(engine);
        self.head = None;
        self.tabs = None;
        self.figure = None;
        self.list = None;
        self.sig.clear();
        self.ready_at = None;
    }
}

/// A step of the rail within this long of the step before is a walk of the rail, not a choice of a page: the page waits for the rail to rest. A
/// page is a hundred layers made and drawn new, 10-16 ms of GPU at the set (round 22's 120 Hz ring: 60 of a cycle's 64 missed refreshes were the steps of the
/// rail, one a 60 ms), and the person is looking at the rail. Counted from the last page made, a walk at the gate's pace (a step every 110 ms) made every
/// second page in the middle of the rail's motion: 1.1-1.5 Mpx frames of 46-74 layers and 7.3-10.1 ms of GPU, 4 of session 11's 8 missed refreshes.
const RAIL_RAPID_MS: u64 = 200;
/// How long the rail rests before the page that waited is made.
const RAIL_REST_MS: u64 = 120;
/// How often the rows the focus left are looked at again while their lifts settle (a lift takes about 270 ms): the shell draws Settings only when
/// something asks, and a plate is given back by the draw that finds its lift at rest.
const PLATE_POLL_MS: u64 = 80;
/// A lift that has not come to rest in this long is stuck, not settling: the looking stops, so a refused or frozen lift cannot keep the host drawing.
const PLATE_POLL_LIMIT_MS: u64 = 1_000;
/// The layers Settings may make in one draw at 120 Hz while it makes the rail or a page new. A frame's GPU time on the set is about 1.5 ms and 0.085 ms for
/// each layer it draws (`tests/host_budget.py`) and a refresh is 8.3 ms, so a page of 60 to 120 layers is two or three frames of layers, and the rows it
/// could not make in one are made in the draws of the frames after. The share follows the refresh and is not asked below [`INSTANT_MODAL_HZ`], where
/// a refresh holds twice as much and the fade covers the making. On the host (the gate's walk of Settings, owner's theme): 24 keeps a frame to 59 layers
/// and 3.5 ms of the shell's thread, where a page made whole took 69 and 6.7; 16 takes 2.8 ms of the thread, but the draws after the first then cover more
/// of what is made and reach 62 layers.
const FILL_LAYERS_120: usize = 24;
/// A page made in the dark is shown this many refreshes after its last layer was made: the compositor takes the textures of what is hidden in the time
/// between frames, a couple of milliseconds of them at a time, and the frame that shows the page then has none left to take in.
const STAGE_SETTLE_FRAMES: u64 = 6;
/// The room the scene must have in its layers (the compositor's ceiling is 512) for a page to be made in the dark beside the one on screen. With less, the
/// page is made where the other stands, whole in one draw.
const STAGE_ROOM: usize = 160;
/// The room the scene must have in its groups (the ceiling is 256) for the same: a page holds two groups to a row and a few more, and the page on screen
/// keeps its own while the other is made. Short of it (a full Home dock leaves Settings 32) the page is made where the other stands.
const STAGE_GROUPS: usize = 64;

/// What one draw may make while a list is first filled, at this refresh: none to limit below 100 Hz.
fn fill_cap(kit: &Kit) -> Option<usize> {
    (kit.refresh_hz >= crate::kit::motion::INSTANT_MODAL_HZ).then(|| ((FILL_LAYERS_120 as f32 * 120.0 / kit.refresh_hz).round() as usize).max(1))
}

/// A refresh and a little more: the rows that did not fit a frame are made for the next.
fn fill_gap_ms(kit: &Kit) -> u64 {
    (1000.0 / kit.refresh_hz.max(1.0)).ceil() as u64 + 1
}

/// What a draw that began with `room_at` layers of room may still make while a list is first filled: its share of one frame's layers less what it has made.
fn share_left(kit: &Kit, room_at: usize) -> Option<usize> {
    fill_cap(kit).map(|cap| cap.saturating_sub(room_at.saturating_sub(kit.ui.scene.layer_room())))
}

pub struct SettingsSurface {
    z: i32,
    built: Option<Built>,
    pointer: Pointer,
    hover: Option<Id>,
    last_xy: (f32, f32),
    buttons: u32,
    /// When the fade out ends and the layers go (ms).
    closing_at: Option<u64>,
    /// Refresh at the last draw, to finish a fade started before a promotion.
    refresh_hz: Option<f32>,
    /// The ids of the page's rows in the order the model last gave them, for the pointer's targets.
    row_ids: Vec<String>,
    view: Option<View>,
    /// The id of the page on screen; the id of the page the model last named, when it named it and whether that was a step of a walk (within
    /// [`RAIL_RAPID_MS`] of naming the one before); and when the page that waits for the rail to rest is made.
    page_shown: Option<String>,
    page_named: Option<(String, u64, bool)>,
    page_due: Option<u64>,
    /// When the rows that did not fit the budget of a draw are made.
    fill_due: Option<u64>,
    /// When the rows the focus left are looked at again for their plates (`PLATE_POLL_MS`), while any still holds them.
    plate_due: Option<u64>,
    /// When the plates held last changed (how many, and where the focus is), kept while some are still held: the looking stops `PLATE_POLL_LIMIT_MS` after it.
    plate_since: Option<(u64, (usize, Option<Id>))>,
    /// The scene's room for layers when the draw in hand began (`share_left`).
    room_at: usize,
    saved_scroll: Option<(String, f32)>,
    /// The focus the next draw sets is lifted at once: Settings was made or came back (as a panel's first focus is, `panels::stage`).
    lift_at_once: bool,
    /// Settings is being made from nothing in draws of a few layers each (from 100 Hz): it stays transparent until the rail and the page are whole and
    /// then shows all of it on one frame, instead of the rows arriving a few at a time. A page or a look made new while Settings is up is made whole in
    /// one draw, so no frame holds half of it.
    reveal_wait: bool,
}

impl SettingsSurface {
    /// `system_z` is where stack 1 begins; Settings draws in its own band over it ([`z::SETTINGS`]).
    pub fn new(system_z: i32) -> Self {
        SettingsSurface { z: system_z + z::SETTINGS, built: None, pointer: Pointer::new(), hover: None, last_xy: (0.0, 0.0), buttons: 0, closing_at: None, refresh_hz: None, row_ids: Vec::new(), view: None, page_shown: None, page_named: None, page_due: None, fill_due: None, plate_due: None, plate_since: None, room_at: 0, saved_scroll: None, lift_at_once: false, reveal_wait: false }
    }

    pub fn is_up(&self) -> bool {
        self.built.is_some()
    }

    /// Everything is made again at the next draw (the look or the text size changed).
    pub fn restyle(&mut self) {
        if let Some(b) = &mut self.built { b.generation = 0; }
        self.page_shown = None;
        self.page_named = None;
        self.page_due = None;
    }
    /// Glass strength changes neither row content nor geometry.
    pub fn restyle_glass(&mut self, kit: &Kit) {
        if let Some(b) = &mut self.built {
            b.generation = kit.generation();
            b._rail_pane.restyle(kit, b.over_video);
            b._page_pane.restyle(kit, b.over_video);
        }
    }


    pub fn due_at(&self) -> Option<u64> {
        [self.closing_at, self.page_due, self.fill_due, self.plate_due, self.reveal_due()].into_iter().flatten().min()
    }

    /// When the page made in the dark is whole and has had the time to reach the compositor's textures: the frame that shows it.
    fn reveal_due(&self) -> Option<u64> {
        self.built.as_ref().filter(|b| b.outgoing.is_some()).and_then(|b| b.page.ready_at)
    }

    /// The fade out is over: the layers go. The rail has rested: the page it chose is made. A frame has gone by: the rows that did not fit it are made.
    /// The page made in the dark is ready: it is shown.
    pub fn tick(&mut self, engine: &mut Engine, now: u64) -> bool {
        if self.closing_at.is_some_and(|at| now >= at) {
            self.closing_at = None;
            self.drop_all(engine);
            return true;
        }
        let plates = self.plate_due.is_some_and(|at| now >= at);
        if plates {
            self.plate_due = None;
        }
        let fill = self.fill_due.is_some_and(|at| now >= at);
        if fill {
            self.fill_due = None;
        }
        let reveal = self.reveal_due().is_some_and(|at| now >= at);
        self.page_tick(now) || fill || reveal || plates
    }

    /// The rail has rested: the frame that makes the page it chose is asked for, once.
    fn page_tick(&mut self, now: u64) -> bool {
        let due = self.page_due.is_some_and(|at| now >= at);
        if due {
            self.page_due = None;
        }
        due
    }

    /// Whether the page the model names waits: another page than the one on screen, the rail walking (it has the focus, and the page was named within
    /// [`RAIL_RAPID_MS`] of the one before it), and not yet at rest for [`RAIL_REST_MS`]. The first step after a rest makes its page at once.
    fn page_waits(&mut self, view: &View, page: &PageView, now: u64) -> bool {
        if self.page_named.as_ref().is_none_or(|(id, ..)| *id != page.id) {
            let walking = self.page_named.as_ref().is_some_and(|(_, at, _)| now < at + RAIL_RAPID_MS);
            self.page_named = Some((page.id.clone(), now, walking));
        }
        let (named_at, walking) = self.page_named.as_ref().map_or((now, false), |(_, at, walking)| (*at, *walking));
        let other = self.page_shown.as_deref().is_some_and(|shown| shown != page.id);
        if other && view.zone == Zone::Rail && walking && now < named_at + RAIL_REST_MS {
            self.page_due = Some(named_at + RAIL_REST_MS);
            return true;
        }
        self.page_due = None;
        false
    }

    /// Settings shows: the fade in on the layer beat (none from [`INSTANT_MODAL_HZ`](crate::kit::motion::INSTANT_MODAL_HZ), where it shows on one frame).
    fn open_fade(&self, kit: &Kit) {
        let ms = kit.modal_beat_ms();
        if let Some(b) = &self.built {
            let _ = b.fade.settle(Some(1.0), if ms == 0 { Some(0.0) } else { None }, Settle::Timed(MotionToken { duration_ms: ms, ease: Ease::Out }));
        }
    }

    fn drop_all(&mut self, engine: &mut Engine) {
        if let Some(mut b) = self.built.take() {
            if let Some(l) = &mut b.page.list {
                l.release(engine);
            }
            if let Some(l) = &mut b.rail {
                l.release(engine);
            }
            b.sheets.release(engine);
            for i in 0..16 {
                engine.focus.unregister(Id(TAB_ID + i));
            }
            engine.focus.unregister(Id(BACK_ID));
            engine.focus.unregister(Id(BAR_BACK_ID));
        }
        self.row_ids.clear();
        self.view = None;
        self.hover = None;
        self.page_shown = None;
        self.page_named = None;
        self.page_due = None;
        self.fill_due = None;
        self.plate_due = None;
        self.plate_since = None;
    }

    /// The rectangle of the page's pane and the rail's, for the host's checks of the picture.
    pub fn geometry(&self) -> Option<Geometry> {
        self.built.as_ref().map(|b| b.geo)
    }

    /// The layers Settings holds now (the scene's budget).
    pub fn layers(&self, kit: &Kit) -> usize {
        let _ = kit;
        0
    }

    pub fn row_count_built(&self) -> usize {
        self.built.as_ref().and_then(|b| b.page.list.as_ref()).map_or(0, ListArt::built)
    }

    // ---------------------------------------------------------------------------------------------------------------- drawing

    /// Draws `view` at `now` (ms, the models' clock) and `now_ns` (the engine's clock). Returns whether anything of Settings is on screen.
    pub fn apply(&mut self, kit: &mut Kit, engine: &mut Engine, view: &View, over_video: bool, now: u64, now_ns: u64) -> std::io::Result<bool> {
        let promoted = self.refresh_hz.is_some_and(|hz| hz < crate::kit::motion::INSTANT_MODAL_HZ)
            && kit.refresh_hz >= crate::kit::motion::INSTANT_MODAL_HZ;
        self.refresh_hz = Some(kit.refresh_hz);
        if promoted && self.built.is_some() {
            if !view.open {
                self.closing_at = None;
                self.drop_all(engine);
                return Ok(false);
            }
            if !self.reveal_wait && let Some(b) = &self.built {
                let _ = b.fade.settle(Some(1.0), Some(0.0), Settle::Timed(MotionToken { duration_ms: 0, ease: Ease::Out }));
            }
        }
        if !view.open {
            self.reveal_wait = false;
            if let Some(b) = &self.built
                && self.closing_at.is_none()
            {
                let ms = kit.modal_beat_ms();
                let _ = b.fade.settle(Some(0.0), None, Settle::Timed(MotionToken { duration_ms: ms, ease: Ease::In }));
                self.closing_at = Some(now + u64::from(ms) + 40);
                if ms == 0 {
                    self.tick(engine, now + 100);
                }
            }
            return Ok(self.built.is_some());
        }
        // what this draw has made so far is the room the scene had at its start less the room it has now
        let room_at = kit.ui.scene.layer_room();
        self.room_at = room_at;
        let reopening = self.closing_at.take().is_some();
        let scale_bits = kit.text_scale.to_bits();
        let needs_build = self.built.as_ref().is_none_or(|b| b.generation != kit.generation() || b.scale_bits != scale_bits || b.over_video != over_video);
        if needs_build {
            let from_nothing = self.built.is_none();
            let keep_gallery = view.page.as_ref().is_some_and(|p| p.id == "themes")
                && self.built.as_ref().is_some_and(|b| b.scale_bits == scale_bits && b.over_video == over_video);
            let mut gallery = if keep_gallery { self.built.as_mut().and_then(|b| b.page.list.take()) } else { None };
            if let Some(list) = &mut gallery { list.reparent_restyle(None, engine)?; }
            self.saved_scroll = self.built.as_ref().and_then(|b| b.page.list.as_ref()).map(|l| (l.key().to_string(), l.offset()));
            self.drop_all(engine);
            let mut b = self.build(kit, engine, over_video)?;
            if let Some(list) = &mut gallery { list.reparent_restyle(Some(&b.root), engine)?; }
            b.page.list = gallery;
            self.built = Some(b);
            self.lift_at_once = true;
            self.reveal_wait = from_nothing && fill_cap(kit).is_some();
            if !self.reveal_wait {
                self.open_fade(kit);
            }
        } else if reopening && !promoted && !self.reveal_wait {
            self.lift_at_once = true;
            self.open_fade(kit);
        }
        self.row_ids = view.page.as_ref().map(|p| p.rows.iter().map(|r| r.id.clone()).collect()).unwrap_or_default();
        let hover = self.hover;
        let b = self.built.as_mut().expect("built above");
        let paint = b.paint;
        let sz = b.sz;
        let geo = b.geo;
        // the bar: the clock, what is true now, and the hints (its layers hang under the root)
        let scene = kit.ui.scene.clone();
        {
            let Built { root, bar, z: bz, .. } = b;
            scene.adopting_view(root, || bar.update(kit, &paint, &sz, &geo, *bz, &view.bar, &view.hints))?;
        }
        // the rail
        let mut rail_rows: Vec<super::row::Row> = view
            .rail
            .iter()
            .map(|r| {
                let mut row = super::row::Row::link(&r.id).icon(&r.icon).label(&r.title).detail(&r.summary).chevron(false);
                row.accent = r.selected;
                row.wash = r.selected;
                row
            })
            .collect();
        let plain = *b.rail_plain.get_or_insert_with(|| {
            // the list's rows keep a little less air than a page row (`ListArt::tight`)
            let tall: f32 = rail_rows.iter().map(|r| (layout::measure_row(kit, r, geo.rail_list.w).h - sz.s2).max(sz.row)).sum();
            tall > geo.rail_list.h
        });
        if plain {
            for r in &mut rail_rows {
                r.detail.clear();
            }
        }
        let rail_stop = view.rail.iter().position(|r| r.focused).or_else(|| view.rail.iter().position(|r| r.selected));
        let rail_hover = hover.and_then(|h| row_of(RAIL_ID, rail_rows.len(), h)).map(|(i, _)| i);
        if b.rail.is_none() {
            let rl = ListArt::new(kit, engine, Some(&b.root), "rail".into(), (geo.rail_list.x, geo.rail_list.y), (geo.rail_list.w, geo.rail_list.h), REGION_RAIL, Scope::BASE, self.z + 10, RAIL_ID, true)?;
            b.rail = Some(rl);
        }
        if let Some(rl) = &mut b.rail {
            rl.budget = if self.reveal_wait { share_left(kit, room_at) } else { None };
            rl.apply(kit, engine, paint, &rail_rows, rail_stop, rail_hover, 0, view.zone == Zone::Rail, now_ns, false)?;
        }
        // the page
        match &view.page {
            Some(page) => {
                if self.page_waits(view, page, now) {
                    // the page made in the dark was for a step of a walk: the rail is not at rest on it
                    let b = self.built.as_mut().expect("built");
                    if b.outgoing.is_some() {
                        b.page.release(engine);
                    }
                } else {
                    self.page(kit, engine, page, hover, now, now_ns)?;
                    if self.built.as_ref().is_some_and(|b| b.outgoing.is_none()) && self.page_shown.as_deref() != Some(page.id.as_str()) {
                        self.page_shown = Some(page.id.clone());
                    }
                }
            }
            None => {
                let b = self.built.as_mut().expect("built");
                b.outgoing = None;
                b.page.release(engine);
                b.page.show();
                if let Some((u, d)) = &b.chevrons {
                    u.set(HIDDEN);
                    d.set(HIDDEN);
                }
            }
        }
        let _ = (sz, paint);
        // the sheets
        let b = self.built.as_mut().expect("built");
        let page_rect = b.geo.page;
        let anchor = view.sheet.as_ref().and_then(|s| match s {
            SheetView::Help { row, .. } => self.row_ids.iter().position(|r| r == row).and_then(|i| b.page.list.as_ref().and_then(|l| l.frame_of(i))),
            _ => None,
        });
        let anchor = anchor.or_else(|| match (&view.sheet, &view.page) {
            (Some(SheetView::Pick { .. }), Some(p)) => match p.stop {
                StopView::Row(i) => b.page.list.as_ref().and_then(|l| l.frame_of(i)),
                _ => None,
            },
            _ => None,
        });
        let pick_hover = hover.and_then(|h| row_of(PICK_ID, 64, h)).map(|(i, _)| i);
        let bounds = if matches!(view.sheet, Some(SheetView::Pick { .. })) && b.page.viewport.h > 0.0 { b.page.viewport } else { page_rect };
        b.sheets.apply(kit, engine, paint, view.sheet.as_ref(), anchor, bounds, pick_hover, now_ns)?;
        let waiting = b.rail.as_ref().is_some_and(ListArt::pending) || b.page.list.as_ref().is_some_and(ListArt::pending);
        let lingering = b.rail.as_ref().map_or(0, ListArt::lingering) + b.page.list.as_ref().map_or(0, ListArt::lingering);
        if self.reveal_wait && !waiting {
            self.reveal_wait = false;
            self.open_fade(kit);
        }
        self.fill_due = waiting.then(|| now + fill_gap_ms(kit));
        let state = (lingering, engine.focus.current());
        self.plate_since = (lingering > 0).then(|| self.plate_since.filter(|(_, was)| *was == state).unwrap_or((now, state)));
        self.plate_due = self.plate_since.filter(|(since, _)| now < since + PLATE_POLL_LIMIT_MS).map(|_| now + PLATE_POLL_MS);
        self.sync_focus(kit, engine, view, now_ns);
        self.view = Some(view.clone());
        Ok(true)
    }

    fn build(&mut self, kit: &mut Kit, engine: &mut Engine, over_video: bool) -> std::io::Result<Built> {
        let sz = Sizes::of(kit);
        let paint = Paint::of(kit);
        let geo = Geometry::of(kit, &sz);
        let z = self.z;
        let scene = kit.ui.scene.clone();
        let root = scene.group(None, GroupPose { opacity: 0.0, ..GroupPose::IDENTITY }).map_err(other)?;
        let fade = scene.motion(0.0, MotionBounds::range(0.0, 1.0, Units::Progress)).map_err(other)?;
        root.bind(
            &fade,
            compositor_protocol::PoseBinding {
                values: [0.0, 1.0],
                from: GroupPose { opacity: 0.0, ..GroupPose::IDENTITY },
                to: GroupPose::IDENTITY,
                properties: compositor_protocol::PoseProperties::OPACITY,
            },
        )
        .map_err(other)?;
        let (scrim, bar, rail_pane, page_pane) = scene.adopting_view(&root, || -> std::io::Result<_> {
            let scrim = plate::shape(&kit.ui, Frame::new(0.0, 0.0, 1920.0, 1080.0), z, plate::solid(paint.scrim, 0.0));
            let rail_pane = Pane::new(kit, geo.rail, z + 2, PaneKind::Sheet, over_video);
            let page_pane = Pane::new(kit, geo.page, z + 2, PaneKind::Sheet, over_video);
            let bar = Bar::new(kit, engine, &paint, &sz, &geo, z, over_video)?;
            Ok((scrim, bar, rail_pane, page_pane))
        })?;
        let page = PageArt::new(&scene, &root, false)?;
        let built = Built {
            z,
            generation: kit.generation(),
            scale_bits: kit.text_scale.to_bits(),
            rail_plain: None,
            paint,
            sz,
            geo,
            root,
            fade,
            _scrim: scrim,
            bar,
            _rail_pane: rail_pane,
            _page_pane: page_pane,
            rail: None,
            page,
            outgoing: None,
            chevrons: None,
            sheets: Sheets::new(z + 100),
            over_video,
        };
        Ok(built)
    }

    /// The page: its head, its tabs and its rows, made again when what they are made of changed. From 100 Hz another page than the one on screen is made in the
    /// dark (`staging`): a few layers to a draw in a group that is inert, while the old page stays as it was, and shown whole on one frame when it is made and its
    /// textures have had [`STAGE_SETTLE_FRAMES`] to reach the compositor. Made and drawn in one frame, a page of 69-72 layers took 5.8-6.0 ms of the shell's
    /// thread and 9.1-9.9 ms of GPU at the set against a refresh of 8.3 ms, in the middle of the rail's motion.
    fn page(&mut self, kit: &mut Kit, engine: &mut Engine, page: &PageView, hover: Option<Id>, now: u64, now_ns: u64) -> std::io::Result<()> {
        let z = self.z;
        let scene = kit.ui.scene.clone();
        let sig = format!("{}|{}", page.id, page.tab);
        let settle = fill_gap_ms(kit) * STAGE_SETTLE_FRAMES;
        let b = self.built.as_mut().expect("built");
        let spare = kit.room();
        let staging = fill_cap(kit).is_some() && !self.reveal_wait && (b.outgoing.is_some() || (!b.page.sig.is_empty() && b.page.sig != sig && spare.layers >= STAGE_ROOM && spare.groups >= STAGE_GROUPS));
        if staging {
            if b.outgoing.is_none() {
                // the page on screen stays as it is, out of the engine's hands, until the new one is shown
                let dark = PageArt::new(&scene, &b.root, true)?;
                let shown = std::mem::replace(&mut b.page, dark);
                shown.retire(engine);
                b.outgoing = Some(shown);
            } else if !b.page.sig.is_empty() && b.page.sig != sig {
                // another page was named while this one was made: that one is made instead
                b.page.release(engine);
            }
        }
        let left = if staging || self.reveal_wait { share_left(kit, self.room_at) } else { None };
        let (sz, paint, geo) = (b.sz, b.paint, b.geo);
        // what the head, the tabs and the picture make of the draw's layers before the rows
        let mut made = 0usize;
        // the head
        let head_sig = format!("{}|{}|{}|{:?}|{}", page.title, page.subtitle, page.back.as_deref().unwrap_or(""), page.chip, page.id);
        if b.page.head.as_ref().is_none_or(|h| h.sig != head_sig) {
            engine.focus.unregister(Id(BACK_ID));
            let room = kit.ui.scene.layer_room();
            let head = scene.adopting_view(b.page.parent(&b.root), || Head::build(kit, engine, &paint, &sz, &geo, page, head_sig.clone(), z + 12))?;
            made += room.saturating_sub(kit.ui.scene.layer_room());
            b.page.head = Some(head);
        }
        let head_h = b.page.head.as_ref().map_or(0.0, |h| h.height);
        // the tabs
        let tabs_y = geo.content.y + head_h + sz.s4;
        let tab_h = if page.tabs.len() > 1 { tab_height(kit, &sz) } else { 0.0 };
        let after_tabs = if page.tabs.len() > 1 { tabs_y + tab_h + sz.s4 } else { geo.content.y + head_h + sz.s4 };
        if page.tabs.len() > 1 {
            let sig = format!("{}|{}|{}", page.id, page.tabs.join(","), tabs_y);
            if b.page.tabs.as_ref().is_none_or(|t| t.sig != sig) {
                let room = kit.ui.scene.layer_room();
                let tabs = scene.adopting_view(b.page.parent(&b.root), || Tabs::build(kit, engine, &paint, &sz, &geo, page, sig, tabs_y, z + 12))?;
                made += room.saturating_sub(kit.ui.scene.layer_room());
                b.page.tabs = Some(tabs);
            }
            if let Some(t) = &mut b.page.tabs {
                let focus = page.active && page.stop == StopView::Tabs;
                let hovered = hover.and_then(|h| h.0.checked_sub(TAB_ID)).filter(|i| (*i as usize) < page.tabs.len()).map(|i| i as usize);
                t.update(kit, engine, &paint, &sz, page.tab, focus, hovered);
            }
        } else {
            for i in 0..16 {
                engine.focus.unregister(Id(TAB_ID + i));
            }
            b.page.tabs = None;
        }
        // the picture over the rows, when the page has one: it stays while the rows scroll under it
        let list_y = match &page.figure {
            Some(fig) => {
                let fg = FigureGeo::of(kit, &sz, geo.content.x + sz.s6, after_tabs);
                let sig = format!("{}|{}", page.id, FigureArt::signature(kit, fig, &fg));
                if b.page.figure.as_ref().is_none_or(|f| f.sig() != sig) {
                    let room = kit.ui.scene.layer_room();
                    let art = scene.adopting_view(b.page.parent(&b.root), || FigureArt::new(kit, &paint, &sz, b.page.parent(&b.root), fg, fig, z + 14, sig.clone()))?;
                    made += room.saturating_sub(kit.ui.scene.layer_room());
                    b.page.figure = Some(art);
                }
                if let Some(f) = &mut b.page.figure {
                    f.update(kit, &paint, &sz, fig);
                }
                after_tabs + fg.height + sz.s4
            }
            None => {
                b.page.figure = None;
                after_tabs
            }
        };
        // the list: made again for another page or tab or head height
        let viewport = Frame::new(geo.content.x, list_y, geo.content.w, geo.content.bottom() - list_y);
        b.page.viewport = viewport;
        let key = format!("{}|{}|{}|{}", page.id, page.tab, list_y, viewport.h);
        if b.page.list.as_ref().is_none_or(|l| l.key() != key) {
            if let Some(l) = &mut b.page.list {
                l.release(engine);
            }
            let mut list = ListArt::new(kit, engine, Some(b.page.parent(&b.root)), key.clone(), (viewport.x, viewport.y), (viewport.w, viewport.h), REGION_PAGE, Scope::BASE, z + 20, list::ROW_ID, false)?;
            if let Some((saved_key, offset)) = self.saved_scroll.take() {
                if saved_key == key { list.restore_offset(offset); }
            }
            b.page.list = Some(list);
        }
        let stop = match page.stop {
            StopView::Row(i) => Some(i),
            _ => None,
        };
        let hovered = hover.and_then(|h| row_of(list::ROW_ID, page.rows.len(), h));
        let (hov_row, hov_card) = (hovered.map(|(r, _)| r), hovered.and_then(|(r, c)| c.map(|c| (r, c))));
        let focused = page.active && stop.is_some();
        if let Some(l) = &mut b.page.list {
            l.budget = left.map(|cap| cap.saturating_sub(made));
            l.apply(kit, engine, paint, &page.rows, stop, hov_row, page.seg, focused, now_ns, false)?;
            if let Some((r, c)) = hov_card {
                l.set_card_hover(r, Id(list::id_at(list::ROW_ID, r).0 + 1 + c as u32), true);
            }
        }
        b.page.sig = sig;
        if b.outgoing.is_some() {
            // whole and settled: the old page goes and the new one shows, on this frame and no other
            let whole = !b.page.list.as_ref().is_some_and(ListArt::pending);
            b.page.ready_at = whole.then(|| b.page.ready_at.unwrap_or(now + settle));
            if !staging || b.page.ready_at.is_some_and(|at| now >= at) {
                b.page.show();
                b.page.ready_at = None;
                b.outgoing = None;
            }
        }
        // the chevrons: more rows that way (of the page that is on screen)
        if b.outgoing.is_none() {
            let (above, below, zone) = b.page.list.as_ref().map_or((false, false, 0.0), |l| (l.more_above(), l.more_below(), if l.total() > viewport.h { sz.s6 } else { 0.0 }));
            let side = sz.s5.round() as u32;
            if b.chevrons.is_none() {
                let up = scene.adopting_view(&b.root, || make_chevron(kit, &paint, side, true, z + 24))?;
                let down = scene.adopting_view(&b.root, || make_chevron(kit, &paint, side, false, z + 24))?;
                if let (Some(u), Some(d)) = (up, down) {
                    b.chevrons = Some((u, d));
                }
            }
            if let Some((u, d)) = &b.chevrons {
                let x = viewport.x + ((viewport.w - side as f32) / 2.0).round();
                u.put(if above { Props::at(x, viewport.y + ((zone - side as f32) / 2.0).round()) } else { HIDDEN });
                d.put(if below { Props::at(x, viewport.bottom() - zone + ((zone - side as f32) / 2.0).round()) } else { HIDDEN });
            }
        }
        Ok(())
    }

    /// The engine's focus is where the model's is: the flowing lift shows the move.
    fn sync_focus(&mut self, kit: &mut Kit, engine: &mut Engine, view: &View, now_ns: u64) {
        let _ = kit;
        // a question over the page is a modal scope of its own
        let asking = matches!(view.sheet, Some(SheetView::Confirm { .. } | SheetView::Pick { .. }));
        if asking && engine.focus.modal() != Some(SHEET_SCOPE) {
            engine.focus.open_modal(SHEET_SCOPE);
        } else if !asking && engine.focus.modal() == Some(SHEET_SCOPE) {
            engine.focus.close_modal();
        }
        let target = match &view.sheet {
            Some(SheetView::Confirm { index, .. }) => Some(Id(SHEET_ID + *index as u32)),
            Some(SheetView::Pick { index, .. }) => Some(list::id_at(PICK_ID, *index)),
            _ => match view.zone {
                Zone::Rail => view.rail.iter().position(|r| r.focused).map(|i| list::id_at(RAIL_ID, i)),
                Zone::Page => view.page.as_ref().and_then(|p| match p.stop {
                    StopView::Tabs => Some(Id(TAB_ID + p.tab as u32)),
                    StopView::Row(i) => {
                        let id = list::id_at(list::ROW_ID, i);
                        Some(if p.rows.get(i).is_some_and(|r| r.kind == Kind::Cards) { Id(id.0 + 1 + p.seg as u32) } else { id })
                    }
                    StopView::None => None,
                }),
            },
        };
        match target {
            // Settings made or back with its focus set: the row is lifted with it, as a panel's first focus is, and what was lifted is put at
            // rest. Left to the spring, the rail's first row lifted for 450 ms (54 frames at 120 Hz) after the sheet was up, and the gate's walk
            // read the end of it beside its next key as a refresh missed.
            Some(id) if self.lift_at_once => {
                let from = engine.focus.current();
                if from == Some(id) || engine.focus.focus(id) {
                    self.lift_at_once = false;
                    if let Some(old) = from.filter(|old| *old != id) {
                        let _ = engine.flow.snap(old, false, now_ns);
                    }
                    let _ = engine.flow.snap(id, true, now_ns);
                }
            }
            Some(id) => {
                if engine.focus.current() != Some(id) {
                    engine.focus(id, now_ns);
                }
            }
            None => {
                if engine.focus.current().is_some() {
                    engine.clear(now_ns);
                }
            }
        }
    }

    // --------------------------------------------------------------------------------------------------------------- pointer

    /// One sample of the pointer: the cue follows it, a click is what OK would be. The targets of the clicks.
    pub fn pointer(&mut self, engine: &mut Engine, now_ns: u64, x: f32, y: f32, buttons: u32, visible: bool) -> Vec<Target> {
        let mut out = Vec::new();
        let rising = buttons & 1 != 0 && self.buttons & 1 == 0;
        let falling = buttons & 1 == 0 && self.buttons & 1 != 0;
        self.buttons = buttons;
        self.last_xy = (x, y);
        let (help_up, confirm) = match self.view.as_ref().and_then(|v| v.sheet.as_ref()) {
            Some(SheetView::Help { .. }) => (true, None),
            Some(SheetView::Confirm { .. } | SheetView::Pick { .. }) => (false, Some(())),
            _ => (false, None),
        };
        let gestures = self.pointer.sample(engine, now_ns, x, y, buttons, visible);
        let mut clicked = false;
        for g in gestures {
            match g {
                Gesture::Hover { to, .. } => self.hover = to,
                Gesture::Click(id) => {
                    clicked = true;
                    if help_up {
                        out.push(Target::Outside);
                    } else if let Some(t) = self.target_of(id, x, y) {
                        out.push(t);
                    }
                }
                Gesture::Down(id) => {
                    if let Some(b) = self.built.as_mut() {
                        b.sheets.set_pressed(id, true);
                    }
                }
                Gesture::Up(Some(id)) => {
                    if let Some(b) = self.built.as_mut() {
                        b.sheets.set_pressed(id, false);
                    }
                }
                Gesture::Up(None) => {}
            }
        }
        if !visible {
            self.hover = None;
        }
        if help_up && rising && !clicked {
            out.push(Target::Outside);
        } else if confirm.is_some() && falling && !clicked && self.view.is_some() {
            let on_card = self.built.as_ref().is_some_and(|b| b.sheets.card_contains(x, y));
            if !on_card {
                out.push(Target::Outside);
            }
        }
        out
    }

    /// A key of the remote: the cue goes with the pointer.
    pub fn key(&mut self, engine: &mut Engine) {
        self.pointer.key(engine);
        self.hover = None;
    }

    /// The cue's control, for the surface's own redraw.
    pub fn hovered(&self) -> Option<Id> {
        self.hover
    }

    /// What a click on the control `id` at (`x`, `y`) is, as the model takes it.
    fn target_of(&self, id: Id, x: f32, y: f32) -> Option<Target> {
        let view = self.view.as_ref()?;
        if let Some(SheetView::Pick { rows, .. }) = &view.sheet
            && let Some((i, _)) = row_of(PICK_ID, rows.len(), id)
        {
            return Some(Target::Pick(i));
        }
        if let Some(k) = id.0.checked_sub(SHEET_ID).filter(|k| *k < 8) {
            return Some(Target::Answer(k as usize));
        }
        if id.0 == BACK_ID || id.0 == BAR_BACK_ID {
            return Some(Target::Back);
        }
        if let Some(t) = id.0.checked_sub(TAB_ID).filter(|t| (*t as usize) < 16) {
            return Some(Target::Tab(t as usize));
        }
        if let Some((i, _)) = row_of(RAIL_ID, view.rail.len(), id) {
            return Some(Target::Rail(i));
        }
        let page = view.page.as_ref()?;
        let (i, card) = row_of(list::ROW_ID, page.rows.len(), id)?;
        let row = page.rows.get(i)?;
        let b = self.built.as_ref()?;
        let (_, control, info) = b.page.list.as_ref()?.control_of(i)?;
        if info.is_some_and(|f| f.contains(x, y)) {
            return Some(Target::Info(row.id.clone()));
        }
        match row.kind {
            Kind::Cards if row.id == "picture.pictureMode" => {
                let index = card?;
                let ops = (row.act.as_ref()?)(Arg::Index(index));
                ops.into_iter().find_map(|op| match op {
                    Op::Lg { ds, value, .. } if ds == "picture.pictureMode" => Some(Target::PictureCard { index, value }),
                    _ => None,
                })
            }
            Kind::Cards => Some(Target::Row { id: row.id.clone(), seg: card, value: None }),
            Kind::Seg => {
                let c = control?;
                let seg = if c.contains(x, y) { b.page.list.as_ref()?.art(i).and_then(|art| art.segment_at(x - c.x)) } else { None };
                Some(Target::Row { id: row.id.clone(), seg: Some(seg.unwrap_or(0)), value: None })
            }
            Kind::Slider => {
                let c = control?;
                let value = c.contains(x, y).then(|| {
                    let f = ((x - c.x) / c.w).clamp(0.0, 1.0) as f64;
                    let raw = row.min + f * (row.max - row.min);
                    let step = if row.step > 0.0 { row.step } else { 1.0 };
                    (((raw - row.min) / step).round() * step + row.min).clamp(row.min, row.max)
                });
                Some(Target::Row { id: row.id.clone(), seg: None, value })
            }
            _ => Some(Target::Row { id: row.id.clone(), seg: None, value: None }),
        }
    }

    /// Describes what is on screen to the layout lint: the three panes, the words of the rows in view (the rail's and the page's), the
    /// picture's caption and the picker's strip.
    pub fn feed_lint(&self, kit: &mut Kit, lint: &mut crate::kit::lint::Lint) {
        let (Some(b), Some(view)) = (&self.built, &self.view) else { return };
        let paint = b.paint;
        lint.panel("settings bar", b.geo.bar, paint.sheet, true);
        let rail = lint.panel("settings rail", b.geo.rail, paint.sheet, true);
        let page = lint.panel("settings page", b.geo.page, paint.sheet, true);
        if let Some(l) = &b.rail {
            let rows: Vec<super::row::Row> = view.rail.iter().map(|r| super::row::Row::link(&r.id).icon(&r.icon).label(&r.title).detail(&r.summary).chevron(false)).collect();
            l.feed_lint(kit, &paint, &rows, lint, rail);
        }
        // while a page is made in the dark the model's rows are the new page's, and the old page is what is on screen
        if b.outgoing.is_none()
            && let (Some(l), Some(p)) = (&b.page.list, &view.page)
        {
            l.feed_lint(kit, &paint, &p.rows, lint, page);
        }
        if let Some(f) = &b.outgoing.as_ref().unwrap_or(&b.page).figure {
            for (name, frame) in f.frames() {
                lint.panel(&format!("figure {name}"), frame, compositor_protocol::Rgba(0, 0, 0, 0), true);
            }
        }
        if let Some(r) = b.sheets.strip_frame() {
            lint.panel("picker strip", r, compositor_protocol::Rgba(0, 0, 0, 0), true);
        }
    }

    /// Where things are on the screen, for the host's checks and the lint.
    pub fn frames(&self) -> Vec<(String, Frame)> {
        let mut out = Vec::new();
        if let Some(b) = &self.built {
            out.push(("bar".into(), b.geo.bar));
            out.push(("rail".into(), b.geo.rail));
            out.push(("page".into(), b.geo.page));
            if let Some(l) = &b.outgoing.as_ref().unwrap_or(&b.page).list {
                for (i, id) in l.ids().iter().enumerate() {
                    if let Some(f) = l.frame_of(i) {
                        out.push((format!("row:{id}"), f));
                    }
                }
            }
        }
        out
    }
}


fn make_chevron(kit: &mut Kit, paint: &Paint, side: u32, up: bool, z: i32) -> std::io::Result<Option<ImageLayer>> {
    let Some(mut px) = kit.icons.draw("chevron-down", side, paint.ink3) else { return Ok(None) };
    if up {
        let row = side as usize * 4;
        for y in 0..side as usize / 2 {
            let (a, b) = (y * row, (side as usize - 1 - y) * row);
            for x in 0..row {
                px.swap(a + x, b + x);
            }
        }
    }
    let mut layer = kit.ui.scene.image(side, side, z, HIDDEN)?;
    layer.pixels_mut().copy_from_slice(&px);
    layer.damage(None);
    Ok(Some(layer))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::view::Bar;

    fn page(id: &str) -> PageView {
        PageView {
            id: id.into(),
            title: String::new(),
            subtitle: String::new(),
            back: None,
            chip: None,
            tabs: Vec::new(),
            tab: 0,
            rows: Vec::new(),
            stop: StopView::None,
            seg: 0,
            active: false,
            figure: None,
        }
    }

    fn view(zone: Zone) -> View {
        View { open: true, zone, bar: Bar { title: String::new(), clock: String::new(), wired: false, link: false }, rail: Vec::new(), page: None, sheet: None, hints: Vec::new() }
    }
    #[test]
    fn settings_promotion_opening_reaches_full_opacity() {
        for hz in [100.0, 120.0] {
            let (_h, mut kit) = crate::kit::testkit::kit(1.0);
            kit.refresh_hz = 60.0;
            let mut engine = Engine::new(&kit).unwrap();
            let mut surface = SettingsSurface::new(0);
            let screen = view(Zone::Rail);
            let before = kit.ui.scene.now_ns();
            surface.apply(&mut kit, &mut engine, &screen, false, 1_000, before).unwrap();
            let fade = &surface.built.as_ref().unwrap().fade;
            assert!(fade.value_at(before) < 0.001, "manual 60 Hz starts transparent");
            assert!(fade.value_at(kit.ui.scene.now_ns() + 2_000_000_000) > 0.999, "the opening fade reaches full opacity");
            kit.refresh_hz = hz;
            let now_ns = kit.ui.scene.now_ns();
            surface.apply(&mut kit, &mut engine, &screen, false, 1_010, now_ns).unwrap();
            assert!(surface.built.as_ref().unwrap().fade.value() > 0.999, "promotion finishes opening immediately");
        }
    }

    fn reopen_during_fade(promote: bool) {
        let (_h, mut kit) = crate::kit::testkit::kit(1.0);
        kit.refresh_hz = 60.0;
        let mut engine = Engine::new(&kit).unwrap();
        let mut surface = SettingsSurface::new(0);
        let mut screen = view(Zone::Rail);
        let now_ns = kit.ui.scene.now_ns();
        assert!(surface.apply(&mut kit, &mut engine, &screen, false, 1_000, now_ns).unwrap());
        screen.open = false;
        let now_ns = kit.ui.scene.now_ns();
        assert!(surface.apply(&mut kit, &mut engine, &screen, false, 1_010, now_ns).unwrap());
        assert!(surface.closing_at.is_some());
        let end_ns = kit.ui.scene.now_ns() + 2_000_000_000;
        assert!(surface.built.as_ref().unwrap().fade.value_at(end_ns) < 0.001, "the closing fade reaches transparent");
        screen.open = true;
        let now_ns = kit.ui.scene.now_ns();
        assert!(surface.apply(&mut kit, &mut engine, &screen, false, 1_020, now_ns).unwrap());
        if promote {
            kit.refresh_hz = 120.0;
            let now_ns = kit.ui.scene.now_ns();
            assert!(surface.apply(&mut kit, &mut engine, &screen, false, 1_030, now_ns).unwrap());
        }
        let built = surface.built.as_ref().unwrap();
        assert!(surface.closing_at.is_none());
        let end_ns = kit.ui.scene.now_ns() + 2_000_000_000;
        assert!(built.fade.value_at(end_ns) > 0.999, "the reopened surface reaches full opacity");
        if promote {
            assert!(built.fade.value() > 0.999, "promotion settles the reopened surface immediately");
        }
    }

    #[test]
    fn settings_reopen_during_fade_at_manual_60_reaches_full_opacity() {
        reopen_during_fade(false);
    }

    #[test]
    fn settings_reopen_during_fade_then_promote_reaches_full_opacity() {
        reopen_during_fade(true);
    }
    /// Round 22's 120 Hz ring: 60 of a Settings walk's 64 missed refreshes were the steps of the rail, each a page of a hundred layers made and drawn new.
    #[test]
    fn a_page_waits_for_a_rail_that_is_walking_and_not_for_the_first_step_or_a_step_into_the_page() {
        let mut s = SettingsSurface::new(0);
        s.page_shown = Some("picture".into());
        s.page_named = Some(("picture".into(), 1_000, false));
        // the first step after a rest: its page at once
        assert!(!s.page_waits(&view(Zone::Rail), &page("sound"), 1_300));
        s.page_shown = Some("sound".into());
        // the steps that follow within 200 ms of the one before wait for the rail to rest, and each moves the end of the rest on: at the gate's
        // pace (a step every 110 ms) no page is made while the walk goes on, however long it is
        for (i, id) in ["inputs", "network", "ambient", "home"].into_iter().enumerate() {
            let at = 1_410 + 110 * i as u64;
            assert!(s.page_waits(&view(Zone::Rail), &page(id), at), "{id}");
            assert_eq!(s.page_due, Some(at + RAIL_REST_MS));
        }
        assert_eq!(s.due_at(), Some(1_740 + RAIL_REST_MS), "a tick of its own for the page");
        // the rail has rested: the page it came to is made
        assert!(!s.page_waits(&view(Zone::Rail), &page("home"), 1_740 + RAIL_REST_MS));
        assert_eq!(s.page_due, None);
        s.page_shown = Some("home".into());
        // a step into the page is a choice of it: at once, and so is a step of the rail long after the one before
        assert!(!s.page_waits(&view(Zone::Page), &page("ambient"), 1_900));
        s.page_shown = Some("ambient".into());
        assert!(!s.page_waits(&view(Zone::Rail), &page("remote"), 2_300));
        // the page on screen is the one named: nothing waits
        s.page_shown = Some("remote".into());
        assert!(!s.page_waits(&view(Zone::Rail), &page("remote"), 2_350));
    }

    #[test]
    fn the_wait_for_the_rail_is_a_tick_that_asks_for_a_frame_once() {
        let mut s = SettingsSurface::new(0);
        s.page_due = Some(2_000);
        assert_eq!(s.due_at(), Some(2_000));
        assert!(!s.page_tick(1_999));
        assert!(s.page_tick(2_000), "the frame that makes the page");
        assert!(!s.page_tick(2_001));
        assert_eq!(s.due_at(), None);
    }

    /// What the surface has made of its rail and of its page's rows when it has done filling them, the draws that took, and the most layers a draw made.
    fn filled(hz: f32) -> ((usize, usize), usize, usize) {
        use crate::settings::row::Row;
        use crate::settings::view::RailRow;
        let (_h, mut kit) = crate::kit::testkit::kit(1.0);
        kit.refresh_hz = hz;
        let mut engine = Engine::new(&kit).unwrap();
        let mut surface = SettingsSurface::new(0);
        let mut screen = view(Zone::Page);
        screen.rail = (0..9).map(|i| RailRow { id: format!("r{i}"), title: format!("Section {i}"), icon: "settings".into(), summary: "what it holds".into(), selected: i == 0, focused: false }).collect();
        let mut on = page("system");
        on.rows = (0..14).map(|i| Row::toggle(&format!("t{i}")).label(&format!("Switch {i}"))).collect();
        on.active = true;
        on.stop = StopView::Row(0);
        screen.page = Some(on);
        let (mut now, mut draws, mut most) = (1_000u64, 0, 0);
        loop {
            let layers = kit.ui.scene.live_layers();
            let now_ns = kit.ui.scene.now_ns();
            surface.apply(&mut kit, &mut engine, &screen, false, now, now_ns).unwrap();
            most = most.max(kit.ui.scene.live_layers() - layers);
            draws += 1;
            let Some(due) = surface.due_at() else { break };
            now = due;
            assert!(surface.tick(&mut engine, now), "a frame is asked for");
            assert!(draws < 40, "it ends");
        }
        let b = surface.built.as_ref().unwrap();
        ((b.rail.as_ref().unwrap().built(), b.page.list.as_ref().unwrap().built()), draws, most)
    }

    #[test]
    fn from_100_hz_a_rail_and_a_page_made_new_are_made_a_few_layers_to_a_draw_and_end_the_same_as_made_whole() {
        let (whole, whole_draws, whole_most) = filled(60.0);
        assert_eq!(whole_draws, 1, "at 60 Hz a draw makes all of it");
        let (spread, draws, most) = filled(120.0);
        assert_eq!(spread, whole, "the same rail and rows in the end");
        assert!(draws > 2, "spread over draws: {draws}");
        assert!(most < whole_most / 2, "a draw makes far fewer layers than all of them at once ({most} of {whole_most})");
        let (_h, mut kit) = crate::kit::testkit::kit(1.0);
        assert_eq!(fill_cap(&kit), None, "no cap at 60 Hz");
        kit.refresh_hz = 120.0;
        assert_eq!(fill_cap(&kit), Some(FILL_LAYERS_120));
        kit.refresh_hz = 240.0;
        assert_eq!(fill_cap(&kit), Some(FILL_LAYERS_120 / 2), "a share of the refresh");
    }

    /// A page of every kind of row the pages use, values included.
    fn rows_of(tag: &str, n: usize) -> Vec<crate::settings::row::Row> {
        use crate::settings::row::Row;
        (0..n)
            .map(|i| match i % 4 {
                0 => Row::toggle(&format!("{tag}t{i}")).label(&format!("{tag} switch {i}")),
                1 => Row::link(&format!("{tag}v{i}")).icon("settings").label(&format!("{tag} value {i}")).value("Connected"),
                2 => Row::link(&format!("{tag}l{i}")).label(&format!("{tag} link {i}")).detail("what it holds"),
                _ => Row::action(&format!("{tag}a{i}"), "Run").label(&format!("{tag} action {i}")),
            })
            .collect()
    }

    fn screen_of(page_id: &str, rows: usize, stop: usize) -> View {
        use crate::settings::view::RailRow;
        let mut screen = view(Zone::Page);
        screen.rail = (0..9).map(|i| RailRow { id: format!("r{i}"), title: format!("Section {i}"), icon: "settings".into(), summary: "what it holds".into(), selected: i == 0, focused: false }).collect();
        let mut on = page(page_id);
        on.title = page_id.into();
        on.rows = rows_of(page_id, rows);
        on.active = true;
        on.stop = StopView::Row(stop);
        screen.page = Some(on);
        screen
    }

    /// Draws until nothing waits; each draw's (rows of the page made, opacity of the whole of Settings).
    fn open_draws(kit: &mut Kit, engine: &mut Engine, surface: &mut SettingsSurface, screen: &View) -> Vec<(usize, f32)> {
        let (mut now, mut seen) = (1_000u64, Vec::new());
        loop {
            let now_ns = kit.ui.scene.now_ns();
            surface.apply(kit, engine, screen, false, now, now_ns).unwrap();
            let b = surface.built.as_ref().unwrap();
            seen.push((surface.row_count_built(), b.fade.value()));
            let Some(due) = surface.due_at() else { return seen };
            now = due;
            surface.tick(engine, now);
            assert!(seen.len() < 40, "it ends");
        }
    }

    /// The nine sections with a live line each fit the rail's list at 100% and 200% text: the rail never scrolls.
    #[test]
    fn the_nine_sections_fit_the_rail_without_scrolling() {
        use crate::settings::pages::sections::SECTIONS;
        use crate::settings::view::RailRow;
        for scale in [1.0, 2.0] {
            let (_h, mut kit) = crate::kit::testkit::kit(scale);
            kit.refresh_hz = 120.0;
            let mut engine = Engine::new(&kit).unwrap();
            let mut surface = SettingsSurface::new(0);
            let mut screen = view(Zone::Rail);
            screen.rail = SECTIONS
                .iter()
                .enumerate()
                .map(|(i, s)| RailRow { id: s.id.into(), title: s.title.into(), icon: s.icon.into(), summary: "Eco, 3 plugins on".into(), selected: i == 0, focused: i == 0 })
                .collect();
            open_draws(&mut kit, &mut engine, &mut surface, &screen);
            let rail = surface.built.as_ref().unwrap().rail.as_ref().unwrap();
            assert!(rail.total() <= rail.size.1, "{scale}x: the rail's rows are {} tall in a list {} tall", rail.total(), rail.size.1);
            let sz = Sizes::of(&kit);
            let list = Geometry::of(&mut kit, &sz).rail_list;
            for r in &screen.rail {
                let row = crate::settings::row::Row::link(&r.id).icon(&r.icon).label(&r.title).chevron(false);
                assert_eq!(layout::measure_row(&mut kit, &row, list.w).label.len(), 1, "{scale}x: {} is one line", r.title);
            }
        }
    }

    /// The first open at 120 Hz makes the rail and the page a few layers to a draw; no frame may show them half made.
    #[test]
    fn the_first_open_shows_nothing_until_the_rail_and_the_page_are_whole_and_then_all_of_it() {
        let (_h, mut kit) = crate::kit::testkit::kit(1.0);
        kit.refresh_hz = 120.0;
        let mut engine = Engine::new(&kit).unwrap();
        let mut surface = SettingsSurface::new(0);
        let seen = open_draws(&mut kit, &mut engine, &mut surface, &screen_of("system", 10, 0));
        assert!(seen.len() > 2, "made over several draws: {seen:?}");
        let (last, early) = seen.split_last().unwrap();
        assert_eq!(last.0, 10, "every row is made at the frame that shows it");
        assert!(last.1 > 0.999, "shown on that frame");
        assert!(early.iter().all(|(_, shown)| *shown < 0.001), "transparent on every frame before it: {seen:?}");
    }

    /// What a draw leaves of the page: the page on screen (the one being replaced while another is made), whether the page the model names is made and
    /// hidden, the rows made of the page named, and the rows of the page on screen.
    fn page_now(surface: &SettingsSurface) -> (String, bool, usize, usize) {
        let b = surface.built.as_ref().unwrap();
        let shown = b.outgoing.as_ref().unwrap_or(&b.page);
        (shown.sig.clone(), b.outgoing.is_some() && b.page.group.as_ref().is_some_and(Group::is_inert), surface.row_count_built(), shown.list.as_ref().map_or(0, ListArt::built))
    }

    type Draw = ((String, bool, usize, usize), u64, Vec<compositor_protocol::Request>);

    /// Draws `screen` from `now` and at every time Settings asks to be drawn again until nothing waits: each draw's page state, its time and what it sent.
    fn draws_until_quiet(h: &mut ui::testing::Harness, kit: &mut Kit, engine: &mut Engine, surface: &mut SettingsSurface, screen: &View, mut now: u64) -> Vec<Draw> {
        let mut seen = Vec::new();
        loop {
            let now_ns = kit.ui.scene.now_ns();
            surface.apply(kit, engine, screen, false, now, now_ns).unwrap();
            seen.push((page_now(surface), now, h.commit()));
            let Some(due) = surface.due_at() else { return seen };
            now = due;
            surface.tick(engine, now);
            assert!(seen.len() < 40, "it ends");
        }
    }

    /// A page chosen while Settings is up is made in the dark beside the page on screen, a few layers to a draw, and shown whole on one frame that makes
    /// nothing: no frame holds a blank body or half its rows, and the page on screen is not touched while the other is made.
    #[test]
    fn a_page_chosen_while_settings_is_up_is_made_in_the_dark_and_shown_whole_on_one_frame_that_makes_nothing() {
        use compositor_protocol::Request;
        let (mut h, mut kit) = crate::kit::testkit::kit(1.0);
        kit.refresh_hz = 120.0;
        let mut engine = Engine::new(&kit).unwrap();
        let mut surface = SettingsSurface::new(0);
        open_draws(&mut kit, &mut engine, &mut surface, &screen_of("system", 10, 0));
        h.commit();
        let mut now = 10_000;
        for (id, rows, before, before_rows) in [("sound", 8, "system", 10), ("network", 10, "sound", 8), ("system", 9, "network", 10)] {
            let seen = draws_until_quiet(&mut h, &mut kit, &mut engine, &mut surface, &screen_of(id, rows, 0), now);
            let (last, early) = seen.split_last().unwrap();
            assert!(early.len() > 1, "{id}: made over several draws: {:?}", seen.iter().map(|d| (&d.0, d.1)).collect::<Vec<_>>());
            for (state, ..) in early {
                assert_eq!((state.0.as_str(), state.1, state.3), (format!("{before}|0").as_str(), true, before_rows), "{id}: the old page as it was, the new one hidden");
            }
            let (state, at, sent) = last;
            assert_eq!((state.0.as_str(), state.1, state.2, state.3), (format!("{id}|0").as_str(), false, rows, rows), "{id}: whole on the frame that shows it");
            assert!(!sent.iter().any(|r| matches!(r, Request::Create { .. } | Request::GroupCreate { .. } | Request::Damage { .. })), "{id}: nothing is made for it: {sent:?}");
            let whole_at = early.iter().find(|d| d.0.2 == rows).map(|d| d.1).expect("whole before it shows");
            assert!(*at >= whole_at + fill_gap_ms(&kit) * STAGE_SETTLE_FRAMES, "{id}: shown when its textures have had the time");
            now = at + 1_000;
        }
    }

    /// A page named while another is made in the dark is made instead: no frame shows the one given up.
    #[test]
    fn a_page_named_while_another_is_made_in_the_dark_is_made_instead_and_the_first_is_never_shown() {
        let (mut h, mut kit) = crate::kit::testkit::kit(1.0);
        kit.refresh_hz = 120.0;
        let mut engine = Engine::new(&kit).unwrap();
        let mut surface = SettingsSurface::new(0);
        open_draws(&mut kit, &mut engine, &mut surface, &screen_of("system", 10, 0));
        let now_ns = kit.ui.scene.now_ns();
        surface.apply(&mut kit, &mut engine, &screen_of("sound", 8, 0), false, 10_000, now_ns).unwrap();
        let (shown, hidden, made, _) = page_now(&surface);
        assert_eq!((shown.as_str(), hidden, made < 8), ("system|0", true, true), "the first of its draws");
        let seen = draws_until_quiet(&mut h, &mut kit, &mut engine, &mut surface, &screen_of("network", 10, 0), 10_009);
        assert!(seen.iter().all(|d| d.0.0 != "sound|0"), "the page given up is never on screen");
        assert_eq!(seen.last().map(|d| d.0.clone()), Some(("network|0".to_string(), false, 10, 10)));
    }

    /// The page made in the dark for a step of the rail's walk is given up when the next step comes at the walk's pace, and the page the rail rests on is
    /// made after.
    #[test]
    fn a_page_made_in_the_dark_for_a_step_of_a_walk_is_given_up_at_the_next_step_and_the_page_the_rail_rests_on_is_made() {
        let (mut h, mut kit) = crate::kit::testkit::kit(1.0);
        kit.refresh_hz = 120.0;
        let mut engine = Engine::new(&kit).unwrap();
        let mut surface = SettingsSurface::new(0);
        let rail = |id: &str, rows: usize| {
            let mut screen = screen_of(id, rows, 0);
            screen.zone = Zone::Rail;
            screen
        };
        open_draws(&mut kit, &mut engine, &mut surface, &rail("system", 10));
        // the first step after a rest: its page at once, in the dark
        let now_ns = kit.ui.scene.now_ns();
        surface.apply(&mut kit, &mut engine, &rail("sound", 8), false, 10_000, now_ns).unwrap();
        assert!(page_now(&surface).1, "made in the dark");
        // the next step, at the pace of a walk: the page of the first is given up and none is made until the rail rests
        surface.apply(&mut kit, &mut engine, &rail("network", 10), false, 10_110, now_ns).unwrap();
        assert_eq!(page_now(&surface), ("system|0".to_string(), true, 0, 10));
        assert_eq!(surface.due_at(), Some(10_110 + RAIL_REST_MS));
        let seen = draws_until_quiet(&mut h, &mut kit, &mut engine, &mut surface, &rail("network", 10), 10_110 + RAIL_REST_MS);
        assert_eq!(seen.last().map(|d| d.0.clone()), Some(("network|0".to_string(), false, 10, 10)));
    }

    /// Below 100 Hz a page chosen while Settings is up is made whole in one draw, where the other stood.
    #[test]
    fn below_100_hz_a_page_chosen_while_settings_is_up_is_made_whole_in_one_draw() {
        let (_h, mut kit) = crate::kit::testkit::kit(1.0);
        kit.refresh_hz = 60.0;
        let mut engine = Engine::new(&kit).unwrap();
        let mut surface = SettingsSurface::new(0);
        open_draws(&mut kit, &mut engine, &mut surface, &screen_of("system", 10, 0));
        for (id, rows) in [("sound", 8), ("network", 10), ("system", 9)] {
            let now_ns = kit.ui.scene.now_ns();
            surface.apply(&mut kit, &mut engine, &screen_of(id, rows, 0), false, 10_000, now_ns).unwrap();
            assert_eq!(page_now(&surface), (format!("{id}|0"), false, rows, rows), "{id}: every row in this draw");
            assert_eq!(surface.due_at(), None, "{id}: nothing is left to make");
        }
    }

    /// With too little room in the scene's layers for two pages, a page chosen while Settings is up is made where the other stands.
    #[test]
    fn with_too_little_room_for_two_pages_a_page_is_made_where_the_other_stands() {
        let (_h, mut kit) = crate::kit::testkit::kit(1.0);
        kit.refresh_hz = 120.0;
        let mut engine = Engine::new(&kit).unwrap();
        let mut surface = SettingsSurface::new(0);
        open_draws(&mut kit, &mut engine, &mut surface, &screen_of("system", 10, 0));
        let spare = kit.ui.scene.layer_room().saturating_sub(STAGE_ROOM - 1);
        let _held: Vec<_> = (0..spare).map(|_| plate::shape(&kit.ui, Frame::new(0.0, 0.0, 1.0, 1.0), 0, plate::solid(compositor_protocol::Rgba(0, 0, 0, 0), 0.0))).collect();
        assert_eq!(kit.ui.scene.layer_room(), STAGE_ROOM - 1);
        let now_ns = kit.ui.scene.now_ns();
        surface.apply(&mut kit, &mut engine, &screen_of("sound", 8, 0), false, 10_000, now_ns).unwrap();
        assert_eq!(page_now(&surface), ("sound|0".to_string(), false, 8, 8));
        assert_eq!(surface.due_at(), None);
    }

    /// A draw of a view that did not change tells the compositor nothing, and a focus move re-shapes no text.
    #[test]
    fn a_frame_after_an_unchanged_one_changes_nothing_and_a_focus_move_shapes_no_text() {
        use compositor_protocol::Request;
        let (mut h, mut kit) = crate::kit::testkit::kit(1.0);
        kit.refresh_hz = 120.0;
        let mut engine = Engine::new(&kit).unwrap();
        let mut surface = SettingsSurface::new(0);
        open_draws(&mut kit, &mut engine, &mut surface, &screen_of("system", 10, 0));
        h.commit();
        // a spring that comes to rest tells the compositor once, whenever the clock gets there: that is not a change of the picture
        let changes = |sent: &[Request]| sent.iter().filter(|r| !matches!(r, Request::Commit { .. } | Request::Stats | Request::MotionSettle { .. })).count();
        let glyphs = |sent: &[Request]| sent.iter().filter(|r| matches!(r, Request::SetGlyphs { .. } | Request::Create { content: compositor_protocol::Content::Glyphs(_), .. })).count();
        let still = screen_of("system", 10, 0);
        let now_ns = kit.ui.scene.now_ns();
        surface.apply(&mut kit, &mut engine, &still, false, 20_000, now_ns).unwrap();
        let sent = h.commit();
        assert_eq!(changes(&sent), 0, "an unchanged view: {sent:?}");
        for stop in [1, 2, 3, 2] {
            let now_ns = kit.ui.scene.now_ns();
            surface.apply(&mut kit, &mut engine, &screen_of("system", 10, stop), false, 20_100, now_ns).unwrap();
            let sent = h.commit();
            assert_eq!(glyphs(&sent), 0, "focus on row {stop} shapes no text");
        }
    }
}
