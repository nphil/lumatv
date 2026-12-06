//! Home's model (`LumaHome.qml`'s logic, pure): the merged theme and layout, the feeds the cards read, the dock, the focus (the kit's
//! [`Focus`] registry over the status bar, the cards and the dock, with the layers that open over Home as modal scopes), the keys (OK on
//! release, a hold for a tile's options or the layout editor, Back one step at a time, a digit opens a dock tile), the pointer (hover
//! is a cue, a click selects), and what Home asks the host for: luna calls (the launch points, launches), the files (`layout.json`,
//! `theme.json`, `tint.json` read every two seconds and written by the editor), the helper (a profile switch, a card's action).

use super::apps::Apps;
use super::dashboard;
use super::dock::{APPS_TILE, Dock};
use super::editor::{Editor, EditorOut, Popup, Target};
use super::grid::{self, Entry, Rect};
use super::picker::{Picker, PickerOut};
use super::radar_zoom::{KEY_STEP, WHEEL_STEP};
use super::popover::{self, Done, Popover};
use super::search::{Search, SearchOut};
use super::strip::{self, Rotor, Unread};
use super::onhome::layout::Metrics;
use super::onhome::smart::{Out as SmartOut, Smart};
use super::wallvideo::{Ctx, WallVideo};
use crate::kit::focus::{Dir, Focus, Id, Moved, Region, Scope};
use crate::kit::screen::{Effect, Input};
use crate::panels::hub;
use crate::system::extras::{Intent, Note, Page, Pick, Tile};
use serde_json::{Value, json};

pub const STATUS: Region = Region(1);
pub const WIDGETS: Region = Region(2);
pub const DOCK: Region = Region(3);
pub const STATUS_ID: u32 = 100;
/// How far the status bar's buttons are from the pill's ends and edges: half of what the pill is taller than a button, so that every button is concentric with the pill's cap.
pub const STATUS_INSET: f32 = 6.0;

/// What a button of the status bar is for. The bar reads left to right in this order, and a change of it is a wider gap: the actions the owner
/// takes, then who is watching. Read-only indicators would come before both; the bar has none (the clock is a card, the network and the receiver
/// are Quick Settings', the volume and the mute are the overlays').
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Purpose {
    Action,
    Identity,
}

impl Purpose {
    /// The purpose of the button of layout type `kind`.
    pub fn of(kind: &str) -> Self {
        if kind == "profile" { Purpose::Identity } else { Purpose::Action }
    }
}

/// The type of a status bar item of the layout (`profile`, `notifications`, `settings`, `search`, `cameras`).
fn kind_of(item: &Value) -> &str {
    item.get("type").and_then(Value::as_str).unwrap_or("")
}

/// The question over Home: the two answers' focus ids and region.
pub const CONFIRM_ID: u32 = 960;
pub const CONFIRM_REGION: Region = Region(31);
/// The question's answers, the safe one first, and whether the answer is drawn as danger.
pub const CONFIRM_ANSWERS: [(&str, bool); 2] = [("Keep it", false), ("Uninstall", true)];
pub const CONFIRM_BODY: &str = "The app and its data on this TV are removed. It can be installed again from where it came from.";
pub const WIDGET_ID: u32 = 200;
/// The id of the Smart home card's state the Add widget gallery draws.
pub const ADD_SMART: &str = "add-widget";
pub const DOCK_ID: u32 = 300;
pub const DOCK_MAX: u32 = 60;
/// The dock card's own lift id, the one past the tiles' ids: the card lifts like a widget while the focus is on any of its tiles (`HomeSurface::update_focus`).
pub const DOCK_CARD: u32 = DOCK_ID + DOCK_MAX;

pub const SCOPE_APPS: Scope = Scope(1);
pub const SCOPE_SEARCH: Scope = Scope(2);
pub const SCOPE_EDIT: Scope = Scope(3);
pub const SCOPE_PICKER: Scope = Scope(4);
pub const SCOPE_MENU: Scope = Scope(6);
pub const SCOPE_CONFIRM: Scope = Scope(7);
pub const SCOPE_WEATHER: Scope = Scope(8);
pub const SCOPE_ONHOME: Scope = Scope(9);
pub const SCOPE_CALENDAR: Scope = Scope(10);
pub const SCOPE_CLOCK: Scope = Scope(12);
pub const CLOCK_REGION: Region = Region(32);

/// The luna tags Home calls with.
pub const LP_TAG: u64 = 300;
pub const LP_FALLBACK_TAG: u64 = 301;
pub const LAUNCH_TAG: u64 = 302;
/// The file reads.
pub const THEME_TAG: u64 = 310;
/// The write of what the status bar's settings popover changed (`wallpaperMotion`).
pub const POPOVER_TAG: u64 = 314;
pub const LAYOUT_TAG: u64 = 311;
/// What the shell answers a poll of the theme or the layout with when the file is as it was last read (the HTTP status's meaning).
pub const NOT_MODIFIED: u16 = 304;
pub const TINT_TAG: u64 = 312;
pub const SWITCH_TAG: u64 = 320;
/// The answer of a control of a smart-home tile (`POST /v1/onhome/act`).
pub const ONHOME_TAG: u64 = 330;
/// The read of the token the helper keeps for the shell to unlock with (`onhome/shell.json`), asked only after the person pressed Unlock.
pub const UNLOCK_TAG: u64 = 331;
/// The answer of a change of the profile's arrangement (`POST /v1/onhome/arrange`: pin, place, hide, size, room).
pub const ARRANGE_TAG: u64 = 332;
/// The read of a sensor's history (`GET /v1/onhome/history`).
pub const HISTORY_TAG: u64 = 333;
/// The history a sensor's card draws its trend or chart from (`GET /v1/onhome/history`, 24 h), asked for each card without a sheet.
pub const SERIES_TAG: u64 = 334;
/// The answers of the controls an item sends: the number says which, so that a refusal takes back that item's state and no other's.
pub const ACT_TAG: u64 = 3_300_000;
/// The read of the profile kept from the last time the helper answered (`last-profile.json`).
pub const KEPT_PROFILE_TAG: u64 = 322;
/// The write of Quick Access's choice (`remote.quickAccess`).
pub const ACCESS_TAG: u64 = 313;
/// The write of the top bar's choices made in the editor's pop-up (`layout.statusBar`).
pub const EDIT_THEME_TAG: u64 = 315;
const DASHBOARD_TAG_START: u64 = 0x4442_0000;

const POLL_MS: u64 = 2000;
const APP_MGR: &str = "luna://com.webos.applicationManager";
const HLP: &str = "luna://com.webos.service.homelaunchpoints";

/// What is open over Home.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    None,
    Apps,
    Search,
    Edit,
    Picker,
    /// The options of a tile (`docs/mocks/16-context-menu`): the sheet of [`Home::menu_spec`].
    Menu,
    /// The question that follows Uninstall (`panels/Confirm.qml`): Keep it, the safe answer and the one Back gives, or Uninstall.
    Confirm,
    /// The status bar's settings popover: the wallpaper's motion in live rows ([`super::popover`]).
    Popover,
    /// The full weather view ([`super::weather_view`]): OK on the weather card.
    Weather,
    /// The clock page ([`super::clock_page`]): alarms, timers and the stopwatch; OK on the clock card.
    Clock,
    /// One smart-home tile's controls ([`super::onhome::Sheet`]): a held OK on the tile.
    OnHome,
    /// The dashboards sheets ([`super::dashboard_sheet`]): the profile's list, New dashboard and the question before a removal.
    Dashboards,
    /// The full calendar ([`super::calendar_page`]): reached through [`Home::open_calendar`].
    Calendar,
}

/// What a pop-up is made from, owned so that the pop-up can be called while the model is borrowed.
struct PopupData {
    item: super::onhome::items::Item,
    tile: Value,
    foot: Option<super::onhome::popup::Foot>,
    hidden: Vec<super::onhome::smart::Hidden>,
    room: Option<super::onhome::popup::RoomCtx>,
    twelve: bool,
    metrics: super::onhome::layout::Metrics,
}

impl PopupData {
    fn ctx(&self) -> super::onhome::popup::Ctx<'_> {
        super::onhome::popup::Ctx { item: &self.item, tile: &self.tile, foot: self.foot.as_ref(), hidden: &self.hidden, room: self.room.as_ref(), twelve: self.twelve, m: self.metrics }
    }
}

/// The question over Home that follows Uninstall.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Confirm {
    pub app_id: String,
    pub title: String,
    pub icon: String,
    /// 0 Keep it, 1 Uninstall.
    pub index: usize,
}

/// What Home asks another kind of the shell for (the status bar's gear and bell, the Menu key's quick panel): `shell.rs` routes it to
/// the kind that owns the surface when that kind is in the list, and logs it otherwise.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Request {
    Quick,
    /// The task manager: a press of Home with nothing open on Home.
    Switcher,
    Settings,
    /// Settings at one of its pages (Quick Access's More, a Search answer that is a page).
    SettingsPage(String),
    Notifications,
    /// The drawer with the focus on the group of this source (OK on its glyph in the status bar's strip, or on the ticker's line).
    NotificationsAt(String),
    /// The camera viewer at full size, for the camera of the cameras topic with this id (OK on a camera item of the smart-home card), opened
    /// on the picture the card shows of it.
    CameraFull(String),
    /// The camera list that grows out of the status bar's camera button (OK on it): every camera with a small live picture, one of them to open at full size.
    CameraList,
}

/// The one thing a view needs that is not read from the model: where the focus is now and whether it has rested.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FocusView {
    pub id: Option<Id>,
    pub rested: bool,
    pub hover: Option<Id>,
}

/// The profile chip on the status bar, for a button height `h`: a circular avatar set in the pill's left cap with an even `inset` all
/// round (the avatar and the cap share a centre), then the name, then the cap's end. The measures follow the height, so they grow with
/// the text size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Chip {
    pub inset: f32,
    /// The avatar's diameter.
    pub avatar: f32,
    /// Where the name's box begins, from the chip's left edge.
    pub name_x: f32,
    pub width: f32,
}

impl Chip {
    /// With the name's measured width, or none (the avatar alone, a round button).
    pub fn new(h: f32, name_width: Option<f32>) -> Self {
        let inset = (h / 12.0).round();
        let avatar = h - 2.0 * inset;
        let name_x = inset + avatar + (h * 0.2).round();
        match name_width {
            Some(w) => Self { inset, avatar, name_x, width: name_x + w + (h * 0.35).round() },
            None => Self { inset, avatar, name_x, width: h },
        }
    }
}

/// The drawn layout of a layout revision and a text scale (its bits).
type DrawnLayout = ((u64, u32), std::rc::Rc<Value>);

pub struct Home {
    pub theme: Value,
    pub layout: Value,
    /// Counts the layouts that differ from the one before and the themes whose `clock` or `tiles` do: what the surface's chrome is made from.
    layout_rev: u64,
    theme_chrome_rev: u64,
    /// The layout as it is drawn ([`Home::drawn_layout`]) for the layout revision and text scale it was made at.
    drawn: std::cell::RefCell<Option<DrawnLayout>>,
    pub shipped_layout: Value,
    pub(crate) layout_file: Option<std::rc::Rc<Value>>,
    pub theme_text: String,
    theme_preview: Option<Value>,
    pub tint: Value,
    pub weather: Value,
    /// The helper's `weather.more`: the hours, the details of now and the alerts of the full weather view.
    pub weather_more: Value,
    /// The full calendar's page: the view, the day, the focus and the events of the helper's `calendar` topic.
    pub cal: super::calendar_page::Page,
    pub wview: super::weather_view::WeatherView,
    /// The house's alarms and timers (the helper's `clock` topic) and the clock page's own state.
    pub clock: crate::clock_topic::ClockData,
    pub cpage: super::clock_page::ClockPage,
    /// The weather view's radar page: the helper's frames, the loop, the scrub.
    pub radar: super::radar_view::Radar,
    /// Whether motion is reduced (the surface says): the radar loop then does not play by itself.
    pub motion_reduced: bool,
    /// What a layer's close asked of the helper, sent with the next update.
    deferred: Vec<Effect>,
    pub news: Value,
    /// The helper's `plugins` roster, its `ha.link` and the plugins' `plugin.<id>.cards`: what the Settings pages and the saver glance are drawn from.
    pub plugins: hub::Topics,
    pub cameras: Value,
    /// The helper's `onhome` topic: what Home Assistant shares with the TV, as tiles in words.
    pub onhome: Value,
    /// The signed-in profile's arrangement of the smart-home cards (`onhome_arrange`).
    onhome_arrange: Value,
    /// What the last refused control said, and until when the card shows it.
    onhome_said: Option<(String, u64)>,
    /// The room whose name the entry sheet is asking for, and the card widget it is of.
    room_naming: Option<(String, String)>,
    /// The pop-up of a smart-home card, while it is open, and the card it belongs to.
    pub popup: Option<super::onhome::popup::Popup>,
    popup_wid: String,
    /// Where the pointer was last seen, for a turn of the wheel to find what it is over.
    pointer_at: (f32, f32),
    /// One state of the smart-home card for each card of the layout that is one: the items, which is in front, what the person asked for.
    pub smarts: Vec<(String, Smart)>,
    /// The measures of the card's type, which the surface takes from the kit (until it has, the shipped scale's).
    pub onhome_metrics: Metrics,
    /// The controls on their way: the tag, the card and the control's number.
    acts: Vec<(u64, String, u64)>,
    act_tag: u64,
    /// OK went down with the pointer on an item: the card, the item, when, and whether the hold has already done what it does.
    item_press: Option<(String, usize, u64, bool)>,
    /// The smart-home card whose read-out the pointer is down on (a brightness bar being dragged, a swatch pressed).
    control_press: Option<String>,
    /// The smart-home card whose lifted card the pointer is holding.
    carry_press: Option<String>,
    /// The lock the person said to unlock, while the token to do it with is being read.
    unlock_of: Option<String>,
    pub stills: super::stills::Stills,
    /// What the bell holds unread (the panels' log and the plugins' notes since the drawer was last open): its badge's count, and what the
    /// status bar's free side shows with Full width on.
    pub unread: Unread,
    /// The title on the ticker's line.
    pub ticker: Rotor,
    /// Do Not Disturb as the helper publishes it, what the status bar shows of it now and when that next changes (`sync_mark`).
    pub dnd: crate::dnd::Dnd,
    mark: Option<(&'static str, String)>,
    mark_due: Option<u64>,
    /// Who is using the antenna tuner, as the helper publishes it: its glyphs are on the bar while that is so (`tuner_glyphs`).
    pub tuner: crate::tuner_use::TunerUse,
    /// The mark's words' width, measured by the surface as the chip's name is: the shape it was measured for (`mark_shape`), the text size and the width.
    mark_width: Option<(String, f32, f32)>,
    pub profiles: Value,
    /// The active profile as the helper last reported it, kept in `last-profile.json`: the chip keeps the person's letter, colour and
    /// name while the helper is stopped or starting again.
    kept_profile: Option<Value>,
    pub voice_ready: bool,
    pub helper_up: bool,
    pub dock: Dock,
    pub focus: Focus,
    pub apps: Apps,
    pub search: Search,
    pub editor: Option<Editor>,
    /// The pop-up the editor has open (an element's menu, "+", Add widget, New dashboard) and where its cursor is.
    edit_menu: Option<super::edit_menus::Menu>,
    dashboard_open: Option<dashboard::Open>,
    dashboard_edit: Option<dashboard::Edit>,
    dashboard_tag: u64,
    dash_sheet: Option<super::dashboard_sheet::Sheet>,
    pub picker: Picker,
    pub layer: Layer,
    /// A layer under the open one (search over the library).
    stack: Vec<Layer>,
    /// The tile whose sheet is open (`Layer::Menu`), where it was opened from ("dock" or "library") and the sheet's cursor.
    pub menu_app: Option<Value>,
    menu_source: &'static str,
    menu_state: super::popup::State,
    /// The question over Home while it is up: the app, and which answer has the focus (0 Keep it, 1 Uninstall).
    pub confirm: Option<Confirm>,
    /// The status bar's settings popover while it is up, and what it changed that is to be written to the theme at the next update.
    pub popover: Option<Popover>,
    wallpaper_return_settings: bool,
    /// Where the popover and its rows are (made when it opens and when its focus moves; the surface draws this).
    pub popover_lay: Option<popover::Layout>,
    persist: Option<Value>,
    pub inner: Option<String>,
    pub inner_index: Option<usize>,
    /// The day of the weather card that is open, while the card is entered.
    pub weather_open: Option<usize>,
    pointer_down: bool,
    /// A visible sample with the button up has been seen since the pointer last showed: only then is a button down a press seen (a button already down
    /// as the pointer appears, or a release with no press, is nothing).
    pointer_armed: bool,
    /// What the press of a click landed on: the click is made when the same button is released over it.
    click_press: Option<(Id, u64)>,
    /// A picked-up dock tile held by the pointer: where the button went down on the tile, from the tile's centre.
    dock_drag: Option<(f32, f32)>,
    pub active: bool,
    /// The clip of the moving wallpaper is on the plane under Home and the hole is open: Home's own picture and scrim are away ([`WallVideo::up`]).
    pub wall_hole: bool,
    /// What the compositor's `wall` topic says: the hole of the wallpaper's window is under Home.
    wall_topic: bool,
    /// The moving wallpaper's controller: asks the player for the clip while Home wants it.
    pub wall: WallVideo,
    light: bool,
    saver_up: bool,
    /// Home is to be calm (`Shell::after`): something is over it, or a key was pressed a moment ago. What moves on its own is not looked at then, and
    /// costs: the GPU wallpaper steps ten times a second and each step owes the whole screen to every page of the ring (round 22's ring at 120 Hz:
    /// three frames of 157 layers, 13-16 ms of GPU each, under Settings), and the weather's sprites make a frame every refresh, which keeps the
    /// compositor drawing in step with the panel for the cheapest frame it has seen (round 22, 60 Hz: the heavy frame a key asks for then misses its
    /// refresh, and the screen is never quiet for the gate to see a burst end). A camera's still is one of them: every second the card is drawn again in
    /// a frame of its own, 24 layers of the floor and 2-3 ms of the shell's thread on the host with two cameras, in the middle of a panel's slide or a
    /// page being made.
    calm: bool,
    /// Settings, the display lab or the guide covers the screen (`Shell::after`): Home is seen only dimmed, through the glass of its sheets. Its
    /// cards' contents are brought up to date once a second then (`HomeSurface::contents_due`), not at each change of the sheet: a page being made
    /// asked for them again at each of the helper's answers, 0.7-1.3 ms of the shell's thread apiece on the host.
    covered: bool,
    pub screen_on: bool,
    pub cursor_visible: bool,
    pub launching: Option<String>,
    ok_down_at: Option<u64>,
    ok_held: bool,
    moved_at: u64,
    /// The redraw that shows what waits for the focus to rest (the dock tile's name) has been asked for since the last move.
    rest_drawn: bool,
    rest_ms: u64,
    hold_ms: u64,
    next_poll: u64,
    poll_outstanding: u8,
    started: bool,
    pub now: u64,
    /// The widget ids in the order their focus ids were given, so an id is stable while the layout changes.
    widget_ids: Vec<String>,
    switched_at: Option<u64>,
    dirty: bool,
    text_scale: f32,
    /// The width the chip's name takes in its type, measured by the surface (the model has no fonts): the name and text size it was
    /// measured for, and the width. Until then the chip is laid out on an estimate.
    name_width: Option<(String, f32, f32)>,
    /// How far apart the status bar's buttons are within a purpose and between two: the theme's `space(2)` and `space(5)`.
    status_gaps: (f32, f32),
    requests: Vec<Request>,
    /// What the extras Home draws around itself are told (an app opens, a digit did something, the remote key, a story opens).
    notes: Vec<Note>,
    /// The Settings pages Search may answer with (given by the shell, which has Settings), and whether Search was opened and wants them again.
    search_pages: Vec<Value>,
    pages_wanted: bool,
}

fn merge_over(base: &Value, over: &Value) -> Value {
    let mut out = base.clone();
    lumatv_tokens::merge(&mut out, over);
    out
}

/// How far apart the status bar's buttons are: within a purpose `space(2)`, between two purposes `space(5)` (4, 8, 12, 16, 20, 24, 32, 40 in the shipped
/// theme), so the rhythm follows the theme's spacing scale.
fn status_gaps(theme: &Value) -> (f32, f32) {
    let tokens = lumatv_tokens::Tokens::from_json(theme);
    (tokens.space(2), tokens.space(5))
}

impl Home {
    /// `theme` is the merged theme (the shipped under the owner's), `shipped_layout` the shipped layout and `user_layout` the owner's file.
    pub fn new(theme: Value, shipped_layout: Value, user_layout: impl Into<Option<Value>>) -> Self {
        let motion = theme.get("motion").cloned().unwrap_or(Value::Null);
        let rest_ms = motion.get("restMs").and_then(Value::as_u64).unwrap_or(150);
        let hold_ms = motion.get("holdMs").and_then(Value::as_u64).unwrap_or(700);
        let layout_file = user_layout.into().map(std::rc::Rc::new);
        let mut h = Self {
            layout: Value::Null,
            layout_rev: 0,
            theme_chrome_rev: 0,
            drawn: std::cell::RefCell::new(None),
            layout_file: None,
            theme_text: String::new(),
            theme_preview: None,
            tint: Value::Null,
            weather: Value::Null,
            weather_more: Value::Null,
            cal: super::calendar_page::Page::default(),
            wview: super::weather_view::WeatherView::default(),
            clock: crate::clock_topic::ClockData::default(),
            cpage: super::clock_page::ClockPage::default(),
            radar: super::radar_view::Radar::default(),
            motion_reduced: false,
            deferred: Vec::new(),
            news: Value::Null,
            plugins: Default::default(),
            voice_ready: false,
            cameras: Value::Null,
            onhome: Value::Null,
            onhome_arrange: Value::Null,
            onhome_said: None,
            room_naming: None,
            popup: None,
            popup_wid: String::new(),
            pointer_at: (0.0, 0.0),
            smarts: Vec::new(),
            onhome_metrics: Metrics::nominal(1.0),
            acts: Vec::new(),
            act_tag: 0,
            item_press: None,
            control_press: None,
            carry_press: None,
            unlock_of: None,
            stills: super::stills::Stills::default(),
            unread: Unread::default(),
            ticker: Rotor::default(),
            dnd: crate::dnd::Dnd::default(),
            mark: None,
            mark_due: None,
            tuner: crate::tuner_use::TunerUse::default(),
            mark_width: None,
            profiles: Value::Null,
            kept_profile: None,
            inner: None,
            inner_index: None,
            weather_open: None,
            pointer_down: false,
            pointer_armed: false,
            click_press: None,
            dock_drag: None,
            helper_up: false,
            dock: Dock::default(),
            focus: {
                // the bar is entered and left by where its controls are drawn, never by what it remembers
                let mut focus = Focus::new();
                focus.set_framed(STATUS);
                focus
            },
            apps: Apps::default(),
            search: Search::default(),
            editor: None,
            edit_menu: None,
            dashboard_open: None,
            dashboard_edit: None,
            dashboard_tag: DASHBOARD_TAG_START,
            dash_sheet: None,
            picker: Picker::default(),
            layer: Layer::None,
            stack: Vec::new(),
            menu_app: None,
            menu_source: "dock",
            menu_state: super::popup::State::default(),
            confirm: None,
            popover: None,
            wallpaper_return_settings: false,
            popover_lay: None,
            persist: None,
            active: false,
            wall_hole: false,
            wall_topic: false,
            wall: WallVideo::default(),
            light: false,
            saver_up: false,
            calm: false,
            covered: false,
            screen_on: true,
            cursor_visible: false,
            launching: None,
            ok_down_at: None,
            ok_held: false,
            moved_at: 0,
            rest_drawn: true,
            rest_ms,
            hold_ms,
            next_poll: 0,
            poll_outstanding: 0,
            started: false,
            now: 0,
            widget_ids: Vec::new(),
            switched_at: None,
            dirty: true,
            text_scale: 1.0,
            name_width: None,
            status_gaps: status_gaps(&theme),
            requests: Vec::new(),
            notes: Vec::new(),
            search_pages: Vec::new(),
            pages_wanted: false,
            theme,
            shipped_layout,
        };
        h.apply_file_layout(layout_file.as_deref().unwrap_or(&Value::Null));
        h.layout_file = layout_file;
        h
    }

    // ---- the layout and the theme
    /// The merged layout from the owner's file, tidied; the cards and the dock placed.
    pub fn apply_layout(&mut self, user: Value) {
        self.apply_file_layout(&user);
    }

    fn apply_file_layout(&mut self, user: &Value) {
        let merged = merge_over(&self.shipped_layout, user);
        self.set_layout(grid::tidy_layout(&merged));
        self.configure_dock();
        self.register();
        self.dirty = true;
    }

    /// A quick Settings action is checked and written by the shell before it changes Home.
    pub(crate) fn write_layout(&self, layout: &Value, out: &mut Vec<Effect>) {
        let file = grid::for_file(layout, &self.shipped_layout);
        let text = serde_json::to_string_pretty(&file).unwrap_or_default() + "\n";
        out.push(Effect::Write { path: "theme/layout.json".into(), text });
    }

    /// The cards are drawn again: the editor's bar pushes the grid down (and its close lifts it back), so the same layout is drawn in other frames, and a
    /// layout that is the same as before would not bring the cards to them.
    fn restage_cards(&mut self) {
        self.layout_rev += 1;
        self.dirty = true;
    }

    /// Home draws `layout` now (the editor's preview); nothing is written.
    pub fn preview_layout(&mut self, layout: Value) {
        self.set_layout(layout);
        self.configure_dock();
        self.register();
        self.dirty = true;
    }

    fn set_layout(&mut self, layout: Value) {
        if layout != self.layout {
            self.layout_rev += 1;
            for id in grid::widgets(&layout).iter().filter_map(|w| w.get("id").and_then(Value::as_str)) {
                if !self.widget_ids.iter().any(|known| known == id) {
                    self.widget_ids.push(id.to_owned());
                }
            }
        }
        self.layout = layout;
    }

    /// What the surface's chrome (the cards, the clock, the tiles' look) is made from: moves when the layout, or the theme's `clock` or `tiles`, changes.
    pub fn chrome_rev(&self) -> (u64, u64) {
        (self.layout_rev, self.theme_chrome_rev)
    }

    pub fn set_theme(&mut self, theme: Value) {
        if theme.get("clock") != self.theme.get("clock") || theme.get("tiles") != self.theme.get("tiles") {
            self.theme_chrome_rev += 1;
        }
        self.status_gaps = status_gaps(&theme);
        self.theme = theme;
        let on_dock = self.focus_on_dock();
        self.dock.refresh(&self.theme);
        self.apps.set_points(&self.dock, &self.theme);
        self.rest_ms = self.theme.pointer("/motion/restMs").and_then(Value::as_u64).unwrap_or(150);
        self.hold_ms = self.theme.pointer("/motion/holdMs").and_then(Value::as_u64).unwrap_or(700);
        self.search.configure(&self.theme, self.text_scale);
        self.register();
        self.keep_dock_focus(on_dock);
        if self.layer == Layer::Search { self.search.register(&mut self.focus); }
        self.dirty = true;
    }

    /// Keep disk polling from replacing a temporary Settings preview.
    pub fn set_theme_preview(&mut self, preview: Option<Value>) {
        self.theme_preview = preview;
    }

    /// The cards on Home (not the dock, not hidden), in the layout's order; the Smart home card only while the Home Assistant plugin is on.
    pub fn cards(&self) -> Vec<Entry> {
        let mut cards = self.laid_out();
        if self.ha_off() {
            cards.retain(|e| e.kind != "onhome");
        }
        cards
    }

    /// Every card the layout places (not the dock, not hidden), drawn now or not.
    fn laid_out(&self) -> Vec<Entry> {
        grid::entries(&self.layout).into_iter().filter(|e| !e.is_dock() && !e.hidden).collect()
    }

    /// The helper says the Cameras plugin is switched off (its status button goes); no word from it is not off.
    fn cameras_off(&self) -> bool {
        self.cameras.get("state").and_then(Value::as_str) == Some("off")
    }

    /// The helper says the Home Assistant plugin is switched off (its switch, under `firstParty` in `plugins`); no word from it is not off.
    fn ha_off(&self) -> bool {
        let list = self.plugins.get("plugins").and_then(|p| p.get("firstParty")).and_then(Value::as_array);
        list.into_iter().flatten().any(|p| p.get("id").and_then(Value::as_str) == Some(hub::HA) && p.get("state").and_then(Value::as_str) == Some("off"))
    }

    pub fn dock_entry(&self) -> Option<Entry> {
        grid::entries(&self.layout).into_iter().find(Entry::is_dock)
    }

    fn configure_dock(&mut self) {
        if let Some(dock) = self.dock_entry() {
            let r = self.rect(&dock);
            if let Some(entry) = grid::widgets(&self.layout).iter().find(|w| w.get("id").and_then(Value::as_str) == Some(&dock.id)) {
                self.dock.configure(entry, r.w, r.h);
            }
        }
    }

    /// The layout as it is drawn: the status bar at the text size's height. Every card's rectangle is read from it, dozens of times an apply and
    /// again for each card of the report, and each was a copy of the whole layout (the report took 0.19 ms of the host's thread of which 0.14 ms
    /// were these); it is made again when the layout, which only `set_layout` changes, or the text size does.
    fn drawn_layout(&self) -> std::rc::Rc<Value> {
        let height = self.status_height();
        let key = (self.layout_rev, height.to_bits());
        if let Some((made, drawn)) = &*self.drawn.borrow()
            && *made == key
        {
            return drawn.clone();
        }
        let drawn = std::rc::Rc::new(grid::with_status_height(&self.layout, height));
        *self.drawn.borrow_mut() = Some((key, drawn.clone()));
        drawn
    }

    pub fn rect(&self, e: &Entry) -> Rect {
        grid::rect_of(&self.drawn_layout(), e)
    }

    pub fn dock_rect(&self) -> Option<Rect> {
        self.dock_entry().map(|d| self.rect(&d))
    }

    /// The status bar's items in the order they are drawn, left to right, as `{type, icon}` objects: the actions, then who is watching.
    /// With Full width on, the strip of the bell's unread follows them (see [`Self::strip`]); the D-pad walks it after the buttons.
    pub fn status_items(&self) -> Vec<Value> {
        self.status_item_list().cloned().chain(self.strip().items).collect()
    }

    /// [`Self::status_items`] without copying them and without the strip's; the cameras' button only while the Cameras plugin is on. With the chip
    /// on the left it comes first, so the D-pad order is the order they are drawn in.
    fn status_item_list(&self) -> impl Iterator<Item = &Value> {
        let cameras_off = self.cameras_off();
        let left = self.profile_left();
        let all = self.layout.pointer("/statusBar/items").and_then(Value::as_array).map_or(&[][..], Vec::as_slice);
        let first = all.iter().filter(move |it| left && kind_of(it) == "profile");
        let rest = all.iter().filter(move |it| !(left && kind_of(it) == "profile"));
        first.chain(rest).filter(move |it| !(cameras_off && kind_of(it) == "cameras"))
    }

    /// The profile's choice (`layout.statusBar.profile` of the theme, a profile's own key) to have the chip at the bar's left end and the buttons
    /// at its right end; the chip ends the bar otherwise. Only a layout that has the chip can have it on the left.
    pub fn profile_left(&self) -> bool {
        self.theme.pointer("/layout/statusBar/profile").and_then(Value::as_str) == Some("left")
            && self.layout.pointer("/statusBar/items").and_then(Value::as_array).is_some_and(|l| l.iter().any(|it| kind_of(it) == "profile"))
    }

    /// The place of the button of type `kind` among the status bar's items (its focus id is `STATUS_ID` plus it).
    pub fn status_index(&self, kind: &str) -> Option<usize> {
        self.status_item_list().position(|it| kind_of(it) == kind)
    }

    pub fn safe(&self) -> (f32, f32) {
        (self.layout.pointer("/safe/x").and_then(Value::as_f64).unwrap_or(64.0) as f32, self.layout.pointer("/safe/y").and_then(Value::as_f64).unwrap_or(54.0) as f32)
    }

    /// The bar's height grows with the text size (the layout's 60 at 100 %), as the chip's name does. It is an even number of pixels, so that the buttons
    /// (the pill's height less `STATUS_INSET` either side) are even too, and a glyph or a lift centred on a button has its edges on whole pixels.
    pub fn status_height(&self) -> f32 {
        let h = self.layout.pointer("/statusBar/height").and_then(Value::as_f64).unwrap_or(60.0) as f32 * self.text_scale.max(1.0);
        (h / 2.0).round() * 2.0
    }

    /// What the bell holds unread, from the panels' notification log; true when the badge or the strip has to be drawn again.
    pub fn set_unread(&mut self, unread: Unread) -> bool {
        if unread == self.unread {
            return false;
        }
        self.unread = unread;
        self.dirty = true;
        self.sync_ticker();
        self.register();
        true
    }

    /// The ticker's line takes the unread titles as they are now (its next title when the time is up); true when its title changed. The line
    /// is looked for only when the title is due to change, since it has to be laid out to know whether it shows.
    fn sync_ticker(&mut self) -> bool {
        let now = self.now;
        let titles = &self.unread.titles;
        let due = titles.is_empty() || self.ticker.shown().is_none_or(|s| !titles.iter().any(|t| t.text == s.text)) || self.ticker.due_at(titles.len()).is_some_and(|at| now >= at);
        if !due || (!titles.is_empty() && !self.strip().items.iter().any(|i| kind_of(i) == strip::TICKER)) {
            return false;
        }
        let titles = self.unread.titles.clone();
        self.ticker.sync(&titles, now)
    }

    /// The person's text size (the kit's), which the chrome's own sizes follow.
    pub fn set_text_scale(&mut self, scale: f32) {
        if (scale - self.text_scale).abs() > 0.001 {
            self.text_scale = scale;
            self.onhome_metrics = Metrics::nominal(scale);
            self.apps.scale = scale;
            self.search.configure(&self.theme, scale);
            if self.layer == Layer::Search { self.search.register(&mut self.focus); }
            if let Some(ed) = &mut self.editor {
                ed.set_scale(scale);
            }
            self.configure_dock();
            self.register();
            self.dirty = true;
        }
    }

    /// The focus id of a card.
    pub fn widget_id(&self, id: &str) -> Option<Id> {
        self.widget_ids.iter().position(|w| w == id).map(|i| Id(WIDGET_ID + i as u32))
    }

    pub fn widget_of(&self, id: Id) -> Option<&str> {
        let i = id.0.checked_sub(WIDGET_ID)? as usize;
        self.widget_ids.get(i).map(String::as_str)
    }

    /// Where each button is along the bar, from the first one's left edge: its offset and its width. Buttons of one purpose are `status_gaps.0`
    /// apart, a change of purpose `status_gaps.1`.
    fn status_run(&self) -> Vec<(f32, f32)> {
        let mut out = Vec::new();
        let mut x = self.run_start();
        let mut before: Option<Purpose> = None;
        // the chip on the left is not in the run: it has its own place at the glass's left (see `status_frames`)
        for it in self.status_item_list().skip(usize::from(self.profile_left())) {
            let purpose = Purpose::of(kind_of(it));
            if let Some(b) = before {
                x += if b == purpose { self.status_gaps.0 } else { self.status_gaps.1 };
            }
            let w = self.status_item_width(it);
            out.push((x, w));
            x += w;
            before = Some(purpose);
        }
        out
    }

    /// Where the buttons begin along the bar: after the mark, and the tuner's glyphs when they are at the left.
    fn run_start(&self) -> f32 {
        let mut x = if self.mark.is_some() { self.mark_span() + self.status_gaps.1 } else { 0.0 };
        if self.tuner_place() == crate::tuner_use::Place::Left && !self.tuner_glyphs().is_empty() {
            x += self.tuner_span() + self.status_gaps.1;
        }
        x
    }

    /// Where the owner has the tuner's glyphs (`layout.statusBar.tuner` of the theme, a profile's own key): the right end of the bar until chosen.
    pub fn tuner_place(&self) -> crate::tuner_use::Place {
        crate::tuner_use::Place::of(self.theme.pointer("/layout/statusBar").and_then(|b| b.get(crate::tuner_use::PLACE_KEY)).and_then(Value::as_str))
    }

    /// The glyphs the bar shows of the tuner now: none while it is idle or the owner has them off.
    pub fn tuner_glyphs(&self) -> Vec<&'static str> {
        if self.tuner_place() == crate::tuner_use::Place::Off { Vec::new() } else { self.tuner.glyphs() }
    }

    /// One glyph's slot: a little narrower than a button, so that they read as marks and not as buttons.
    pub fn tuner_slot(&self) -> f32 {
        ((self.status_height() - 2.0 * STATUS_INSET) * 0.75 / 2.0).round() * 2.0
    }

    fn tuner_span(&self) -> f32 {
        self.tuner_slot() * self.tuner_glyphs().len() as f32
    }

    /// The tuner's glyphs' box `(x, y, w, h)`, in the buttons' box: before the buttons at the left, after the last one at the right; none while
    /// there is nothing to show.
    pub fn tuner_frame(&self) -> Option<(f32, f32, f32, f32)> {
        if self.tuner_glyphs().is_empty() {
            return None;
        }
        let group = self.status_group();
        let x = match self.tuner_place() {
            crate::tuner_use::Place::Left => self.run_start() - self.tuner_span() - self.status_gaps.1,
            _ => self.run_end(),
        };
        let h = self.status_height() - 2.0 * STATUS_INSET;
        Some((group.x + STATUS_INSET + x, group.y + STATUS_INSET, self.tuner_span(), h))
    }

    /// Where the tuner's glyphs begin at the right: a purpose's gap after the last button.
    fn run_end(&self) -> f32 {
        self.status_run().last().map_or(self.run_start(), |(x, w)| x + w + self.status_gaps.1)
    }

    /// The bar's whole run: the buttons, and the glyphs after them when they are at the right.
    fn status_end(&self) -> f32 {
        let end = self.status_run().last().map_or(0.0, |(x, w)| x + w);
        if self.tuner_place() == crate::tuner_use::Place::Right && !self.tuner_glyphs().is_empty() { self.run_end() + self.tuner_span() } else { end }
    }

    /// The status bar's two boxes: the one its buttons sit in (as wide as they are, `STATUS_INSET` round them) and the glass behind them. Both are
    /// placed along the bar's row by the registry's `statusbar` item (`layout.overlays.statusbar` of the theme, read each time: the middle of the
    /// screen until the owner moves it). With `full` there the glass spreads over the whole row, from the cards' grid's left edge to its right,
    /// and the buttons stay where the placement puts them inside it.
    fn status_boxes(&self) -> (ui::geometry::Frame, ui::geometry::Frame) {
        let (group, glass, _) = self.status_place();
        (group, glass)
    }

    /// [`Self::status_boxes`] and the placement's switches: Full width and the ticker. With the chip on the left the glass always spans the
    /// bar's row, since the chip and the buttons are at its two ends, and the buttons are at the right end whatever the placement's anchor says
    /// (the placement still gives their height).
    fn status_place(&self) -> (ui::geometry::Frame, ui::geometry::Frame, (bool, bool)) {
        const ITEM: &str = "statusbar";
        let span = self.status_end() + 2.0 * STATUS_INSET;
        let h = self.status_height();
        let frame = lumatv_placement::Frame::from_json(&self.layout, self.theme.pointer("/overlays/limit"));
        let registry = lumatv_placement::Registry::shipped();
        let user = registry.user_from_json(self.theme.pointer("/layout/overlays").unwrap_or(&Value::Null));
        let size = lumatv_placement::Size::new(span.round() as i32, h.round() as i32);
        let mut group = registry.rect_of(ITEM, &user, &frame, size).expect("the status bar is an item of the registry");
        let mut glass = registry.glass_of(ITEM, &user, &frame, size).expect("the status bar is an item of the registry");
        let placed = registry.placement_of(ITEM, &user);
        let full = placed.as_ref().is_some_and(|p| p.placement.full);
        let ticker = placed.as_ref().is_none_or(|p| p.placement.ticker);
        let mut wide = full;
        if self.profile_left() {
            (group, glass) = lumatv_placement::bar_profile_left(&lumatv_placement::ZoneKind::Bar.rect(&frame), group, glass);
            wide = true;
        }
        (ui::geometry::Frame::new(group.x as f32, group.y as f32, span, h), ui::geometry::Frame::new(glass.x as f32, glass.y as f32, if wide { glass.w as f32 } else { span }, h), (full, ticker))
    }

    /// What the status bar's free side holds with Full width on: a glyph for each source with unread notifications and the line with the
    /// newest title, laid out on the larger side of the glass beside the buttons (see [`strip::place`]). Nothing without Full width, and nothing
    /// unread is an empty glass.
    pub fn strip(&self) -> strip::Placed {
        if self.unread.sources.is_empty() {
            return strip::Placed::default();
        }
        let (group, glass, (full, ticker)) = self.status_place();
        if !full {
            return strip::Placed::default();
        }
        let scale = self.text_scale.max(1.0);
        let item_h = self.status_height() - 2.0 * STATUS_INSET;
        let room = if self.profile_left() {
            // between the chip at the left and the buttons at the right
            let from = glass.x + STATUS_INSET + self.chip().width + self.status_gaps.1;
            (from, group.x - self.status_gaps.1 - from)
        } else {
            let (left, right) = (group.x - glass.x - STATUS_INSET, glass.x + glass.w - group.x - group.w - STATUS_INSET);
            // the larger side is the free one; the strip starts at the glass's inner edge there, or after the buttons on the right
            if left >= right { (glass.x + STATUS_INSET, left - self.status_gaps.1) } else { (group.x + group.w + self.status_gaps.1, right - self.status_gaps.1) }
        };
        strip::place(&self.unread, ticker, room, (group.y + STATUS_INSET, item_h), self.status_gaps.0, (strip::MIN_TICKER * scale, strip::MAX_TICKER * scale))
    }

    /// The title the ticker's line has, when the strip has one.
    pub fn ticker_title(&self) -> Option<&strip::Title> {
        self.ticker.shown().filter(|_| self.strip().items.iter().any(|i| kind_of(i) == strip::TICKER))
    }

    /// The glass the status bar's buttons sit on: as wide as they are, or the whole row of the cards' grid with Full width on.
    pub fn status_pill(&self) -> ui::geometry::Frame {
        self.status_boxes().1
    }

    /// The box the status bar's buttons are in, `STATUS_INSET` round them: where the placement puts them, inside the glass.
    pub fn status_group(&self) -> ui::geometry::Frame {
        self.status_boxes().0
    }

    /// The row the status bar is in, edge to edge of the safe area: what a popover under a button keeps inside.
    pub fn status_row(&self) -> ui::geometry::Frame {
        let (sx, sy) = self.safe();
        ui::geometry::Frame::new(sx, sy, 1920.0 - 2.0 * sx, self.status_height())
    }

    /// Where the owner has the date (`layout.statusBar.date` of the theme, a profile's own key): the middle of the top bar until chosen.
    pub fn date_place(&self) -> super::bar_date::Place {
        super::bar_date::Place::of(self.theme.pointer("/layout/statusBar").and_then(|b| b.get(super::bar_date::Place::KEY)).and_then(Value::as_str))
    }

    /// The box of the date in the top bar for words `width` wide, and whether it needs a small glass of its own: on the bar's glass when that spans the row
    /// (the date stands on it, clear of the chip, the buttons, the strip and the glyphs), on its own glass where the bar is only as wide as its buttons.
    /// `None` with the date hidden or kept in the clock card, or with no clear place for it in the row.
    pub fn date_box(&self, width: f32) -> Option<(ui::geometry::Frame, bool)> {
        let row = self.status_row();
        let (glass, group) = (self.status_pill(), self.status_group());
        let own = glass.w <= group.w + 1.0;
        let item_h = self.status_height() - 2.0 * STATUS_INSET;
        let w = if own { width + 2.0 * (item_h * 0.5).round() } else { width };
        let span = |x: f32, w: f32| (x, x + w);
        let mut taken: Vec<(f32, f32)> = if own { vec![span(glass.x, glass.w)] } else { self.status_frames().iter().map(|f| span(f.0, f.2)).collect() };
        taken.extend(self.tuner_frame().map(|f| span(f.0, f.2)));
        taken.extend(self.mark_frame().map(|f| span(f.0, f.2)));
        let x = super::bar_date::slot(self.date_place(), (row.x, row.w), w, &taken, 24.0 * self.text_scale.max(1.0))?;
        Some(if own { (ui::geometry::Frame::new(x, group.y, w, self.status_height()), true) } else { (ui::geometry::Frame::new(x, group.y + STATUS_INSET, w, item_h), false) })
    }

    /// The status bar's buttons in their box, one square of the box's inner height each (the profile chip adds its name): `(x, y, w, h)` in the
    /// order of [`Self::status_items`], which is the order the D-pad walks them in. The chip on the left is first, at the glass's left inset.
    pub fn status_frames(&self) -> Vec<(f32, f32, f32, f32)> {
        let (group, glass, _) = self.status_place();
        let item_h = self.status_height() - 2.0 * STATUS_INSET;
        let chip = self.profile_left().then(|| (glass.x + STATUS_INSET, group.y + STATUS_INSET, self.chip().width, item_h));
        chip.into_iter().chain(self.status_run().into_iter().map(|(x, w)| (group.x + STATUS_INSET + x, group.y + STATUS_INSET, w, item_h))).chain(self.strip().frames).collect()
    }

    /// A button is a square of the pill's inner height; the profile chip adds its name.
    pub fn status_item_width(&self, item: &Value) -> f32 {
        let h = self.status_height() - 2.0 * STATUS_INSET;
        if kind_of(item) == "profile" { self.chip().width } else { h }
    }

    /// The profile chip's measures at the status bar's button height.
    pub fn chip(&self) -> Chip {
        let name = self.profile_name();
        let h = self.status_height() - 2.0 * STATUS_INSET;
        if name.is_empty() {
            return Chip::new(h, None);
        }
        let scale = self.text_scale.max(1.0);
        let w = match &self.name_width {
            Some((n, s, w)) if *n == name && (*s - scale).abs() < 0.001 => *w,
            _ => 9.0 * scale * name.chars().count() as f32,
        };
        // the measured width is a fraction of a pixel: the chip is as wide as the whole pixels the name needs, so that the pill and every button beside it stand on whole pixels
        Chip::new(h, Some(w.ceil()))
    }

    /// The name the surface has to measure (it has the fonts): the chip's, when no width for it at this text size is held yet.
    pub fn name_to_measure(&self) -> Option<String> {
        let name = self.profile_name();
        let scale = self.text_scale.max(1.0);
        let held = matches!(&self.name_width, Some((n, s, _)) if *n == name && (*s - scale).abs() < 0.001);
        (!name.is_empty() && !held).then_some(name)
    }

    /// The measured width of `name` at this text size: the chip, and the buttons after it, move to it.
    pub fn set_name_width(&mut self, name: String, width: f32) {
        self.name_width = Some((name, self.text_scale.max(1.0), width));
        self.register();
        self.dirty = true;
    }

    /// What the status bar shows of Do Not Disturb before its buttons: the moon with the time left when it is timed, or the snooze glyph alone.
    pub fn status_mark(&self) -> Option<&(&'static str, String)> {
        self.mark.as_ref()
    }

    /// The mark's words with every digit a nought: their width is measured for that, so the bar stays put while the minutes count down.
    fn mark_shape(&self) -> Option<String> {
        let (_, words) = self.mark.as_ref().filter(|(_, w)| !w.is_empty())?;
        Some(words.chars().map(|c| if c.is_ascii_digit() { '0' } else { c }).collect())
    }

    /// The shape the surface has to measure (it has the fonts), when no width for it at this text size is held yet.
    pub fn mark_to_measure(&self) -> Option<String> {
        let shape = self.mark_shape()?;
        let scale = self.text_scale.max(1.0);
        let held = matches!(&self.mark_width, Some((s, k, _)) if *s == shape && (*k - scale).abs() < 0.001);
        (!held).then_some(shape)
    }

    pub fn set_mark_width(&mut self, shape: String, width: f32) {
        self.mark_width = Some((shape, self.text_scale.max(1.0), width));
        self.register();
        self.dirty = true;
    }

    /// Where the mark's words begin, from its left edge: just past the glyph, which is centred in a button's square.
    pub fn mark_text_x(&self) -> f32 {
        ((self.status_height() - 2.0 * STATUS_INSET) * 0.8).round()
    }

    /// How wide the mark is: a button's square for the glyph alone; with words, as wide as the whole pixels they need, padded as the chip's name is.
    fn mark_span(&self) -> f32 {
        let h = self.status_height() - 2.0 * STATUS_INSET;
        let Some(shape) = self.mark_shape() else { return h };
        let scale = self.text_scale.max(1.0);
        let w = match &self.mark_width {
            Some((s, k, w)) if *s == shape && (*k - scale).abs() < 0.001 => *w,
            _ => 9.0 * scale * shape.chars().count() as f32,
        };
        self.mark_text_x() + w.ceil() + (h * 0.35).round()
    }

    /// The mark's box `(x, y, w, h)`, first in the buttons' box; none while there is no mark.
    pub fn mark_frame(&self) -> Option<(f32, f32, f32, f32)> {
        self.mark.as_ref()?;
        let group = self.status_group();
        Some((group.x + STATUS_INSET, group.y + STATUS_INSET, self.mark_span(), self.status_height() - 2.0 * STATUS_INSET))
    }

    /// Takes the mark at `now` again: the bar is laid out and drawn again when it changed.
    fn sync_mark(&mut self, out: &mut Vec<Effect>) {
        let mark = self.dnd.status(self.now);
        self.mark_due = self.dnd.changes_at(self.now);
        if mark != self.mark {
            self.mark = mark;
            self.register();
            self.redraw(out);
        }
    }

    /// Where the button of type `kind` is on the status bar (`[x, y, w, h]`), as the bar lays it out now: the place a panel grows out of and goes
    /// back into. With no such button in the layout, the middle of the pill.
    fn status_frame_of(&self, kind: &str) -> [f32; 4] {
        let at = self.status_index(kind);
        if let Some(&(x, y, w, h)) = at.and_then(|i| self.status_frames().get(i).copied()).as_ref() {
            return [x, y, w, h];
        }
        let group = self.status_group();
        let side = self.status_height() - 2.0 * STATUS_INSET;
        [(group.x + (group.w - side) / 2.0).round(), group.y + STATUS_INSET, side, side]
    }

    /// The bell: the notification drawer's way in and out.
    pub fn bell_frame(&self) -> [f32; 4] {
        self.status_frame_of("notifications")
    }

    /// The camera button: the camera list's way in and out.
    pub fn camera_frame(&self) -> [f32; 4] {
        self.status_frame_of("cameras")
    }

    /// The gear: Quick Settings' way in and out.
    pub fn gear_frame(&self) -> [f32; 4] {
        self.status_frame_of("settings")
    }

    /// The profile chip: the way in and out of Who's watching.
    pub fn chip_frame(&self) -> [f32; 4] {
        self.status_frame_of("profile")
    }

    /// Whether the focus is on the camera button: the camera list asks for its first pictures once the focus has rested there.
    pub fn camera_focused(&self) -> bool {
        self.active && self.layer == Layer::None && self.status_index("cameras").is_some_and(|i| self.focus.current() == Some(Id(STATUS_ID + i as u32)))
    }

    // ---- profiles
    pub fn profile(&self) -> Option<&Value> {
        self.live_profile().or(self.kept_profile.as_ref())
    }

    fn live_profile(&self) -> Option<&Value> {
        if self.profiles.get("ready").and_then(Value::as_bool) != Some(true) {
            return None;
        }
        let active = self.profiles.get("active").and_then(Value::as_str)?;
        self.profiles.get("profiles").and_then(Value::as_array)?.iter().find(|p| p.get("id").and_then(Value::as_str) == Some(active))
    }

    pub(crate) fn dashboard_identity(&self) -> Option<(&str, Option<u64>)> {
        dashboard::identity(&self.profiles)
    }

    pub fn profile_name(&self) -> String {
        self.profile().and_then(|p| p.get("name")).and_then(Value::as_str).unwrap_or("").to_owned()
    }

    /// The focusables of this layout, registered with the focus engine (an id is kept across layouts; a card that went is gone).
    fn register(&mut self) {
        let frames = self.status_frames();
        let items = self.status_items();
        for i in 0..32u32 {
            let id = Id(STATUS_ID + i);
            match frames.get(i as usize) {
                Some(&(x, y, w, h)) if i < items.len() as u32 => self.focus.register(id, ui::geometry::Frame::new(x, y, w, h), STATUS, Scope::BASE),
                _ => self.focus.unregister(id),
            }
        }
        let cards = self.cards();
        for (i, wid) in self.widget_ids.clone().iter().enumerate() {
            let id = Id(WIDGET_ID + i as u32);
            match cards.iter().find(|c| &c.id == wid) {
                Some(e) => {
                    let r = self.rect(e);
                    self.focus.register(id, ui::geometry::Frame::new(r.x as f32, r.y as f32, r.w as f32, r.h as f32), WIDGETS, Scope::BASE);
                }
                None => self.focus.unregister(id),
            }
        }
        self.register_dock();
        self.sync_smarts();
    }

    /// The dock's tiles as focusables where they are drawn now (the grid scrolled to its row).
    fn register_dock(&mut self) {
        let Some(r) = self.dock_rect() else {
            for i in 0..DOCK_MAX {
                self.focus.unregister(Id(DOCK_ID + i));
            }
            return;
        };
        let scroll = self.dock.scroll_px();
        for i in 0..DOCK_MAX {
            let id = Id(DOCK_ID + i);
            if (i as usize) < self.dock.points.len() {
                let (sx, sy) = self.dock.slot(i as usize);
                let frame = ui::geometry::Frame::new(r.x as f32 + sx as f32, r.y as f32 + sy as f32 - scroll, self.dock.tile as f32, self.dock.tile as f32);
                self.focus.register(id, frame, DOCK, Scope::BASE);
                // a tile that is scrolled out of the card is reached by the arrows, not the pointer: its frame is where it will be
                self.focus.set_enabled(id, true);
            } else {
                self.focus.unregister(id);
            }
        }
    }

    /// The focus on dock tile `i`, registered where it is drawn: for tests that must not depend on where the dock's geometry lets a walk in land.
    #[cfg(test)]
    pub(crate) fn focus_dock_tile(&mut self, i: usize) {
        self.dock.focus(i);
        self.register_dock();
        self.focus.focus(Id(DOCK_ID + i as u32));
    }

    fn focus_on_dock(&self) -> bool {
        self.focus.current().is_some_and(|id| Self::dock_index_of(id).is_some())
    }

    /// The focus back on the dock after its tiles were registered again for a changed list: re-registering lets go of a focus that sat on a tile that
    /// is gone or moved, and the dock's own index already names the tile that was kept or the one that took its place.
    fn keep_dock_focus(&mut self, was_on_dock: bool) {
        if was_on_dock && !self.dock.points.is_empty() {
            self.focus.focus(Id(DOCK_ID + self.dock.index as u32));
        }
    }

    fn dock_index_of(id: Id) -> Option<usize> {
        id.0.checked_sub(DOCK_ID).filter(|i| *i < DOCK_MAX).map(|i| i as usize)
    }

    // ---- what goes out
    pub fn start(&mut self, now: u64) -> Vec<Effect> {
        self.started = true;
        self.now = now;
        self.next_poll = now + POLL_MS;
        let mut out = vec![
            Effect::Luna { tag: LP_TAG, uri: format!("{HLP}/listLaunchPoints"), payload: json!({"subscribe": true}), subscribe: true },
            Effect::Luna { tag: LP_FALLBACK_TAG, uri: format!("{APP_MGR}/listLaunchPoints"), payload: json!({}), subscribe: false },
            Effect::Read { tag: TINT_TAG, path: "theme/tint.json".into() },
            Effect::Read { tag: KEPT_PROFILE_TAG, path: "last-profile.json".into() },
        ];
        self.focus.ensure();
        out.push(Effect::Redraw);
        out
    }

    fn redraw(&mut self, out: &mut Vec<Effect>) {
        if !out.contains(&Effect::Redraw) {
            out.push(Effect::Redraw);
        }
        self.dirty = true;
    }

    pub fn update(&mut self, input: &Input, now: u64) -> Vec<Effect> {
        self.now = now;
        let mut out = Vec::new();
        match input {
            Input::Topic { topic, data } => self.topic(topic, data, &mut out),
            Input::Luna { tag, payload } => self.luna(*tag, payload, &mut out),
            Input::Helper { topic, data } => self.helper(topic, data, &mut out),
            Input::Fetched { tag, status, data } => self.fetched(*tag, *status, data, &mut out),
            Input::Key { name, down, repeat } => self.key(name, *down, *repeat, &mut out),
            Input::Pointer { x, y, buttons, visible } => self.pointer(*x, *y, *buttons, *visible, &mut out),
            Input::Tick | Input::Bytes { .. } => {}
        }
        if self.layer == Layer::Calendar && self.cal.clock(now) {
            self.redraw(&mut out);
        }
        // the radar page's answers (the state, the frames, the map) and its loop
        if self.radar.open {
            let loops = self.radar_loops();
            let (fx, changed) = match input {
                Input::Fetched { .. } | Input::Bytes { .. } => self.radar.input(input, now),
                _ => self.radar.tick(now, loops),
            };
            out.extend(fx);
            if changed {
                self.redraw(&mut out);
            }
        }
        out.append(&mut self.deferred);
        if self.mark_due.is_some_and(|t| now >= t) {
            self.sync_mark(&mut out);
        }
        self.tick(&mut out);
        let visible = self.camera_stills_visible();
        out.extend(self.stills.update(input, visible, now));
        out.extend(self.wall.update(input, now));
        self.sync_wall(&mut out);
        // what the popover changed is written when it has closed
        if let Some(patch) = self.persist.take() {
            out.push(Effect::Theme { tag: POPOVER_TAG, patch: json!({"wallpaperMotion": patch}) });
        }
        out
    }

    /// Fits the moving wallpaper's controller to what Home is now (the theme, the material, whether it is the front, the saver, the hole under it); the
    /// pictures Home draws itself go while the clip is on the plane.
    fn sync_wall(&mut self, out: &mut Vec<Effect>) {
        let ctx = Ctx { dark: !self.light, active: self.active && self.screen_on, saver: self.saver_up };
        out.extend(self.wall.sync(&self.theme, ctx, self.wall_topic, self.now));
        let up = self.wall.up();
        if up != self.wall_hole {
            self.wall_hole = up;
            self.redraw(out);
        }
    }

    /// The material in use and whether the screensaver is over Home: what the clip's contract reads besides the theme.
    pub fn set_context(&mut self, light: bool, saver_up: bool, now: u64) -> Vec<Effect> {
        let mut out = Vec::new();
        if light != self.light || saver_up != self.saver_up {
            self.light = light;
            self.saver_up = saver_up;
            self.now = now;
            self.sync_wall(&mut out);
        }
        out
    }

    /// Whether Home is to be calm ([`Home`]'s `calm`). Returns whether it changed, so that Home is drawn again.
    pub fn set_calm(&mut self, calm: bool) -> bool {
        let changed = calm != self.calm;
        self.calm = calm;
        changed
    }

    /// Whether a full-screen sheet is over Home ([`Home`]'s `covered`).
    pub fn set_covered(&mut self, covered: bool) {
        self.covered = covered;
    }

    pub fn covered(&self) -> bool {
        self.covered
    }

    /// Whether the GPU wallpaper stands still: something is over Home, or the screen is off (a moving Silk kept the compositor
    /// drawing ten full frames a second through standby, 2026-11-14).
    pub fn wallpaper_held(&self) -> bool {
        self.calm || !self.screen_on
    }

    fn camera_stills_visible(&self) -> bool {
        self.active && self.screen_on && (self.layer == Layer::None || (self.layer == Layer::OnHome && self.popup_camera().is_some())) && !self.calm && self.cameras.get("state").and_then(Value::as_str) == Some("ready")
    }

    fn tick(&mut self, out: &mut Vec<Effect>) {
        let now = self.now;
        for (_, s) in &mut self.smarts {
            for id in s.series_wanted(now) {
                out.push(Effect::Request { tag: SERIES_TAG, method: "GET".into(), path: format!("/v1/onhome/history?id={id}&range=24h"), body: None });
            }
        }
        if let Some(at) = self.ok_down_at
            && !self.ok_held
            && now >= at + self.hold_ms
            && self.hold_applies()
        {
            self.ok_held = true;
            self.hold(out);
        }
        // the pointer held on an item as long as OK is held: what a held OK does, and its release is no click
        if let Some((wid, _, at, false)) = self.item_press.clone()
            && now >= at + self.hold_ms
            && self.smart_of(&wid).is_some_and(Smart::can_hold)
        {
            if let Some(p) = self.item_press.as_mut() {
                p.3 = true;
            }
            self.smart_hold_of(&wid, out);
            self.redraw(out);
        }
        // a button held as long as OK is held (`LuPointer`'s press and hold): the tile's options or the editor, and its release is no click
        if let Some((_, at)) = self.click_press
            && now >= at + self.hold_ms
        {
            self.click_press = None;
            self.hold(out);
            self.redraw(out);
        }
        // the focus has rested: what waited for it (the dock tile's name) is drawn now
        if !self.rest_drawn && now >= self.moved_at + self.rest_ms {
            self.rest_drawn = true;
            self.redraw(out);
        }
        if self.active && self.sync_ticker() {
            self.redraw(out);
        }
        // an answer that never came (the host restarted) does not stop the next look
        if self.poll_outstanding > 0 && now >= self.next_poll + 2 * POLL_MS {
            self.poll_outstanding = 0;
        }
        // with the screen off the files wait: the wake looks at once (its next look is already due)
        if self.started && self.active && self.screen_on && now >= self.next_poll && self.poll_outstanding == 0 {
            self.next_poll = now + POLL_MS;
            self.poll_outstanding = 2;
            out.push(Effect::Read { tag: THEME_TAG, path: "theme/theme.json".into() });
            out.push(Effect::Read { tag: LAYOUT_TAG, path: "theme/layout.json".into() });
        }
        if let Some(ed) = &mut self.editor {
            let (redraw, outs) = ed.tick(now);
            self.edit_outs(outs, out);
            if redraw {
                self.redraw(out);
            }
        }
        if self.picker.tick(now) {
            self.redraw(out);
        }
        if self.layer == Layer::Search && self.search.tick(now) {
            self.redraw(out);
        }
        if self.onhome_said.as_ref().is_some_and(|(_, until)| now >= *until) {
            self.onhome_said = None;
            self.redraw(out);
        }
        // what a card shows in place of what the topic says (a state asked for, a size tried) goes when its time is up
        let mut changed = false;
        for (_, s) in &mut self.smarts {
            changed |= s.tick(now);
        }
        if changed {
            self.redraw(out);
        }
        self.popup_tick(out);
    }

    pub fn due_at(&self) -> Option<u64> {
        let mut due: Option<u64> = None;
        let mut take = |t: Option<u64>| {
            if let Some(t) = t {
                due = Some(due.map_or(t, |d| d.min(t)));
            }
        };
        if let Some((_, at)) = self.click_press {
            take(Some(at + self.hold_ms));
        }
        if let Some(at) = self.ok_down_at.filter(|_| !self.ok_held && self.hold_applies()) {
            take(Some(at + self.hold_ms));
        }
        if let Some((wid, _, at, false)) = &self.item_press
            && self.smart_of(wid).is_some_and(Smart::can_hold)
        {
            take(Some(at + self.hold_ms));
        }
        for (_, s) in &self.smarts {
            take(s.due_at());
        }
        if self.moved_at > 0 && self.now < self.moved_at + self.rest_ms {
            take(Some(self.moved_at + self.rest_ms));
        }
        if self.started && self.active && self.screen_on {
            take(Some(self.next_poll));
        }
        take(self.editor.as_ref().and_then(Editor::due_at));
        take(self.picker.due_at());
        if self.layer == Layer::Search { take(self.search.due_at()); }
        take(self.stills.due_at(self.camera_stills_visible()));
        take(self.wall.due_at());
        take(self.radar.due_at(self.radar_loops()));
        if self.active && self.unread.titles.len() > 1 && self.strip().items.iter().any(|i| kind_of(i) == strip::TICKER) {
            take(self.ticker.due_at(self.unread.titles.len()));
        }
        take(self.onhome_said.as_ref().map(|(_, until)| *until));
        take(self.popup.as_ref().and_then(|p| p.due_at()));
        // the mark's time left, once a minute
        if self.active && self.screen_on {
            take(self.mark_due);
        }
        // the clock's minute, and its second hand when the analogue face shows one: only while Home is seen (behind an app or with the screen
        // off nothing shows it, and the wake draws it for the time it is)
        if self.active && self.screen_on {
            let step = if super::clock_card::Face::of(self.theme.pointer("/clock/style").and_then(Value::as_str)).has_dial() { 1000 } else { 60_000 };
            take(Some((self.now / step + 1) * step));
        }
        due
    }

    fn topic(&mut self, topic: &str, data: &Value, out: &mut Vec<Effect>) {
        match topic {
            "foreground" => {
                let home = data.get("home").and_then(Value::as_bool).unwrap_or(false);
                let covered = data.get("covered").and_then(Value::as_bool).unwrap_or(!home);
                let active = home && !covered;
                if active != self.active {
                    self.active = active;
                    if active {
                        self.launching = None;
                        self.focus.ensure();
                        self.next_poll = self.now;
                        self.wall.read_manifest(self.now);
                    } else {
                        self.reset_ok();
                        self.close_all();
                        // a press or a lifted card does not wait for Home to come back
                        for (_, s) in &mut self.smarts {
                            s.leave();
                        }
                    }
                    self.redraw(out);
                }
            }
            "wall" => {
                self.wall_topic = data.get("hole").and_then(Value::as_bool).unwrap_or(false);
            }
            "screen" => {
                let on = data.get("on").and_then(Value::as_bool).unwrap_or(true);
                // "Who's watching?" on wake, when the owner asked for it and Home is in front: the picker is resident, so it shows
                // on the next frame
                if on && !self.screen_on && self.picker.picker_on_wake && self.active && self.layer == Layer::None {
                    self.open_picker(out);
                }
                if on != self.screen_on {
                    self.screen_on = on;
                    // the wallpaper is held or let go in Home's next drawing (`wallpaper_held`)
                    self.redraw(out);
                }
            }
            // the Home key while Home is in front: with a layer open, all of them close; with nothing open on Home and the task manager on offer (the compositor says so), the task manager
            "homekey" => {
                if self.active && self.layer != Layer::None {
                    // whatever is open on Home closes at once, not a step at a time: Home's front, as it was before it
                    self.close_all();
                    self.focus.ensure();
                    self.redraw(out);
                } else if data.get("switcher").and_then(Value::as_bool) == Some(true) && self.at_rest() {
                    self.requests.push(Request::Switcher);
                }
            }
            // the keyboard hook: text typed by another keyboard (the Panels' own, a phone) lands in the search field while it is up;
            // a trailing newline is Done
            "keyboard.text" => {
                if self.layer == Layer::Search
                    && let Some(text) = data.get("text").and_then(Value::as_str)
                {
                    let text = text.to_owned();
                    let o = self.search.hook_text(&text);
                    self.search_out(o, out);
                    // the answers the text has made are keys' stops now
                    if self.layer == Layer::Search {
                        self.search.register(&mut self.focus);
                    }
                    self.redraw(out);
                }
            }
            "cursor" => {
                let v = data.get("visible").and_then(Value::as_bool).unwrap_or(false);
                if v != self.cursor_visible {
                    self.cursor_visible = v;
                    if !v {
                        self.focus.pointer_gone();
                        self.redraw(out);
                    }
                }
            }
            _ => {}
        }
    }

    fn luna(&mut self, tag: u64, payload: &Value, out: &mut Vec<Effect>) {
        match tag {
            LP_TAG | LP_FALLBACK_TAG => {
                if let Some(list) = payload.get("launchPoints").and_then(Value::as_array) {
                    if tag == LP_FALLBACK_TAG && !self.dock.points.is_empty() {
                        return;
                    }
                    if self.dock.moving {
                        return;
                    }
                    let on_dock = self.focus_on_dock();
                    self.dock.set_points(list, &self.theme);
                    self.apps.set_points(&self.dock, &self.theme);
                    self.register_dock();
                    self.keep_dock_focus(on_dock);
                    self.redraw(out);
                }
            }
            _ => {}
        }
    }

    fn helper(&mut self, topic: &str, data: &Value, out: &mut Vec<Effect>) {
        match topic {
            "up" => self.helper_up = data.as_bool().unwrap_or(false),
            crate::clock_topic::TOPIC => {
                self.clock = crate::clock_topic::ClockData::from_topic(data);
                if self.layer == Layer::Clock {
                    self.redraw(out);
                }
            }
            "weather" => self.weather = data.clone(),
            "weather.more" => {
                self.weather_more = data.clone();
                if self.layer == Layer::Weather {
                    self.redraw(out);
                }
            }
            "calendar" => {
                self.cal.set_topic(data);
                if self.layer == Layer::Calendar {
                    self.redraw(out);
                }
            }
            "news" => self.news = data.clone(),
            crate::dnd::TOPIC => {
                self.dnd = crate::dnd::Dnd::from_json(data);
                self.sync_mark(out);
            }
            crate::tuner_use::TOPIC => {
                let was = self.tuner_glyphs();
                self.tuner = crate::tuner_use::TunerUse::from_json(data);
                if self.tuner_glyphs() != was {
                    self.register();
                    self.redraw(out);
                }
            }
            "plugins" => {
                let was_off = self.ha_off();
                self.plugins.insert(topic.to_owned(), data.clone());
                // the Home Assistant plugin was switched: the Smart home card comes or goes
                if self.ha_off() != was_off {
                    self.layout_rev += 1;
                    self.register();
                    self.redraw(out);
                }
            }
            "cameras" => {
                let was_off = self.cameras_off();
                self.cameras = data.clone();
                self.feed_smarts();
                // the Cameras plugin was switched: its status button comes or goes
                if self.cameras_off() != was_off {
                    self.layout_rev += 1;
                    self.register();
                    self.redraw(out);
                }
            }
            "onhome_arrange" => {
                self.onhome_arrange = data.clone();
                for (_, s) in &mut self.smarts {
                    s.set_arrangement(data);
                }
                self.redraw(out);
            }
            "onhome" => {
                self.onhome = data.clone();
                self.feed_smarts();
                // the thing whose sheet is open is gone from Home: the sheet goes with it; a lamp's colours are the sheet's own again once the
                // person lets go of them
                if self.layer == Layer::OnHome {
                    if self.onhome_sheet_gone() {
                        self.close_layer();
                    } else if let Some(tile) = self.sheet_tile() {
                        let now = self.now;
                        if let Some(p) = self.popup.as_mut() {
                            p.sync(&tile, now);
                        }
                    }
                }
                self.redraw(out);
            }
            "voice" => {
                self.voice_ready = data.get("ready").and_then(Value::as_bool) == Some(true);
                // words heard open the search with them (`voiceFill`), or fill the sheet that is up
                if data.get("state").and_then(Value::as_str) == Some("heard")
                    && let Some(text) = data.get("text").and_then(Value::as_str).filter(|t| !t.is_empty())
                {
                    let text = text.to_owned();
                    if self.layer != Layer::Search && self.active {
                        self.open_search(out);
                    }
                    if self.layer == Layer::Search {
                        let o = self.search.hook_text(&text);
                        self.search_out(o, out);
                        self.search.register(&mut self.focus);
                    }
                }
            }
            "profiles" => {
                let before = self.switched_at;
                let previous = self.dashboard_identity().map(|(id, stamp)| (id.to_owned(), stamp));
                self.profiles = data.clone();
                let signed_in = self.dashboard_identity();
                let changed_profile = previous.as_ref().is_some_and(|(id, stamp)| Some((id.as_str(), *stamp)) != signed_in);
                if self.dashboard_open.as_ref().is_some_and(|open| signed_in != Some((open.profile.as_str(), open.created)))
                    || self.dashboard_edit.as_ref().is_some_and(|edit| signed_in != Some(edit.guard.identity()))
                    || (signed_in.is_some() && self.editor.is_some() && self.dashboard_edit.is_none())
                {
                    self.close_all();
                }
                if let Some(live) = self.live_profile().cloned()
                    && self.kept_profile.as_ref() != Some(&live)
                {
                    out.push(Effect::Write { path: "last-profile.json".into(), text: live.to_string() });
                    self.kept_profile = Some(live);
                }
                self.switched_at = data.get("switchedAt").and_then(Value::as_u64);
                self.picker.set_profiles(data);
                // a change of person: the working copy is the new person's, read at once; what was open closes
                if changed_profile || before.is_some() && self.switched_at != before
                {
                    self.close_all();
                    self.next_poll = self.now;
                    self.poll_outstanding = 0;
                    self.picker.switched(self.now);
                }
                self.register();
            }
            _ => return,
        }
        self.redraw(out);
    }

    fn fetched(&mut self, tag: u64, status: u16, data: &Value, out: &mut Vec<Effect>) {
        if self.dash_sheet.as_ref().is_some_and(|s| s.sent.as_ref().is_some_and(|(t, _)| *t == tag)) {
            self.dash_answered(status, data, out);
            return;
        }
        if self.dashboard_open.as_ref().is_some_and(|open| matches!(open.load, dashboard::Load::Fetching(t) if t == tag)) {
            self.dashboard_loaded(status, data, out);
            return;
        }
        if self.dashboard_edit.as_ref().is_some_and(|edit| edit.tag == Some(tag)) {
            self.dashboard_saved(status, data, out);
            return;
        }
        match tag {
            THEME_TAG => {
                self.poll_outstanding = self.poll_outstanding.saturating_sub(1);
                if status == 200 {
                    let text = data.to_string();
                    if text != self.theme_text {
                        self.theme_text = text;
                        let mut file = data.clone();
                        if let Some(preview) = &self.theme_preview {
                            crate::host::theme::merge_one_level(&mut file, preview);
                        }
                        let merged = lumatv_tokens::Tokens::from_json(&file).json().clone();
                        self.set_theme(merged);
                        self.redraw(out);
                    }
                }
            }
            LAYOUT_TAG => {
                self.poll_outstanding = self.poll_outstanding.saturating_sub(1);
                if self.editor.is_some() || !matches!(status, 200 | 404) {
                    return;
                }
                let current = (status == 200).then_some(data);
                if current != self.layout_file.as_deref() {
                    self.apply_file_layout(current.unwrap_or(&Value::Null));
                    self.layout_file = current.cloned().map(std::rc::Rc::new);
                    self.redraw(out);
                }
            }
            KEPT_PROFILE_TAG if status == 200 => {
                // only what the helper has not said yet: a live profile is newer than the file
                if self.kept_profile.is_none() && data.get("id").is_some() {
                    self.kept_profile = Some(data.clone());
                    self.register();
                    self.redraw(out);
                }
            }
            TINT_TAG if status == 200 => {
                self.tint = data.clone();
                self.redraw(out);
            }
            SWITCH_TAG if self.picker.answered(status, data, self.now) => self.redraw(out),
            UNLOCK_TAG => {
                // the helper's token for the shell, read now that the person said Unlock: the one request that unlocks
                let id = self.unlock_of.take();
                match (id, data.get("token").and_then(Value::as_str).filter(|_| status == 200)) {
                    (Some(id), Some(token)) => out.push(Effect::Request { tag: ONHOME_TAG, method: "POST".into(), path: "/v1/onhome/unlock".into(), body: Some(json!({"id": id, "token": token})) }),
                    (Some(_), None) => {
                        self.onhome_said = Some(("The TV cannot unlock from here".into(), self.now + 4000));
                        self.redraw(out);
                    }
                    _ => {}
                }
            }
            HISTORY_TAG => {
                if self.popup.as_mut().is_some_and(|p| p.arrived(status, data)) {
                    self.popup_do(|p, c, now| p.fit(c, now));
                    self.redraw(out);
                }
            }
            SERIES_TAG if status == 200 => {
                let now = self.now;
                let shown = data.get("history").is_some_and(|doc| self.smarts.iter_mut().fold(false, |any, (_, s)| s.set_series(doc, now) || any));
                if shown {
                    self.redraw(out);
                }
            }
            ONHOME_TAG if status != 200 => {
                let words = data.pointer("/error/message").and_then(Value::as_str).filter(|w| !w.is_empty()).unwrap_or("Home Assistant did not do that").to_owned();
                self.onhome_said = Some((words.clone(), self.now + 4000));
                if let Some(p) = self.popup.as_mut() {
                    p.say(&words, self.now);
                }
                self.redraw(out);
            }
            t if (ACT_TAG..ACT_TAG + 0x1_0000).contains(&t) => self.act_answered(t, status, data, out),
            ARRANGE_TAG if status != 200 => {
                // the arrangement that was shown at once is not the profile's: it comes back as the helper has it
                for (_, s) in &mut self.smarts {
                    s.forget_arrangement();
                }
                let words = data.pointer("/error/message").and_then(Value::as_str).filter(|w| !w.is_empty()).unwrap_or("The arrangement was not changed").to_owned();
                self.onhome_said = Some((words, self.now + 4000));
                self.redraw(out);
            }
            _ => {}
        }
    }

    // ---- keys
    fn dir_of(name: &str) -> Option<Dir> {
        Some(match name {
            "up" => Dir::Up,
            "down" => Dir::Down,
            "left" => Dir::Left,
            "right" => Dir::Right,
            _ => return None,
        })
    }

    /// A kind above Home owned this key or pointer sample: what Home held of it is let go, so a press it saw before the owner opened is not
    /// a hold or a click that comes after the owner has closed.
    pub fn input_taken(&mut self, input: &Input) {
        match input {
            Input::Key { name, .. } if name == "ok" => self.reset_ok(),
            Input::Pointer { .. } => {
                self.pointer_down = false;
                self.click_press = None;
                self.dock_drag = None;
                if let Some(ed) = &mut self.editor { ed.cancel_pointer(); }
            }
            _ => {}
        }
    }

    fn reset_ok(&mut self) {
        self.ok_down_at = None;
        self.ok_held = false;
        if self.dock.moving {
            self.dock.cancel_move();
            self.register_dock();
        }
    }

    pub fn key(&mut self, name: &str, down: bool, repeat: bool, out: &mut Vec<Effect>) {
        if !self.active {
            if name == "ok" && !down {
                self.reset_ok();
            }
            return;
        }
        // a notch of the Magic Remote's wheel, with its direction: the smart-home card under the pointer scrolls
        if name == "wheelup" || name == "wheeldown" {
            if down && !repeat {
                self.wheel(name == "wheeldown", out);
            }
            return;
        }
        if self.layer == Layer::Search {
            if down { self.focus.key(); }
            let before = self.search.visual_state();
            let result = self.search.input(name, down, repeat, &mut self.focus, self.now);
            self.search_out(result, out);
            if self.layer != Layer::Search || self.search.visual_state() != before { self.redraw(out); }
            return;
        }
        if let Some(d) = name.chars().next().filter(|c| c.is_ascii_digit() && name.len() == 1) {
            if down && !repeat {
                if self.layer == Layer::Picker {
                    self.picker_key(name, None, out);
                    self.redraw(out);
                } else if self.layer == Layer::Clock {
                    if self.cpage.digit(d) {
                        self.redraw(out);
                    }
                } else if self.layer != Layer::Weather {
                    self.digit(d, out);
                }
            }
            return;
        }
        // the on-screen remote's key: it opens over Home with nothing else open (`LumaHome.qml`'s `remoteKeyPressed`)
        if name == "screenremote" {
            if down && !repeat && self.layer == Layer::None && self.editor.is_none() && self.inner.is_none() && !self.dock.moving {
                self.notes.push(Note::Remote);
                self.redraw(out);
            }
            return;
        }
        if name == "ok" {
            if down {
                if repeat || self.ok_down_at.is_some() {
                    return;
                }
                self.ok_down_at = Some(self.now);
                self.ok_held = false;
                // the item in front is pressed before its press lands: the card shows it in this frame (a sheet over the card has the keys, and
                // an OK in it presses nothing under it: the press would outlive the sheet and land on the item it was left on, not the one in front then)
                if let Some(wid) = self.onhome_inner().filter(|_| self.layer == Layer::None) {
                    let now = self.now;
                    if let Some(s) = self.smart_mut(&wid) {
                        s.press_down(now);
                    }
                    self.redraw(out);
                }
                return;
            }
            // a release with no press of Home's before it is the end of a press that another kind took (it closed as the press came): no OK
            let Some(at) = self.ok_down_at else {
                return;
            };
            // a release that comes after the hold's time without a tick in between (a slow frame) is the hold's release
            if !self.ok_held && self.now >= at + self.hold_ms && self.hold_applies() {
                self.ok_held = true;
                self.hold(out);
            }
            let held = self.ok_held;
            self.ok_down_at = None;
            self.ok_held = false;
            if held {
                self.redraw(out);
                return;
            }
            self.focus.key();
            self.action("ok", out);
            return;
        }
        if !down {
            return;
        }
        if repeat && name == "back" {
            return;
        }
        if name == "back" || name == "menu" || name == "search" {
            self.focus.key();
        }
        self.action(name, out);
    }

    /// A press of OK held `hold_ms`: a tile's options on the dock and in the library, the layout editor on a card.
    fn hold(&mut self, out: &mut Vec<Effect>) {
        match self.layer {
            Layer::Apps => {
                if let Some(app) = self.apps.focused_app() {
                    self.open_menu(app, "library", out);
                }
            }
            Layer::None if self.onhome_inner().is_some() => self.smart_hold(out),
            // inside an entered widget a hold keeps its own meaning, which for these is none
            Layer::None if self.inner.is_some() => {}
            Layer::None => match self.focus.current() {
                Some(id) if Self::dock_index_of(id).is_some() => {
                    if !self.dock.moving {
                        self.open_tile_menu(out);
                    }
                }
                Some(id) if self.widget_of(id).is_some() => {
                    let wid = self.widget_of(id).unwrap_or("").to_owned();
                    self.edit_home(&wid, out);
                }
                _ => {}
            },
            _ => {}
        }
    }

    fn action(&mut self, name: &str, out: &mut Vec<Effect>) {
        self.moved_at = self.now;
        self.rest_drawn = false;
        let dir = Self::dir_of(name);
        match self.layer {
            Layer::Apps => self.apps_key(name, dir, out),
            Layer::Search => self.search_key(name, dir, out),
            Layer::Edit => self.edit_key(name, dir, out),
            Layer::Picker => self.picker_key(name, dir, out),
            Layer::Menu => self.menu_key(name, out),
            Layer::Dashboards => self.dash_key(name, out),
            Layer::Confirm => self.confirm_key(name, dir, out),
            Layer::Popover => self.popover_key(name, dir),
            Layer::Weather => self.weather_key(name, dir, out),
            Layer::Calendar => self.calendar_key(name, dir, out),
            Layer::Clock => self.clock_key(name, dir, out),
            Layer::OnHome => self.sheet_key(name, out),
            Layer::None => self.home_key(name, dir, out),
        }
        self.redraw(out);
    }

    fn home_key(&mut self, name: &str, dir: Option<Dir>, out: &mut Vec<Effect>) {
        if name == "menu" {
            if let Some(wid) = self.onhome_inner() {
                // the item in front opens its pop-up, as a hold does
                self.smart_key(&wid, name, out);
            } else if self.focus.current().is_some_and(|id| Self::dock_index_of(id).is_some()) {
                self.open_tile_menu(out);
            } else {
                self.open_apps(out);
            }
            return;
        }
        if name == "search" {
            self.open_search(out);
            return;
        }
        // a card's inner focus: the content has the keys until Back
        if let Some(wid) = self.inner.clone() {
            if self.kind_of(&wid) == "onhome" {
                self.smart_key(&wid, name, out);
                return;
            }
            if name == "back" && self.weather_open.take().is_some() {
                return;
            }
            if name == "back" || !self.inner_key(&wid, name, out) {
                self.inner = None;
                self.inner_index = None;
                self.weather_open = None;
            }
            return;
        }
        let Some(cur) = self.focus.current().or_else(|| self.focus.ensure()) else { return };
        if let Some(i) = Self::dock_index_of(cur) {
            self.dock.index = i;
            if self.dock.moving {
                match (name, dir) {
                    ("ok", _) => {
                        self.dock_drag = None;
                        if let Some(order) = self.dock.end_move() {
                            self.keep_apps(json!({"dockOrder": order}), out);
                        }
                    }
                    ("back", _) => {
                        self.dock_drag = None;
                        self.dock.cancel_move();
                    }
                    (_, Some(d)) => {
                        let (dx, dy) = match d {
                            Dir::Left => (-1, 0),
                            Dir::Right => (1, 0),
                            Dir::Up => (0, -1),
                            Dir::Down => (0, 1),
                        };
                        self.dock.move_held(dx, dy);
                    }
                    _ => {}
                }
                self.register_dock();
                let id = Id(DOCK_ID + self.dock.index as u32);
                self.focus.focus(id);
                return;
            }
            match (name, dir) {
                ("ok", _) => self.activate_tile(out),
                ("back", _) => {
                    let x = self.dock_rect().map_or(0.0, |r| r.x as f32) + self.dock.focus_centre_x();
                    self.focus_lowest_card_by_x(x);
                }
                (_, Some(d)) => {
                    let roll = match d {
                        Dir::Left => self.dock.rolled(-1),
                        Dir::Right => self.dock.rolled(1),
                        Dir::Down => self.dock.below(),
                        _ => None,
                    };
                    if let Some(i) = roll {
                        // past a row's end the focus goes to the next row's first tile, and Down from a column with nothing below to the row's last tile; the dock scrolls to it and the glide eases on the shared flow
                        self.focus.key();
                        self.dock.focus(i);
                        self.register_dock();
                        self.focus.focus(Id(DOCK_ID + i as u32));
                    } else if let Moved::To(_, to) = self.focus.step(d)
                        && let Some(i) = Self::dock_index_of(to)
                    {
                        self.dock.focus(i);
                        self.register_dock();
                    }
                }
                _ => {}
            }
            return;
        }
        if let Some(wid) = self.widget_of(cur).map(str::to_owned) {
            match (name, dir) {
                ("ok", _) => {
                    if self.has_inner(&wid) {
                        if self.kind_of(&wid) == "onhome"
                            && let Some(s) = self.smart_mut(&wid)
                        {
                            s.enter();
                        }
                        self.inner = Some(wid);
                    } else {
                        self.activate_card(&wid, out);
                    }
                }
                (_, Some(d @ (Dir::Left | Dir::Right))) => self.widget_side(cur, d),
                (_, Some(d)) => {
                    if let Moved::To(_, to) = self.focus.step(d)
                        && let Some(i) = Self::dock_index_of(to)
                    {
                        self.dock.focus(i);
                        self.register_dock();
                    }
                }
                _ => {}
            }
            return;
        }
        // the status bar
        match (name, dir) {
            ("ok", _) => {
                let i = (cur.0 - STATUS_ID) as usize;
                let kind = self.status_items().get(i).and_then(|it| it.get("type")).and_then(Value::as_str).unwrap_or("").to_owned();
                match kind.as_str() {
                    "profile" => self.open_picker(out),
                    "search" => self.open_search(out),
                    "settings" => self.requests.push(Request::Quick),
                    "notifications" => self.requests.push(Request::Notifications),
                    "cameras" => self.requests.push(Request::CameraList),
                    strip::SOURCE => {
                        let source = self.status_items().get(i).and_then(|it| it.get("source")).and_then(Value::as_str).unwrap_or("").to_owned();
                        self.requests.push(Request::NotificationsAt(source));
                    }
                    strip::TICKER => self.requests.push(self.ticker_title().map_or(Request::Notifications, |t| Request::NotificationsAt(t.source.clone()))),
                    strip::MORE => self.requests.push(Request::Notifications),
                    _ => {}
                }
            }
            (_, Some(d)) => {
                if let Moved::To(_, to) = self.focus.step(d)
                    && let Some(i) = Self::dock_index_of(to)
                {
                    self.dock.focus(i);
                    self.register_dock();
                }
            }
            _ => {}
        }
    }

    /// Enter the visible edge of a dock beside a card, not the dock's last-used tile.
    fn widget_side(&mut self, from: Id, dir: Dir) {
        self.focus.key();
        let Some(frame) = self.focus.frame(from) else { return };
        let visible = self.dock.scroll_row..self.dock.scroll_row + self.dock.visible_rows();
        let best = self.focus.beam_candidates(from, frame, dir).filter_map(|(id, target)| {
            let distance = if let Some(i) = Self::dock_index_of(id) {
                if !visible.contains(&self.dock.row_of(i)) {
                    return None;
                }
                // Among the tiles at the near edge, enter on the uppermost visible row in the beam.
                if dir == Dir::Left { (frame.x - target.right()).max(0.0) } else { (target.x - frame.right()).max(0.0) }
            } else if self.widget_of(id).is_some() {
                Focus::cost(&frame, &target, dir)
            } else {
                return None;
            };
            Some((distance, target.y, id))
        }).min_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.total_cmp(&b.1)));
        if let Some((_, _, to)) = best {
            self.focus.focus(to);
            if let Some(i) = Self::dock_index_of(to) {
                self.dock.focus(i);
                self.register_dock();
            }
        }
    }

    /// Entering the cards from the dock: the card whose bottom edge is nearest the dock, by x.
    fn focus_lowest_card_by_x(&mut self, x: f32) {
        let area = grid::area(&self.drawn_layout());
        let mut best: Option<(f32, Id)> = None;
        for e in self.cards() {
            let r = self.rect(&e);
            let score = ((r.x + r.w / 2) as f32 - x).abs() + ((area.y + area.h) - (r.y + r.h)) as f32 * 2.0;
            if let Some(id) = self.widget_id(&e.id)
                && best.is_none_or(|b| score < b.0)
            {
                best = Some((score, id));
            }
        }
        if let Some((_, id)) = best {
            self.focus.focus(id);
        }
    }

    /// Quick Access (`remote.quickAccess.on`): a digit says what it opens in a toast, and one with nothing behind it asks what to give it.
    fn access_on(&self) -> bool {
        self.theme.pointer("/remote/quickAccess/on").and_then(Value::as_bool) == Some(true)
    }

    /// The app the owner gave `digit` (`remote.quickAccess.slots`): it comes before the dock's tile of that number.
    fn access_slot(&self, digit: &str) -> Option<String> {
        self.theme.pointer(&format!("/remote/quickAccess/slots/{digit}")).and_then(Value::as_str).filter(|s| !s.is_empty()).map(str::to_owned)
    }

    /// The apps no digit opens yet, for the question: the dock's order then the rest by name, hidden ones left out, at most `n`.
    fn access_picks(&self, n: usize) -> Vec<Pick> {
        let mut used: Vec<String> = self.theme.pointer("/remote/quickAccess/slots").and_then(Value::as_object).map(|o| o.values().filter_map(Value::as_str).map(str::to_owned).collect()).unwrap_or_default();
        used.extend(self.dock.ids().into_iter().take(10));
        self.apps.all().iter().filter(|a| !a.hidden && !used.contains(&a.id)).take(n).map(|a| Pick { id: a.id.clone(), title: a.title.clone(), icon: a.icon.clone() }).collect()
    }

    fn digit(&mut self, d: char, out: &mut Vec<Effect>) {
        if self.layer != Layer::None || self.theme.pointer("/remote/numberKeys").and_then(Value::as_bool) == Some(false) || self.dock.moving {
            return;
        }
        let digit = d.to_string();
        let i = if d == '0' { 9 } else { (d as u8 - b'1') as usize };
        if self.access_on() {
            if let Some(app) = self.access_slot(&digit).and_then(|id| self.apps.by_id(&id).cloned()) {
                self.launch(&app.id, &app.params, &app.title, out);
                self.notes.push(Note::Toast { digit, title: app.title, line: "Opening.".into() });
                self.redraw(out);
                return;
            }
            if self.access_slot(&digit).is_none() && i >= self.dock.points.len() {
                self.notes.push(Note::Ask { digit, picks: self.access_picks(4) });
                self.redraw(out);
                return;
            }
        }
        if !self.dock.focus(i) {
            return;
        }
        self.register_dock();
        self.focus.focus(Id(DOCK_ID + i as u32));
        let title = self.dock.focused().map(|p| if p.title.is_empty() { p.id.clone() } else { p.title.clone() }).unwrap_or_default();
        self.activate_tile(out);
        // the Apps tile opens the library, which is not a launch to say anything about
        if self.access_on() && self.layer == Layer::None {
            self.notes.push(Note::Toast { digit, title, line: "Opening.".into() });
        }
        self.redraw(out);
    }

    fn activate_tile(&mut self, out: &mut Vec<Effect>) {
        let Some(p) = self.dock.focused().cloned() else { return };
        if p.id == APPS_TILE {
            self.open_apps(out);
            return;
        }
        self.launch(&p.id, &p.params, &p.title, out);
    }

    /// Opens an app: the launch screen is told what it is and where its tile is, and the layers over Home close.
    fn launch(&mut self, id: &str, params: &Value, title: &str, out: &mut Vec<Effect>) {
        let icon = self.dock.points.iter().find(|p| p.id == id).map(|p| p.icon.clone()).or_else(|| self.apps.by_id(id).map(|a| a.icon.clone())).unwrap_or_default();
        let tile = self.launch_tile(id);
        self.notes.push(Note::Launch { id: id.to_owned(), title: if title.is_empty() { id.to_owned() } else { title.to_owned() }, icon, tile });
        self.start_app(id, params, title, out);
    }

    /// Opens an app with no launch screen (the web search and the browser: nothing of LumaTV's own to show while it opens).
    fn start_app(&mut self, id: &str, params: &Value, title: &str, out: &mut Vec<Effect>) {
        self.launching = Some(title.to_owned());
        self.close_all();
        out.push(Effect::Luna { tag: LAUNCH_TAG, uri: format!("{APP_MGR}/launch"), payload: json!({"id": id, "params": params}), subscribe: false });
        out.push(Effect::Log(format!("launch {id}")));
    }

    /// Where the dock's tile of `id` is on the screen when the card of its app is to grow out of it: the tile that has the focus is lifted by
    /// `focus.tileScale` about its centre, and the card grows out of what is drawn, not out of its place. None for an app that is not on the dock
    /// or whose row is scrolled out of the card.
    fn launch_tile(&self, id: &str) -> Option<Tile> {
        let i = self.dock.points.iter().position(|p| p.id == id)?;
        let row = self.dock.row_of(i);
        if row < self.dock.scroll_row || row >= self.dock.scroll_row + self.dock.visible_rows() {
            return None;
        }
        let card = self.dock_rect()?;
        let tokens = lumatv_tokens::Tokens::from_json(&self.theme);
        let lifted = self.layer == Layer::None && self.focus.current() == Some(Id(DOCK_ID + i as u32));
        let k = if lifted { tokens.focus.tile_scale } else { 1.0 };
        let (sx, sy) = self.dock.slot(i);
        let side = self.dock.tile as f32;
        let (cx, cy) = (card.x as f32 + sx as f32 + side / 2.0, card.y as f32 + sy as f32 - self.dock.scroll_px() + side / 2.0);
        Some(Tile { x: cx - side * k / 2.0, y: cy - side * k / 2.0, w: side * k, h: side * k, radius: tokens.radius(lumatv_tokens::Radius::Tile) * k })
    }

    /// What the extras asked of Home: a pick of the question is kept as the digit's app and opens, More is Settings at its remote page.
    pub fn extras_intent(&mut self, intent: Intent, out: &mut Vec<Effect>) {
        match intent {
            Intent::Assign { digit, app } => {
                let mut slots = self.theme.pointer("/remote/quickAccess/slots").cloned().filter(Value::is_object).unwrap_or_else(|| json!({}));
                slots[&digit] = json!(app);
                let cfg = json!({"on": self.access_on(), "slots": slots});
                if !self.theme.get("remote").is_some_and(Value::is_object) {
                    self.theme["remote"] = json!({});
                }
                self.theme["remote"]["quickAccess"] = cfg.clone();
                out.push(Effect::Theme { tag: ACCESS_TAG, patch: json!({"remote": {"quickAccess": cfg}}) });
                if let Some(a) = self.apps.by_id(&app).cloned() {
                    self.launch(&a.id, &a.params, &a.title, out);
                    self.notes.push(Note::Toast { digit, title: a.title, line: "Assigned. Opening.".into() });
                }
            }
            Intent::More(_) => self.requests.push(Request::SettingsPage("remote".into())),
        }
        self.redraw(out);
    }

    /// Whether Search was just opened and wants the Settings pages (the shell answers with [`Home::set_search_pages`]).
    pub fn take_pages_wanted(&mut self) -> bool {
        std::mem::take(&mut self.pages_wanted)
    }

    /// The Settings pages Search may answer with: kept, and given to the sheet when it is up.
    pub fn set_search_pages(&mut self, pages: Vec<Value>) {
        self.search.set_pages(pages.clone());
        self.search_pages = pages;
        if self.layer == Layer::Search { self.search.register(&mut self.focus); }
        self.dirty = true;
    }

    /// What the extras are to be told since the last take.
    pub fn take_notes(&mut self) -> Vec<Note> {
        std::mem::take(&mut self.notes)
    }

    fn keep_apps(&mut self, part: Value, out: &mut Vec<Effect>) {
        let mut apps = self.theme.get("apps").cloned().unwrap_or_else(|| json!({}));
        lumatv_tokens::merge(&mut apps, &part);
        self.theme["apps"] = apps.clone();
        let on_dock = self.focus_on_dock();
        self.dock.refresh(&self.theme);
        self.apps.set_points(&self.dock, &self.theme);
        self.register_dock();
        self.keep_dock_focus(on_dock);
        // the owner's file plus the patch, one level deep
        let mut file: Value = serde_json::from_str(&self.theme_text).unwrap_or_else(|_| json!({}));
        if !file.is_object() {
            file = json!({});
        }
        let mut fa = file.get("apps").cloned().unwrap_or_else(|| json!({}));
        lumatv_tokens::merge(&mut fa, &part);
        file["apps"] = fa;
        let text = serde_json::to_string_pretty(&file).unwrap_or_default() + "\n";
        self.theme_text = file.to_string();
        out.push(Effect::Write { path: "theme/theme.json".into(), text });
    }

    // ---- cards
    fn has_inner(&self, wid: &str) -> bool {
        match self.cards().iter().find(|e| e.id == wid).map(|e| e.kind.as_str()) {
            Some("news") => true,
            Some("onhome") => self.smart_of(wid).is_some_and(|s| !s.items().is_empty()),
            // with a week it is entered; without one (no reading yet) OK opens the full-screen view
            Some("weather") => self.weather.pointer("/doc/display/days").and_then(Value::as_array).is_some_and(|d| !d.is_empty()),
            _ => false,
        }
    }

    /// What the person has done in the weather card `wid`: whether the focus is on the reading or on a day, and which day is open; nothing while the card is not entered.
    pub fn weather_look(&self, wid: &str) -> super::weather_card::Look {
        let mine = self.inner.as_deref() == Some(wid);
        let i = self.inner_index.unwrap_or(1);
        super::weather_card::Look { head: mine && i == 0, focus: (mine && i > 0).then(|| i - 1), open: if mine { self.weather_open } else { None } }
    }

    /// The type of the card `wid`.
    fn kind_of(&self, wid: &str) -> String {
        self.cards().iter().find(|e| e.id == wid).map(|e| e.kind.clone()).unwrap_or_default()
    }

    /// The smart-home tiles, as the helper lists them.
    pub fn onhome_tiles(&self) -> Vec<Value> {
        super::onhome::tiles(&self.onhome)
    }

    /// How many tiles the helper lists: the report counted them by copying all of them, 75 us of the host's thread each time it was built.
    pub fn onhome_tile_count(&self) -> usize {
        super::onhome::tile_count(&self.onhome)
    }

    /// What the card says of the last control that was refused, while it is said.
    pub fn onhome_notice(&self) -> Option<&str> {
        self.onhome_said.as_ref().map(|(w, _)| w.as_str())
    }

    /// The id of the thing whose sheet is open, whatever kind of sheet it is.
    fn sheet_id(&self) -> Option<&str> {
        self.popup.as_ref().map(|p| p.id.as_str())
    }

    /// The tile the open sheet is for, as the topic has it now.
    pub fn sheet_tile(&self) -> Option<Value> {
        let id = self.sheet_id()?;
        self.onhome_tiles().into_iter().find(|t| t.get("id").and_then(Value::as_str) == Some(id))
    }

    /// Whether a turn of the wheel does something on Home now: a smart-home card has more than it shows.
    pub fn wheel_scrolls(&self) -> bool {
        self.active && self.layer == Layer::None && self.smarts.iter().any(|(_, s)| s.plan().max_offset() > 0)
    }

    /// Whether the keys of the map page that Home has to ask the compositor for by name are in use: the wheel zooms the map and the channel keys step
    /// its loop.
    pub fn radar_takes_keys(&self) -> bool {
        self.active && self.layer == Layer::Weather && self.wview.page == super::weather_view::Page::Radar
    }

    /// A notch of the wheel: the smart-home card under the pointer scrolls a stride, the other way back; on the map it zooms, about the pointer when the
    /// pointer is shown and about the middle of the map when not (a wheel turned towards the viewer zooms out).
    fn wheel(&mut self, down: bool, out: &mut Vec<Effect>) {
        if self.layer == Layer::Weather {
            if self.radar_takes_keys() && self.radar.open {
                let anchor = self.cursor_visible.then_some(self.pointer_at);
                let by = if down { -WHEEL_STEP } else { WHEEL_STEP };
                out.extend(self.radar.zoom_by(by, anchor, self.now));
                self.redraw(out);
            }
            return;
        }
        if self.layer != Layer::None {
            return;
        }
        let (x, y) = self.pointer_at;
        let by = if down { 1 } else { -1 };
        if let Some((_, s)) = self.smarts.iter_mut().find(|(_, s)| s.contains(x, y))
            && s.scroll(by)
        {
            self.redraw(out);
        }
    }

    fn send_act(&mut self, act: &super::onhome::Act, out: &mut Vec<Effect>) {
        out.push(Effect::Request { tag: ONHOME_TAG, method: "POST".into(), path: "/v1/onhome/act".into(), body: Some(json!({"id": act.id, "verb": act.verb, "value": act.value})) });
    }

    /// How long OK is held for a hold: the cue on an item that has one runs as long.
    pub fn hold_ms(&self) -> u64 {
        self.hold_ms
    }

    // ---- the smart-home card

    /// The state of the smart-home card `wid`.
    pub fn smart_of(&self, wid: &str) -> Option<&Smart> {
        self.smarts.iter().find(|(id, _)| id == wid).map(|(_, s)| s)
    }

    fn smart_mut(&mut self, wid: &str) -> Option<&mut Smart> {
        self.smarts.iter_mut().find(|(id, _)| id == wid).map(|(_, s)| s)
    }

    /// The card with the inner focus, when it is a smart-home card.
    fn onhome_inner(&self) -> Option<String> {
        self.inner.clone().filter(|w| self.kind_of(w) == "onhome")
    }

    /// Whether a held OK is something: on an item with nothing under a hold it is a press, made when OK is released.
    fn hold_applies(&self) -> bool {
        match self.onhome_inner() {
            Some(wid) if self.layer == Layer::None => self.smart_of(&wid).is_some_and(Smart::can_hold),
            _ => true,
        }
    }

    /// The item of a smart-home card under the pointer, with its card.
    fn smart_hit(&self, x: f32, y: f32) -> Option<(String, usize)> {
        self.smarts.iter().find_map(|(wid, s)| s.hit(x, y).map(|i| (wid.clone(), i)))
    }

    /// The pointer went down on the item `i` of the card `wid`: the card is entered with it in front and pressed.
    fn press_item(&mut self, wid: &str, i: usize) {
        let now = self.now;
        if let Some(id) = self.widget_id(wid) {
            self.focus.focus(id);
        }
        if let Some(s) = self.smart_mut(wid) {
            s.press_item(i, now);
        }
        self.inner = Some(wid.to_owned());
        self.item_press = Some((wid.to_owned(), i, now, false));
    }

    /// The smart-home cards follow the layout: one state for each, in its box.
    fn sync_smarts(&mut self) {
        let boxes: Vec<(String, ui::geometry::Frame)> = self
            .cards()
            .into_iter()
            .filter(|e| e.kind == "onhome")
            .map(|e| {
                let r = self.rect(&e);
                (e.id.clone(), ui::geometry::Frame::new(r.x as f32, r.y as f32, r.w as f32, r.h as f32))
            })
            .collect();
        self.smarts.retain(|(id, _)| id == ADD_SMART || boxes.iter().any(|(b, _)| b == id));
        let metrics = self.onhome_metrics;
        for (id, frame) in boxes {
            if self.smart_of(&id).is_none() {
                let mut s = Smart::new();
                s.set_arrangement(&self.onhome_arrange);
                s.set_topics(&self.onhome, &self.cameras);
                self.smarts.push((id.clone(), s));
            }
            if let Some(s) = self.smart_mut(&id) {
                s.set_geometry(Some(frame), metrics);
            }
        }
        self.sync_add_smart();
    }

    /// The card the Add widget gallery draws for `kind`: the size a new one most likely gets, in the owner's text size so that it lays out as it will.
    pub fn add_box(&self, kind: &str) -> Option<ui::geometry::Frame> {
        let at = grid::ADDABLE.iter().position(|k| *k == kind)?;
        let (span, rows) = super::edit_menus::SHOWN[at];
        let r = self.rect(&grid::Entry { id: String::new(), kind: kind.into(), col: 0, row: 0, span, rows, hidden: false, title: None });
        let k = self.text_scale.max(1.0);
        Some(ui::geometry::Frame::new(0.0, 0.0, r.w as f32 * k, r.h as f32 * k))
    }

    /// The gallery's Smart home card has a state of its own while the Add sheet is open. It is placed off the screen, where no press finds it.
    fn sync_add_smart(&mut self) {
        let open = self.edit_menu.as_ref().is_some_and(|m| m.which == Popup::Add);
        let Some(b) = self.add_box("onhome").filter(|_| open) else {
            self.smarts.retain(|(id, _)| id != ADD_SMART);
            return;
        };
        if self.smart_of(ADD_SMART).is_none() {
            let mut s = Smart::new();
            s.set_arrangement(&serde_json::Value::Null);
            s.set_topics(&self.onhome, &self.cameras);
            self.smarts.push((ADD_SMART.into(), s));
        }
        let metrics = self.onhome_metrics;
        if let Some(s) = self.smart_mut(ADD_SMART) {
            s.set_geometry(Some(ui::geometry::Frame::new(-10_000.0, -10_000.0, b.w, b.h)), metrics);
        }
    }

    /// The topics changed: every smart-home card makes its items again.
    fn feed_smarts(&mut self) {
        let (onhome, cameras) = (self.onhome.clone(), self.cameras.clone());
        for (_, s) in &mut self.smarts {
            s.set_topics(&onhome, &cameras);
        }
    }

    /// The surface has measured the card's type: the items are laid out by those numbers.
    pub fn set_onhome_metrics(&mut self, m: Metrics) {
        if m != self.onhome_metrics {
            self.onhome_metrics = m;
            self.sync_smarts();
            self.dirty = true;
        }
    }

    /// The words of the cards are measured: they are laid out by those numbers. Whether a layout changed.
    pub fn fit_onhome(&mut self, measure: super::onhome::parts::Measure) -> bool {
        let changed = self.smarts.iter_mut().fold(false, |any, (_, s)| s.fit_words(measure) || any);
        if changed {
            self.dirty = true;
        }
        changed
    }

    /// A key on the entered smart-home card: its items have it, until Back or a key they do not have.
    fn smart_key(&mut self, wid: &str, name: &str, out: &mut Vec<Effect>) {
        let now = self.now;
        let done = self.smart_mut(wid).and_then(|s| s.key(name, now));
        match done {
            None => self.leave_card(wid),
            Some(o) => self.smart_out(wid, o, out),
        }
    }

    /// The card is left: nothing on it is pressed and no menu is open.
    fn leave_card(&mut self, wid: &str) {
        if let Some(s) = self.smart_mut(wid) {
            s.leave();
        }
        self.inner = None;
        self.inner_index = None;
        self.weather_open = None;
    }

    fn smart_hold(&mut self, out: &mut Vec<Effect>) {
        if let Some(wid) = self.onhome_inner() {
            self.smart_hold_of(&wid, out);
        }
    }

    fn smart_hold_of(&mut self, wid: &str, out: &mut Vec<Effect>) {
        let done = self.smart_mut(wid).map_or(SmartOut::Nothing, Smart::hold);
        self.smart_out(wid, done, out);
        self.redraw(out);
    }

    /// What the card asks for: a control to send, a pop-up, a change of the profile's arrangement.
    fn smart_out(&mut self, wid: &str, done: SmartOut, out: &mut Vec<Effect>) {
        match done {
            SmartOut::Nothing => {}
            SmartOut::Leave => self.leave_card(wid),
            SmartOut::Act { seq, act } => {
                self.act_tag = (self.act_tag + 1) % 0x1_0000;
                let tag = ACT_TAG + self.act_tag;
                self.acts.push((tag, wid.to_owned(), seq));
                out.push(Effect::Request { tag, method: "POST".into(), path: "/v1/onhome/act".into(), body: Some(json!({"id": act.id, "verb": act.verb, "value": act.value})) });
            }
            SmartOut::Popup(id) => self.open_popup(wid, &id, false, out),
            SmartOut::Said(words) => self.onhome_said = Some((words, self.now + 4000)),
            SmartOut::Unlock(id) => self.open_popup(wid, &id, true, out),
            SmartOut::Arrange(body) => out.push(Effect::Request { tag: ARRANGE_TAG, method: "POST".into(), path: "/v1/onhome/arrange".into(), body: Some(body) }),
        }
        self.redraw(out);
    }

    /// The pop-up of the card `id` of the card widget `wid`, or with `asking` the question "Unlock <name>?" of a lock.
    fn open_popup(&mut self, wid: &str, id: &str, asking: bool, out: &mut Vec<Effect>) {
        let Some(data) = self.popup_data_of(wid, id) else { return };
        let p = super::onhome::popup::open(&data.ctx(), asking);
        if let Some(path) = p.history_path() {
            out.push(Effect::Request { tag: HISTORY_TAG, method: "GET".into(), path, body: None });
        }
        self.popup_wid = wid.to_owned();
        self.popup = Some(p);
        self.open_layer(Layer::OnHome, SCOPE_ONHOME);
        self.redraw(out);
    }

    /// What the pop-up of the item `id` is made from, as Smart and the topic have it now.
    fn popup_data_of(&self, wid: &str, id: &str) -> Option<PopupData> {
        let smart = self.smart_of(wid)?;
        if let Some(room) = super::onhome::popup::room_popup(smart, id) {
            return Some(PopupData { item: super::onhome::items::of_room(id, ""), tile: Value::Null, foot: None, hidden: Vec::new(), room: Some(room), twelve: false, metrics: self.onhome_metrics });
        }
        let item = smart.item(id)?.clone();
        let tile = self.onhome_tiles().into_iter().find(|t| t.get("id").and_then(Value::as_str) == Some(id)).unwrap_or(Value::Null);
        let needs_tile = !matches!(item.kind, super::onhome::items::Kind::Camera | super::onhome::items::Kind::Hidden);
        if needs_tile && tile.is_null() {
            return None;
        }
        Some(PopupData {
            foot: super::onhome::popup::foot_of(smart, id),
            hidden: if item.kind == super::onhome::items::Kind::Hidden { smart.hidden_list() } else { Vec::new() },
            room: None,
            twelve: self.theme.pointer("/clock/twelveHour").and_then(Value::as_bool) != Some(false),
            metrics: self.onhome_metrics,
            item,
            tile,
        })
    }

    fn popup_data(&self) -> Option<PopupData> {
        let id = self.popup.as_ref()?.id.clone();
        self.popup_data_of(&self.popup_wid, &id)
    }

    /// The pop-up and what it is made from to a call: `None` when it is not open (or its thing has left Home).
    fn popup_do<R>(&mut self, f: impl FnOnce(&mut super::onhome::popup::Popup, &super::onhome::popup::Ctx, u64) -> R) -> Option<R> {
        let data = self.popup_data()?;
        let now = self.now;
        let mut p = self.popup.take()?;
        let r = f(&mut p, &data.ctx(), now);
        self.popup = Some(p);
        Some(r)
    }

    /// What the open pop-up (and the layout the pointer is hit against) is made of, for the drawing.
    pub fn popup_view(&self) -> Option<(super::popup::Spec, &super::popup::State)> {
        let data = self.popup_data()?;
        let p = self.popup.as_ref()?;
        Some((p.spec(&data.ctx(), self.now), &p.state))
    }

    /// The camera whose view the open pop-up shows.
    pub fn popup_camera(&self) -> Option<&str> {
        self.popup.as_ref()?.camera()
    }

    /// Whether the thing the open pop-up is for has left Home.
    fn onhome_sheet_gone(&self) -> bool {
        self.popup.is_some() && self.popup_data().is_none()
    }

    /// The calls of the pop-up that have rested long enough.
    fn popup_tick(&mut self, out: &mut Vec<Effect>) {
        let now = self.now;
        let Some(p) = self.popup.as_mut() else { return };
        let acts = p.tick(now);
        for act in &acts {
            self.send_act(act, out);
        }
        self.redraw(out);
    }

    fn sheet_key(&mut self, name: &str, out: &mut Vec<Effect>) {
        match self.popup_do(|p, c, now| p.key(c, name, now)) {
            Some(next) => self.popup_next(next, out),
            None => self.close_layer(),
        }
        self.popup_tick(out);
    }

    /// A click on the open pop-up: a control does its one thing, a click beside it puts it away.
    fn popup_pressed(&mut self, x: f32, y: f32, out: &mut Vec<Effect>) {
        match self.popup_do(|p, c, now| {
            let lay = p.layout(c, now);
            p.press(c, &lay, x, y, now)
        }) {
            Some(next) => self.popup_next(next, out),
            None => self.close_layer(),
        }
        self.popup_tick(out);
    }

    /// The pointer moves over the pop-up: a track that is held follows it, else the hover moves.
    fn popup_moved(&mut self, x: f32, y: f32, out: &mut Vec<Effect>) {
        let down = self.pointer_down;
        let next = self.popup_do(|p, c, now| {
            let lay = p.layout(c, now);
            if down && p.state.holding() { Some(p.drag(c, &lay, x, y, now)) } else { p.hover(c, &lay, x, y, now).then_some(super::onhome::popup::Next::Nothing) }
        });
        if let Some(Some(next)) = next {
            self.popup_next(next, out);
            self.popup_tick(out);
        }
    }

    /// What an ask of the pop-up comes to in the card and on the wire.
    fn popup_next(&mut self, next: super::onhome::popup::Next, out: &mut Vec<Effect>) {
        use super::onhome::popup::Next;
        let (wid, now) = (self.popup_wid.clone(), self.now);
        let index = self.popup_data().and_then(|d| d.foot).map_or(0, |f| f.index);
        let room = self.popup.as_ref().and_then(|p| p.id.strip_prefix(super::onhome::smart::ROOM_POPUP)).unwrap_or_default().to_owned();
        let card = |me: &mut Self, f: &dyn Fn(&mut Smart) -> SmartOut, out: &mut Vec<Effect>| {
            let done = me.smart_mut(&wid).map_or(SmartOut::Nothing, f);
            me.smart_out(&wid, done, out);
        };
        match next {
            Next::Nothing => {}
            Next::Close => self.close_layer(),
            Next::Send(act) => self.send_act(&act, out),
            Next::Unlock(id) => {
                // the key was the person's OK on the answer; the token is read now and only then is the unlock asked
                self.unlock_of = Some(id);
                out.push(Effect::Read { tag: UNLOCK_TAG, path: "onhome/shell.json".into() });
                self.close_layer();
            }
            Next::Range => {
                if let Some(path) = self.popup.as_ref().and_then(|p| p.history_path()) {
                    out.push(Effect::Request { tag: HISTORY_TAG, method: "GET".into(), path, body: None });
                }
            }
            Next::Pin => card(self, &|s| s.pin(index, now), out),
            Next::Unpin => card(self, &|s| s.unpin(index, now), out),
            Next::Hide => {
                self.close_layer();
                card(self, &|s| s.hide(index, now), out);
            }
            Next::Size(size) => card(self, &|s| s.resize(index, size, now), out),
            Next::Move => {
                self.close_layer();
                if let Some(s) = self.smart_mut(&wid) {
                    s.begin_move(index);
                }
            }
            Next::RoomMove => {
                self.close_layer();
                if let Some(s) = self.smart_mut(&wid) {
                    s.begin_room_move(&room);
                }
            }
            Next::RoomHide => {
                self.close_layer();
                card(self, &|s| s.hide_room(&room, now), out);
            }
            Next::RoomRename => {
                let shown = self.smart_of(&wid).map(|s| s.room_label(&room).to_owned()).unwrap_or_default();
                self.close_layer();
                self.room_naming = Some((wid.clone(), room.clone()));
                self.search.configure(&self.theme, self.text_scale);
                self.search.open_entry("Name for this room", &shown, now);
                self.open_layer(Layer::Search, SCOPE_SEARCH);
                self.search.register(&mut self.focus);
            }
            Next::ShowRoom(r) => {
                card(self, &|s| s.show_room(&r, now), out);
                if self.smart_of(&wid).is_some_and(|s| !s.has_plus()) {
                    self.close_layer();
                }
            }
            Next::Show(id) => {
                card(self, &|s| s.show(&id, now), out);
                if self.smart_of(&wid).is_some_and(|s| s.hidden_list().is_empty()) {
                    self.close_layer();
                }
            }
            Next::Full(cam) => {
                self.requests.push(Request::CameraFull(cam));
                self.close_layer();
            }
        }
        self.redraw(out);
    }

    /// The answer to a control an item sent: it was done, or it was refused or failed and the item goes back to what the topic says, in words.
    fn act_answered(&mut self, tag: u64, status: u16, data: &Value, out: &mut Vec<Effect>) {
        let Some(at) = self.acts.iter().position(|(t, ..)| *t == tag) else { return };
        let (_, wid, seq) = self.acts.remove(at);
        let words = (status != 200).then(|| data.pointer("/error/message").and_then(Value::as_str).filter(|w| !w.is_empty()).unwrap_or("Home Assistant did not do that").to_owned());
        let now = self.now;
        if let Some(s) = self.smart_mut(&wid) {
            s.answered(seq, words.as_deref(), now);
        }
        if let Some(w) = words {
            self.onhome_said = Some((w, now + 4000));
        }
        self.redraw(out);
    }

    /// A key inside a card: the content's rows. Returns false when the content gives the keys back.
    fn inner_key(&mut self, wid: &str, name: &str, out: &mut Vec<Effect>) -> bool {
        let kind = self.cards().iter().find(|e| e.id == wid).map(|e| e.kind.clone()).unwrap_or_default();
        if kind == "weather" {
            let days = self.weather.pointer("/doc/display/days").and_then(Value::as_array).map_or(0, Vec::len).min(7);
            if days == 0 {
                return false;
            }
            // 0 is the reading (OK opens the full screen), 1 to 7 are the days; the card is entered on today
            let i = self.inner_index.unwrap_or(1).min(days);
            self.inner_index = Some(i);
            match (self.weather_open.is_some(), name) {
                (true, "left" | "right") => {
                    let j = if name == "left" { i.saturating_sub(1).max(1) } else { (i + 1).min(days) };
                    self.inner_index = Some(j);
                    self.weather_open = Some(j - 1);
                }
                (true, "ok") => self.weather_open = None,
                (false, "up") => self.inner_index = Some(i.saturating_sub(1)),
                (false, "down") => self.inner_index = Some((i + 1).min(days)),
                (false, "ok") if i == 0 => self.open_weather(out),
                (false, "ok") => self.weather_open = Some(i - 1),
                _ => {}
            }
            return true;
        }
        let n = match kind.as_str() {
            "news" => self.news_items().len(),
            _ => 0,
        };
        if n == 0 {
            return false;
        }
        let i = self.inner_index.unwrap_or(0);
        let cols = 1;
        match name {
            "left" => self.inner_index = Some(i.saturating_sub(1)),
            "right" => self.inner_index = Some((i + 1).min(n - 1)),
            "up" => self.inner_index = Some(if i >= cols { i - cols } else { i }),
            "down" => self.inner_index = Some(if i + cols < n { i + cols } else { i }),
            "ok" => {
                if kind == "news"
                    && let Some(item) = self.news_items().get(i)
                {
                    self.open_story(wid, item, out);
                }
            }
            _ => {}
        }
        true
    }

    /// A story of the news card opens in the mini frame, which grows out of the card (`NewsWidget.qml`'s `openMini`).
    fn open_story(&mut self, wid: &str, item: &Value, out: &mut Vec<Effect>) {
        let text = |k: &str| item.get(k).and_then(Value::as_str).unwrap_or("").to_owned();
        let link = text("link");
        if link.is_empty() {
            return;
        }
        let Some(entry) = self.cards().into_iter().find(|e| e.id == wid) else { return };
        let from = self.rect(&entry);
        let area = grid::area(&self.drawn_layout());
        // 1520 by 860, or what the room under the bar leaves at a large text size (the bar grows with it)
        let (w, h) = (1520.0, 860.0f32.min(area.h as f32));
        let to = [((1920.0 - w) / 2.0f32).round(), (area.y as f32 + (area.h as f32 - h) / 2.0).round(), w, h];
        let ago = item.get("pubMs").and_then(Value::as_u64).map(|p| super::widgets::ago(self.now.saturating_sub(p))).unwrap_or_default();
        let source = text("src");
        let subtitle = if ago.is_empty() { source.clone() } else { format!("{source} \u{b7} {ago}") };
        self.notes.push(Note::Frame { page: Page { url: link, title: text("title"), subtitle, source, ago }, from: [from.x as f32, from.y as f32, from.w as f32, from.h as f32], to });
        self.redraw(out);
    }

    fn activate_card(&mut self, wid: &str, out: &mut Vec<Effect>) {
        let kind = self.cards().iter().find(|e| e.id == wid).map(|e| e.kind.clone()).unwrap_or_default();
        if kind == "onhome" {
            self.requests.push(Request::SettingsPage("onhome".into()));
        }
        if kind == "weather" {
            self.open_weather(out);
        }
        if kind == "clock" {
            self.open_clock(out);
        }
        if kind == "calendar" {
            self.open_calendar(out);
        }
        out.push(Effect::Log(format!("card {wid} ({kind}) activated")));
    }

    /// The full calendar, over Home: the day, week and month and an event's details ([`super::calendar_page`]). This is the one call that opens
    /// it; a card that wants it open calls this.
    pub fn open_calendar(&mut self, out: &mut Vec<Effect>) {
        let start = super::clock::WeekStart::of(self.theme.pointer("/clock/weekStart").and_then(Value::as_str));
        let twelve = self.theme.pointer("/clock/twelveHour").and_then(Value::as_bool) != Some(false);
        self.cal.open(self.now, start, twelve);
        self.open_layer(Layer::Calendar, SCOPE_CALENDAR);
        self.redraw(out);
    }

    /// Whether the channel keys (Page Up and Down) are the calendar's, which the compositor has to be asked for by name.
    pub fn calendar_takes_keys(&self) -> bool {
        self.active && self.layer == Layer::Calendar
    }

    fn calendar_key(&mut self, name: &str, dir: Option<Dir>, out: &mut Vec<Effect>) {
        let (dx, dy) = match dir {
            Some(Dir::Left) => (-1, 0),
            Some(Dir::Right) => (1, 0),
            Some(Dir::Up) => (0, -1),
            Some(Dir::Down) => (0, 1),
            None => (0, 0),
        };
        if self.cal.key(name, dx, dy) == super::calendar_page::Done::Close {
            self.close_layer();
            self.redraw(out);
        }
    }

    /// The full-screen weather: the reading, the hours and the radar. It is reached from the weather card's header (Up from the first day, then OK).
    fn open_weather(&mut self, out: &mut Vec<Effect>) {
        self.wview.open();
        self.open_layer(Layer::Weather, SCOPE_WEATHER);
        self.redraw(out);
    }

    /// The clock page: alarms, timers and the stopwatch. It opens on the alarms with the first item in front.
    fn open_clock(&mut self, out: &mut Vec<Effect>) {
        self.cpage = super::clock_page::ClockPage::default();
        self.open_layer(Layer::Clock, SCOPE_CLOCK);
        self.redraw(out);
    }

    pub fn twelve_hour(&self) -> bool {
        self.theme.pointer("/clock/twelveHour").and_then(Value::as_bool) != Some(false)
    }

    /// What the clock page lets the focus reach now, in the order the surface draws it.
    pub fn clock_items(&self) -> Vec<super::clock_page::Item> {
        super::clock_page::items(self.cpage.tab, &self.clock, self.cpage.first)
    }

    /// Where the surface put the clock page's items: they are the layer's focusables, and the first has the focus when the page opens.
    pub fn set_clock_frames(&mut self, frames: &[ui::geometry::Frame]) {
        for i in 0..super::clock_page::MAX_ITEMS {
            self.focus.unregister(Id(super::clock_page::ID + i));
        }
        for (i, f) in frames.iter().enumerate() {
            self.focus.register(Id(super::clock_page::ID + i as u32), *f, CLOCK_REGION, SCOPE_CLOCK);
        }
        let kept = self.focus.current().is_some_and(|c| c.0 >= super::clock_page::ID && c.0 < super::clock_page::ID + frames.len() as u32);
        if self.cpage.on_tabs {
            self.focus.clear();
        } else if !kept && !frames.is_empty() {
            self.focus.focus(Id(super::clock_page::ID));
        }
    }

    fn clock_key(&mut self, name: &str, dir: Option<Dir>, out: &mut Vec<Effect>) {
        use super::clock_page::{ID, Out};
        let twelve = self.twelve_hour();
        let outs = if self.cpage.sheet.is_some() {
            self.cpage.sheet_key(name, twelve)
        } else if name == "ok" && !self.cpage.on_tabs {
            let items = self.clock_items();
            let item = self.focus.current().and_then(|id| id.0.checked_sub(ID)).and_then(|i| items.get(i as usize).copied());
            let hour = super::clock::civil(self.now).hour;
            item.map_or_else(Vec::new, |item| self.cpage.activate(item, &self.clock, self.now, hour))
        } else {
            let edge = match dir {
                Some(d) if !self.cpage.on_tabs => matches!(self.focus.step(d), Moved::Stayed(_) | Moved::Nothing),
                _ => false,
            };
            self.cpage.key(name, dir, edge, &self.clock)
        };
        for o in outs {
            match o {
                Out::Post(path, body) => out.push(Effect::Post { path, body }),
                Out::Delete(path) => out.push(Effect::Request { tag: super::clock_page::TAG, method: "DELETE".into(), path, body: None }),
                Out::Close => self.close_layer(),
                Out::Down => {
                    self.focus.focus(Id(ID));
                }
                Out::Redraw => {}
            }
        }
    }

    pub fn clock_sheet_view(&self) -> Option<(super::popup::Spec, &super::popup::State)> {
        self.cpage.sheet_view(self.twelve_hour())
    }

    pub fn news_items(&self) -> Vec<Value> {
        self.news.pointer("/doc/items").and_then(Value::as_array).cloned().unwrap_or_default()
    }

    // ---- the layers over Home
    fn open_layer(&mut self, layer: Layer, scope: Scope) {
        if self.layer != Layer::None {
            self.stack.push(self.layer);
        }
        self.layer = layer;
        self.focus.open_modal(scope);
    }

    fn close_layer(&mut self) {
        if self.layer == Layer::None {
            return;
        }
        if self.layer == Layer::Picker {
            self.picker.unregister(&mut self.focus);
            self.picker.close();
        }
        if self.layer == Layer::OnHome {
            self.popup = None;
        }
        if self.layer == Layer::Popover
            && let Some(p) = self.popover.take()
        {
            self.keep_popover(p);
            if std::mem::take(&mut self.wallpaper_return_settings) {
                self.requests.push(Request::SettingsPage("look".into()));
            }
            self.popover_lay = None;
            for i in 0..popover::ROWS.len() as u32 {
                self.focus.unregister(Id(popover::ROW_ID + i));
            }
        }
        if self.layer == Layer::Clock {
            for i in 0..super::clock_page::MAX_ITEMS {
                self.focus.unregister(Id(super::clock_page::ID + i));
            }
            self.cpage = super::clock_page::ClockPage::default();
        }
        if self.layer == Layer::Weather && self.radar.open {
            let fx = self.radar.close();
            self.deferred.extend(fx);
        }
        self.focus.close_modal();
        self.layer = self.stack.pop().unwrap_or(Layer::None);
    }

    pub fn close_all(&mut self) {
        self.wallpaper_return_settings = false;
        self.dashboard_open = None;
        self.dashboard_edit = None;
        self.dash_sheet = None;
        while self.layer != Layer::None {
            if self.layer == Layer::Edit {
                if let Some(ed) = self.editor.take() {
                    for (_, s) in &mut self.smarts { s.leave(); }
                    self.apply_layout(ed.kept().clone());
                    self.restage_cards();
                }
            }
            self.close_layer();
        }
        self.inner = None;
        self.inner_index = None;
        self.weather_open = None;
        self.menu_app = None;
        self.confirm = None;
    }

    pub fn open_apps(&mut self, out: &mut Vec<Effect>) {
        self.apps.open();
        self.open_layer(Layer::Apps, SCOPE_APPS);
        self.apps.register(&mut self.focus);
        self.redraw(out);
    }

    pub fn open_search(&mut self, out: &mut Vec<Effect>) {
        let apps: Vec<Value> = self.apps.all().iter().map(|a| json!({"id": a.id, "title": a.title, "iconUrl": a.icon})).collect();
        self.search.configure(&self.theme, self.text_scale);
        self.search.open(apps, self.now);
        self.search.set_pages(self.search_pages.clone());
        self.pages_wanted = true;
        self.open_layer(Layer::Search, SCOPE_SEARCH);
        self.search.register(&mut self.focus);
        self.redraw(out);
    }

    pub fn open_picker(&mut self, out: &mut Vec<Effect>) {
        if self.profiles.get("ready").and_then(Value::as_bool) != Some(true) {
            return;
        }
        self.picker.open(self.now);
        self.open_layer(Layer::Picker, SCOPE_PICKER);
        self.picker.register(&mut self.focus);
        self.redraw(out);
    }

    /// The layout editor on `id` (a hold of OK on a card, Settings' "Edit on Home").
    pub fn edit_home(&mut self, id: &str, out: &mut Vec<Effect>) {
        if self.editor.is_some() { return; }
        if let Some((profile, created)) = self.dashboard_identity().map(|(id, stamp)| (id.to_owned(), stamp)) {
            self.queue_dashboard(&profile, created, id);
        } else if self.helper_up || self.kept_profile.is_some() || self.profiles.get("ready").is_some() {
            Self::dashboard_notice("Sign in to edit this dashboard.", out);
        } else {
            self.open_editor(Editor::new(&self.layout, id, self.now, self.text_scale), out);
        }
    }

    fn open_editor(&mut self, ed: Editor, out: &mut Vec<Effect>) {
        let preview = ed.work.clone();
        self.editor = Some(ed);
        self.preview_layout(preview);
        self.restage_cards();
        self.open_layer(Layer::Edit, SCOPE_EDIT);
        Self::dashboard_notice("Editing Home", out);
        self.redraw(out);
    }

    pub(crate) fn queue_dashboard(&mut self, profile: &str, created: Option<u64>, id: &str) -> bool {
        if self.editor.is_some() || self.dashboard_open.is_some() || self.dashboard_identity() != Some((profile, created)) {
            return false;
        }
        self.dashboard_open = Some(dashboard::Open { profile: profile.into(), created, selected: id.into(), load: dashboard::Load::Pending });
        true
    }

    fn dashboard_tag(&mut self) -> u64 {
        let tag = self.dashboard_tag;
        self.dashboard_tag += 1;
        tag
    }

    /// Only the unobstructed Home opens the editor. In particular, adding
    /// someone else in Settings is not a request to start the owner's guide.
    pub(crate) fn dashboard_tick(&mut self, out: &mut Vec<Effect>) {
        if !self.at_rest() || self.covered || self.saver_up || self.picker.veil.is_some() {
            return;
        }
        let Some(mut open) = self.dashboard_open.take() else { return };
        if self.dashboard_identity() != Some((open.profile.as_str(), open.created)) { return; }
        match open.load {
            dashboard::Load::Pending => {
                let tag = self.dashboard_tag();
                open.load = dashboard::Load::Fetching(tag);
                out.push(Effect::Request { tag, method: "GET".into(), path: dashboard::PATH.into(), body: None });
                self.dashboard_open = Some(open);
            }
            dashboard::Load::Fetching(_) => self.dashboard_open = Some(open),
            dashboard::Load::Ready { guard, active, layout } => {
                let editor = Editor::new(&layout, &open.selected, self.now, self.text_scale).resting(self.layout.clone());
                self.dashboard_edit = Some(dashboard::Edit { guard, id: active, tag: None, queued: false });
                self.open_editor(editor, out);
            }
        }
    }

    fn dashboard_loaded(&mut self, status: u16, data: &Value, out: &mut Vec<Effect>) {
        let Some(mut open) = self.dashboard_open.take() else { return };
        if self.dashboard_identity() != Some((open.profile.as_str(), open.created)) { return; }
        let ready = (status == 200).then(|| dashboard::document(data, &open.profile, open.created)).flatten().and_then(|doc| {
            let active = dashboard::text(doc, "active");
            let layout = dashboard::find(doc, active)?.get("layout")?.as_object()?;
            Some(dashboard::Load::Ready { guard: dashboard::Guard::of(doc), active: active.into(), layout: Value::Object(layout.clone()) })
        });
        if let Some(load) = ready {
            open.load = load;
            self.dashboard_open = Some(open);
        } else {
            Self::dashboard_notice("Dashboards aren’t available right now.", out);
        }
    }

    pub(crate) fn dashboard_notice(message: &str, out: &mut Vec<Effect>) {
        let payload = json!({"sourceId": "com.webos.app.home", "message": message, "noaction": true, "persistent": false});
        out.push(Effect::Luna { tag: crate::system::layer::TOAST_TAG, uri: "luna://com.webos.notification/createToast".into(), payload, subscribe: false });
    }

    /// Saves the working layout through the helper, one request at a time: a step kept while one is out goes when its reply arrives.
    fn save_dashboard(&mut self, out: &mut Vec<Effect>) {
        let signed_in = dashboard::identity(&self.profiles);
        if !self.dashboard_edit.as_ref().is_some_and(|e| signed_in == Some(e.guard.identity())) {
            self.dashboard_lost(out);
            return;
        }
        let Some((edit, ed)) = self.dashboard_edit.as_mut().zip(self.editor.as_ref()) else { return };
        if edit.tag.is_some() {
            edit.queued = true;
            return;
        }
        let mut body = edit.guard.body("save", &edit.id);
        body["layout"] = dashboard::changed_widgets(&ed.work);
        let tag = self.dashboard_tag;
        self.dashboard_tag += 1;
        edit.tag = Some(tag);
        out.push(Effect::Request { tag, method: "POST".into(), path: dashboard::PATH.into(), body: Some(body) });
    }

    /// The person or the dashboards changed under the editor: what was kept stays, editing ends.
    fn dashboard_lost(&mut self, out: &mut Vec<Effect>) {
        Self::dashboard_notice("Dashboards changed. Editing has ended.", out);
        self.edit_end(out);
        out.push(Effect::Read { tag: LAYOUT_TAG, path: "theme/layout.json".into() });
    }

    /// A save came back. Editing goes on with the new revision; a step kept meanwhile is sent now.
    fn dashboard_saved(&mut self, status: u16, data: &Value, out: &mut Vec<Effect>) {
        let signed_in = dashboard::identity(&self.profiles);
        let Some(edit) = &mut self.dashboard_edit else { return };
        edit.tag = None;
        let (profile, created) = edit.guard.identity();
        let same_profile = signed_in == Some((profile, created));
        let saved = (status == 200 && same_profile).then(|| dashboard::document(data, profile, created)).flatten();
        if let Some(doc) = saved {
            edit.guard = dashboard::Guard::of(doc);
            if std::mem::take(&mut edit.queued) {
                self.save_dashboard(out);
            }
        } else if !same_profile || matches!(data.pointer("/error/code").and_then(Value::as_str), Some("profile_changed" | "stale_revision")) {
            self.dashboard_lost(out);
        } else {
            Self::dashboard_notice(dashboard::error(status, data), out);
            edit.queued = false;
        }
    }

    /// The dashboards list over Home (the profile button's "Dashboards"; Settings' rows).
    pub fn open_dashboards(&mut self, out: &mut Vec<Effect>) {
        self.open_dash_sheet(false, out);
    }

    /// The New dashboard sheet, for the editor's "+" menu and Settings.
    pub fn open_new_dashboard(&mut self, out: &mut Vec<Effect>) {
        self.open_dash_sheet(true, out);
    }

    fn open_dash_sheet(&mut self, new: bool, out: &mut Vec<Effect>) {
        if self.dash_sheet.is_some() {
            return;
        }
        if self.dashboard_identity().is_none() {
            Self::dashboard_notice("Sign in to use dashboards.", out);
            return;
        }
        let mut sheet = super::dashboard_sheet::Sheet::new(super::dashboard_sheet::blank(&self.layout), new);
        let tag = self.dashboard_tag();
        sheet.sent = Some((tag, super::dashboard_sheet::Sent::Read));
        out.push(Effect::Request { tag, method: "GET".into(), path: dashboard::PATH.into(), body: None });
        self.dash_sheet = Some(sheet);
        if new && let Some(ed) = &mut self.editor {
            ed.open(super::editor::Popup::NewDashboard);
        }
        self.open_layer(Layer::Dashboards, SCOPE_MENU);
        self.redraw(out);
    }

    /// The open dashboards sheet and the cursor in it.
    pub fn dash_view(&self) -> Option<(super::popup::Spec, &super::popup::State)> {
        self.dash_sheet.as_ref().map(|s| (s.spec(), &s.state))
    }

    fn dash_close(&mut self) {
        self.dash_sheet = None;
        self.close_layer();
        if let Some(ed) = self.editor.as_mut().filter(|ed| ed.popup() == Some(super::editor::Popup::NewDashboard)) {
            ed.close_popup();
        }
    }

    fn dash_key(&mut self, name: &str, out: &mut Vec<Effect>) {
        let Some(s) = &mut self.dash_sheet else { return self.close_layer() };
        let o = s.key(&self.onhome_metrics, name);
        self.dash_out(o, out);
    }

    fn dash_pressed(&mut self, x: f32, y: f32, out: &mut Vec<Effect>) {
        let Some(s) = &mut self.dash_sheet else { return };
        let o = s.press(&self.onhome_metrics, x, y);
        self.dash_out(o, out);
    }

    fn dash_moved(&mut self, x: f32, y: f32, out: &mut Vec<Effect>) {
        let Some(s) = &mut self.dash_sheet else { return };
        if s.hover(&self.onhome_metrics, x, y) {
            self.redraw(out);
        }
    }

    fn dash_named(&mut self, text: &str, out: &mut Vec<Effect>) {
        let Some(s) = &mut self.dash_sheet else { return };
        let o = s.named(text);
        self.dash_out(o, out);
    }

    fn dash_out(&mut self, o: super::dashboard_sheet::Out, out: &mut Vec<Effect>) {
        use super::dashboard_sheet::Out;
        match o {
            Out::Nothing => {}
            Out::Close => self.dash_close(),
            Out::Name { prompt, text } => {
                self.search.configure(&self.theme, self.text_scale);
                self.search.open_entry(&prompt, &text, self.now);
                self.open_layer(Layer::Search, SCOPE_SEARCH);
                self.search.register(&mut self.focus);
            }
            Out::Send(body, sent) => {
                let tag = self.dashboard_tag();
                if let Some(s) = &mut self.dash_sheet {
                    s.sent = Some((tag, sent));
                }
                out.push(Effect::Request { tag, method: "POST".into(), path: dashboard::PATH.into(), body: Some(body) });
            }
        }
        self.redraw(out);
    }

    /// The helper answered the sheet. A switch or a creation makes another dashboard the one in use: Home reads its layout, and an editor that
    /// was open starts over on it.
    fn dash_answered(&mut self, status: u16, data: &Value, out: &mut Vec<Effect>) {
        use super::dashboard_sheet::{After, Sent};
        let who = self.dashboard_identity().map(|(id, stamp)| (id.to_owned(), stamp));
        let after = {
            let Some(s) = &mut self.dash_sheet else { return };
            let Some((_, sent)) = s.sent.take() else { return };
            match &who {
                Some((id, stamp)) => s.answered(sent, status, data, (id, *stamp)),
                None => After::Failed("The signed-in profile changed."),
            }
        };
        match after {
            After::Stay => {}
            After::Reread => {
                let tag = self.dashboard_tag();
                if let Some(s) = &mut self.dash_sheet {
                    s.sent = Some((tag, Sent::Read));
                }
                out.push(Effect::Request { tag, method: "GET".into(), path: dashboard::PATH.into(), body: None });
            }
            After::Failed(said) => {
                Self::dashboard_notice(said, out);
                self.dash_close();
            }
            After::Done { toast, made } => {
                self.dash_close();
                Self::dashboard_notice(&toast, out);
                if self.editor.is_some()
                    && let Some(edit) = &mut self.dashboard_edit
                {
                    edit.guard = made.guard;
                    edit.id = made.active;
                    let ed = Editor::new(&made.layout, "", self.now, self.text_scale).resting(made.layout.clone());
                    self.preview_layout(ed.work.clone());
                    self.editor = Some(ed);
                    self.restage_cards();
                } else {
                    out.push(Effect::Read { tag: LAYOUT_TAG, path: "theme/layout.json".into() });
                }
            }
        }
        self.redraw(out);
    }

    fn edit_end(&mut self, out: &mut Vec<Effect>) {
        let Some(ed) = self.editor.take() else { return };
        self.edit_menu = None;
        self.dashboard_edit = None;
        self.close_layer();
        self.apply_layout(ed.kept().clone());
        self.restage_cards();
        // no item menu is left open on a card the editor was arranging
        for (_, s) in &mut self.smarts {
            s.leave();
        }
        let chosen = match ed.target() {
            Target::Widget(id) => id.clone(),
            Target::StatusBar | Target::Plus => String::new(),
        };
        if let Some(first) = self.cards().first().map(|e| e.id.clone())
            && let Some(id) = self.widget_id(&chosen).or_else(|| self.widget_id(&first))
        {
            self.focus.focus(id);
        }
        self.redraw(out);
    }

    fn edit_key(&mut self, name: &str, dir: Option<Dir>, out: &mut Vec<Effect>) {
        if self.edit_menu.is_some() {
            self.edit_menu_key(name, out);
            return;
        }
        let Some(ed) = &mut self.editor else { return };
        let outs = ed.key(name, dir, self.now);
        self.edit_outs(outs, out);
        self.sync_edit_menu();
    }

    // ---- the editor's pop-ups ([`super::edit_menus`])
    /// What the menus need to know of Home and of the element the editor has chosen.
    fn edit_facts(&self) -> Option<super::edit_menus::Facts> {
        let ed = self.editor.as_ref()?;
        let target = ed.target().clone();
        let widget = match &target {
            Target::Widget(id) => grid::widgets(&ed.work).iter().find(|w| w.get("id").and_then(Value::as_str) == Some(id)),
            Target::StatusBar | Target::Plus => None,
        };
        let kind = widget.and_then(|w| w.get("type").and_then(Value::as_str)).unwrap_or("").to_owned();
        let title = widget.and_then(|w| w.get("title").and_then(Value::as_str)).unwrap_or("").to_owned();
        let card = widget.and_then(grid::entry_of).map(|e| {
            let r = self.rect(&e);
            (r.w as f32 - 2.0 * super::widgets::PAD_SIDE, r.h as f32 - 2.0 * super::widgets::PAD_TOP)
        });
        let face = card.map(|(w, h)| {
            super::clock_card::Face::of_card(widget.and_then(|w| w.pointer("/settings/style")).and_then(Value::as_str), self.theme.pointer("/clock/style").and_then(Value::as_str), w, h, self.text_scale)
        });
        Some(super::edit_menus::Facts {
            target,
            kind,
            title,
            clock: face.and_then(|f| super::clock_card::Face::ALL.iter().position(|x| *x == f)).unwrap_or(0),
            card,
            calendar: super::calendar_card::Design::ALL.iter().position(|d| Some(d.id()) == widget.and_then(|w| w.pointer("/settings/design")).and_then(Value::as_str)).unwrap_or(0),
            date: self.date_place(),
            profile_left: self.theme.pointer("/layout/statusBar/profile").and_then(Value::as_str) == Some("left"),
            dirty: ed.dirty(),
            scale: self.text_scale,
        })
    }

    /// The menu follows the editor's pop-up: made when one opens (or changes to another), gone when it closes.
    fn sync_edit_menu(&mut self) {
        let want = self.editor.as_ref().and_then(Editor::popup);
        match (want, self.edit_menu.as_ref().map(|m| m.which)) {
            (Some(w), have) if have != Some(w) => {
                self.edit_menu = self.edit_facts().and_then(|f| super::edit_menus::Menu::new(w, &f));
            }
            (None, Some(_)) => self.edit_menu = None,
            _ => return,
        }
        self.sync_smarts();
    }

    /// The open pop-up's spec and its cursor.
    pub fn edit_menu_view(&self) -> Option<(super::popup::Spec, &super::popup::State)> {
        let m = self.edit_menu.as_ref()?;
        Some((m.spec(&self.edit_facts()?), &m.state))
    }

    fn edit_menu_key(&mut self, name: &str, out: &mut Vec<Effect>) {
        let Some(f) = self.edit_facts() else { return };
        let Some(act) = self.edit_menu.as_mut().map(|m| m.key(&f, name)) else { return };
        self.edit_act(act, out);
    }

    fn edit_menu_pressed(&mut self, x: f32, y: f32, out: &mut Vec<Effect>) {
        let Some((f, spec)) = self.edit_facts().zip(self.edit_menu_view().map(|v| v.0)) else { return };
        let lay = super::popup::layout(&self.onhome_metrics, &spec, self.edit_menu.as_ref().map_or(0, |m| m.state.top));
        let Some(act) = self.edit_menu.as_mut().map(|m| m.press(&f, &lay, x, y)) else { return };
        self.edit_act(act, out);
    }

    fn edit_menu_moved(&mut self, x: f32, y: f32, out: &mut Vec<Effect>) {
        let Some((f, spec)) = self.edit_facts().zip(self.edit_menu_view().map(|v| v.0)) else { return };
        let lay = super::popup::layout(&self.onhome_metrics, &spec, self.edit_menu.as_ref().map_or(0, |m| m.state.top));
        if self.edit_menu.as_mut().is_some_and(|m| m.hover(&f, &lay, x, y)) {
            self.redraw(out);
        }
    }

    /// What a pop-up asked for: the editor's step, a theme change of the top bar, or another layer.
    fn edit_act(&mut self, act: super::edit_menus::Act, out: &mut Vec<Effect>) {
        use super::edit_menus::Act;
        let now = self.now;
        let Some(ed) = self.editor.as_mut() else { return };
        ed.poke(now);
        let outs = match act {
            Act::None => Vec::new(),
            Act::Close => {
                ed.close_popup();
                Vec::new()
            }
            Act::Move => {
                ed.begin_move();
                Vec::new()
            }
            Act::Resize => {
                ed.begin_resize();
                Vec::new()
            }
            Act::Remove => ed.remove(now),
            Act::Undo => ed.undo_changes(),
            Act::Add(kind) => ed.add(kind, now),
            Act::OpenAdd => {
                ed.open(Popup::Add);
                Vec::new()
            }
            Act::OpenNewDashboard => Vec::new(),
            Act::ClockStyle(style) => ed.set_option("style", json!(style), now),
            Act::CalendarDesign(design) => ed.set_option("design", json!(design), now),
            Act::Apps | Act::Wallpaper => {
                ed.close_popup();
                Vec::new()
            }
            Act::Date(_) | Act::ProfileLeft(_) => Vec::new(),
        };
        match act {
            Act::Apps => {
                self.sync_edit_menu();
                self.open_apps(out);
            }
            Act::Wallpaper => {
                self.sync_edit_menu();
                let item = self.status_index("settings").unwrap_or(0);
                self.open_popover(item, out);
            }
            Act::Date(place) => self.bar_option(super::bar_date::Place::KEY, json!(place.key()), out),
            Act::ProfileLeft(left) => self.bar_option("profile", json!(if left { "left" } else { "right" }), out),
            Act::OpenNewDashboard => self.open_new_dashboard(out),
            _ => {}
        }
        self.edit_outs(outs, out);
        self.sync_edit_menu();
        if let Some(spec) = self.edit_menu_view().map(|v| v.0)
            && let Some(m) = self.edit_menu.as_mut()
        {
            m.state.reveal(&self.onhome_metrics, &spec);
        }
        self.redraw(out);
    }

    /// A key of the top bar's own choices (`layout.statusBar`, a profile's key): the theme shows it at once and the host writes it. The whole bar
    /// object goes in the patch, as the host merges one level deep and would drop its other keys.
    fn bar_option(&mut self, key: &str, value: Value, out: &mut Vec<Effect>) {
        let mut bar = self.theme.pointer("/layout/statusBar").cloned().unwrap_or_else(|| json!({}));
        bar[key] = value;
        self.theme["layout"]["statusBar"] = bar.clone();
        out.push(Effect::Theme { tag: EDIT_THEME_TAG, patch: json!({"layout": {"statusBar": bar}}) });
    }

    fn apps_key(&mut self, name: &str, dir: Option<Dir>, out: &mut Vec<Effect>) {
        let action = self.apps.key(name, dir, &mut self.focus);
        self.apps_out(action, out);
    }

    fn apps_out(&mut self, action: super::apps::AppsOut, out: &mut Vec<Effect>) {
        match action {
            super::apps::AppsOut::Nothing => {}
            super::apps::AppsOut::Close => {
                self.apps.unregister(&mut self.focus);
                self.close_layer();
            }
            super::apps::AppsOut::Launch(app) => self.launch(&app.id, &app.params, &app.title, out),
            super::apps::AppsOut::Search => self.open_search(out),
            super::apps::AppsOut::Menu(app) => self.open_menu(app, "library", out),
        }
    }

    fn search_key(&mut self, name: &str, _dir: Option<Dir>, out: &mut Vec<Effect>) {
        let o = self.search.input(name, true, false, &mut self.focus, self.now);
        self.search_out(o, out);
    }

    /// What the search sheet ended with: a pick, a name entered, or its closing.
    fn search_out(&mut self, o: SearchOut, out: &mut Vec<Effect>) {
        match o {
            SearchOut::Nothing => {}
            SearchOut::Close => {
                self.search.unregister(&mut self.focus);
                self.close_layer();
                self.room_naming = None;
                if let Some(s) = &mut self.dash_sheet {
                    s.naming = None;
                }
                if self.layer == Layer::Apps {
                    self.apps.register(&mut self.focus);
                }
            }
            SearchOut::Picked { kind, id, text } => {
                self.search.unregister(&mut self.focus);
                self.close_layer();
                match kind.as_str() {
                    "app" => {
                        if let Some(a) = self.apps.by_id(&id).cloned() {
                            self.launch(&a.id, &a.params, &a.title, out);
                        }
                    }
                    "web" => self.start_app("com.webos.app.browser", &json!({"target": format!("https://duckduckgo.com/?q={}", text.replace(' ', "+"))}), "Browser", out),
                    // a page of Settings: Settings opens at it (the shell's kind of that name when it is one)
                    "page" => self.requests.push(Request::SettingsPage(id)),
                    _ => out.push(Effect::Log(format!("search picked {kind}"))),
                }
            }
            SearchOut::Entered(text) => {
                self.search.unregister(&mut self.focus);
                self.close_layer();
                if let Some((wid, room)) = self.room_naming.take() {
                    let now = self.now;
                    let done = self.smart_mut(&wid).map(|s| s.rename_room(&room, &text, now));
                    if let Some(done) = done {
                        self.smart_out(&wid, done, out);
                    }
                    return;
                }
                if self.dash_sheet.as_ref().is_some_and(|s| s.naming.is_some()) {
                    self.dash_named(&text, out);
                    return;
                }
                if let Some(app) = self.menu_app.take()
                    && let Some(id) = app.get("id").and_then(Value::as_str)
                {
                    self.keep_apps(json!({"names": {id: text}}), out);
                }
            }
        }
    }

    fn picker_key(&mut self, name: &str, dir: Option<Dir>, out: &mut Vec<Effect>) {
        match self.picker.key(name, dir, &mut self.focus, self.now) {
            PickerOut::Nothing => {}
            PickerOut::Close => self.close_layer(),
            PickerOut::Dashboards => {
                self.close_layer();
                self.open_dashboards(out);
            }
            PickerOut::Switch { id, pin } => {
                let mut body = json!({"id": id});
                if let Some(p) = pin {
                    body["pin"] = json!(p);
                }
                out.push(Effect::Request { tag: SWITCH_TAG, method: "POST".into(), path: "/v1/profiles/switch".into(), body: Some(body) });
                out.push(Effect::Log(format!("profiles: switch to {id} asked")));
            }
        }
    }

    // ---- the status bar's settings popover
    /// Opens the popover under status item `item`: the keys and the pointer are its until Back (or a click outside).
    fn open_popover(&mut self, item: usize, out: &mut Vec<Effect>) {
        self.popover = Some(Popover::new(item));
        self.open_layer(Layer::Popover, popover::SCOPE);
        self.register_popover();
        self.redraw(out);
    }

    pub fn edit_wallpaper(&mut self, out: &mut Vec<Effect>) {
        let item = self.status_index("settings").unwrap_or(0);
        self.open_popover(item, out);
        self.wallpaper_return_settings = true;
    }

    /// Where the panel and its rows are now (the surface draws what this says), and the rows in view registered as the pointer's targets.
    pub fn popover_layout(&mut self) -> Option<popover::Layout> {
        let item = self.popover.as_ref()?.item;
        let (sx, sy) = self.safe();
        let (x, y, w, h) = self.status_frames().get(item).copied().unwrap_or((sx, sy, 48.0, 48.0));
        let (bar, scale) = (self.status_row(), self.text_scale);
        self.popover.as_mut().map(|p| p.layout(bar, ui::geometry::Frame::new(x, y, w, h), scale))
    }

    fn register_popover(&mut self) {
        self.popover_lay = self.popover_layout();
        let Some(layout) = self.popover_lay.clone() else { return };
        for i in 0..popover::ROWS.len() as u32 {
            match layout.rows.iter().find(|(r, _)| *r as u32 == i) {
                Some((_, f)) => self.focus.register(Id(popover::ROW_ID + i), *f, popover::REGION, popover::SCOPE),
                None => self.focus.unregister(Id(popover::ROW_ID + i)),
            }
        }
        if let Some(p) = &self.popover {
            self.focus.focus(Id(popover::ROW_ID + p.index as u32));
        }
    }

    /// A row did something: a value changed (the theme has it now, so Home behind shows it), or an action goes.
    fn popover_done(&mut self, done: Done) {
        match done {
            Done::Nothing => {}
            Done::Changed(key, value) => {
                if !self.theme.get("wallpaperMotion").is_some_and(Value::is_object) {
                    self.theme["wallpaperMotion"] = json!({});
                }
                self.theme["wallpaperMotion"][key] = value;
            }
            Done::TvSettings => {
                self.wallpaper_return_settings = false;
                self.close_layer();
                self.requests.push(Request::Settings);
            }
        }
    }

    /// Whether the radar's loop plays by itself: its page is up and seen, and motion is not reduced.
    pub fn radar_loops(&self) -> bool {
        self.weather_view_runs() && self.wview.page == super::weather_view::Page::Radar && !self.motion_reduced
    }

    fn weather_key(&mut self, name: &str, dir: Option<Dir>, out: &mut Vec<Effect>) {
        // Left and Right are the view's pages on every page; on the map the rest of the remote is the map's: Up and Down zoom, OK plays and holds the
        // loop, the channel keys step it
        if self.wview.page == super::weather_view::Page::Radar {
            let zoom = match dir {
                Some(Dir::Up) => Some(KEY_STEP),
                Some(Dir::Down) => Some(-KEY_STEP),
                _ => None,
            };
            if let Some(d) = zoom {
                out.extend(self.radar.zoom_by(d, None, self.now));
                return;
            }
            if matches!(name, "ok" | "chup" | "chdown") {
                let (fx, _) = self.radar.key(name, self.now);
                out.extend(fx);
                return;
            }
        }
        let step = match dir {
            Some(Dir::Left) => -1,
            Some(Dir::Right) => 1,
            _ => 0,
        };
        if self.wview.key(name, step) == super::weather_view::Done::Close {
            self.close_layer();
        }
        self.sync_radar(out);
    }

    /// The helper's radar runs while the radar page is the one shown, and not otherwise.
    fn sync_radar(&mut self, out: &mut Vec<Effect>) {
        let on = self.layer == Layer::Weather && self.wview.page == super::weather_view::Page::Radar;
        if on && !self.radar.open {
            let (lat, lon) = (self.weather.pointer("/doc/lat").and_then(Value::as_f64), self.weather.pointer("/doc/lon").and_then(Value::as_f64));
            if let (Some(lat), Some(lon)) = (lat, lon) {
                out.extend(self.radar.open(lat, lon, !self.light, self.now));
            }
        } else if !on && self.radar.open {
            out.extend(self.radar.close());
        }
    }

    pub fn set_motion_reduced(&mut self, reduced: bool) {
        self.motion_reduced = reduced;
    }

    fn popover_key(&mut self, name: &str, dir: Option<Dir>) {
        let wm = self.theme.get("wallpaperMotion").cloned().unwrap_or(Value::Null);
        let done = match (name, dir) {
            ("back", _) => {
                self.close_layer();
                return;
            }
            (_, Some(Dir::Up | Dir::Down)) => {
                let d = if dir == Some(Dir::Up) { -1 } else { 1 };
                if let Some(p) = self.popover.as_mut() {
                    p.moved(d);
                }
                Done::Nothing
            }
            (_, Some(Dir::Left)) => self.popover.as_mut().map_or(Done::Nothing, |p| p.adjust(-1, &wm)),
            (_, Some(Dir::Right)) => self.popover.as_mut().map_or(Done::Nothing, |p| p.adjust(1, &wm)),
            ("ok", _) => self.popover.as_mut().map_or(Done::Nothing, |p| p.press(&wm)),
            _ => Done::Nothing,
        };
        self.popover_done(done);
        if self.layer == Layer::Popover {
            self.register_popover();
        }
    }

    /// A click on a row of the popover: a slider takes a step up, a toggle turns, an action goes (OK on it).
    fn popover_click(&mut self, id: Id) {
        let Some(i) = id.0.checked_sub(popover::ROW_ID).filter(|i| (*i as usize) < popover::ROWS.len()).map(|i| i as usize) else { return };
        let wm = self.theme.get("wallpaperMotion").cloned().unwrap_or(Value::Null);
        let done = self.popover.as_mut().map_or(Done::Nothing, |p| {
            p.index = i;
            if matches!(p.def().kind, popover::Kind::Slider { .. }) { p.adjust(1, &wm) } else { p.press(&wm) }
        });
        self.popover_done(done);
        if self.layer == Layer::Popover {
            self.register_popover();
        }
    }

    /// The popover has closed: what it changed goes to the theme at the next update.
    fn keep_popover(&mut self, mut p: Popover) {
        if let Some(patch) = p.take_dirty() {
            match &mut self.persist {
                Some(Value::Object(old)) => old.extend(patch.as_object().cloned().unwrap_or_default()),
                other => *other = Some(patch),
            }
        }
    }

    // ---- the tile menu
    fn open_tile_menu(&mut self, out: &mut Vec<Effect>) {
        if let Some(p) = self.dock.focused().cloned() {
            let app = json!({"id": p.id, "title": p.title, "iconUrl": p.icon, "params": p.params, "onDock": true, "permanent": p.permanent, "removable": p.removable});
            self.open_menu(app, "dock", out);
        }
    }

    /// Whether the signed-in profile is the TV's owner: only the owner removes apps. Without a profile list the TV has one person.
    fn is_owner(&self) -> bool {
        let said = |k: &str| self.profiles.get(k).and_then(Value::as_str);
        match (said("active"), said("owner")) {
            (Some(active), Some(owner)) => active == owner,
            _ => true,
        }
    }

    /// The sheet of a tile (`docs/mocks/16-context-menu`): the app's icon and name over its options. Move and Hide read as on a card. All Apps
    /// moves like any tile but is never hidden, so the library stays reachable, and no app is uninstalled by anyone but the owner.
    pub fn menu_spec(app: &Value, source: &str, owner: bool) -> super::popup::Spec {
        use super::popup::{Head, Row, Spec};
        let flag = |k: &str| app.get(k).and_then(Value::as_bool).unwrap_or(false);
        let (on_dock, permanent, hidden) = (flag("onDock"), flag("permanent"), flag("hidden"));
        let act = |id: &str, label: &str, danger: bool| Row::Action { id: id.into(), label: label.into(), danger };
        let mut rows = vec![act("open", "Open", false)];
        if on_dock {
            rows.push(act("move", "Move", false));
            if !permanent {
                rows.push(act("hide-dock", "Hide", false));
            }
        }
        if source == "library" {
            rows.push(if hidden { act("show", "Show", false) } else { act("hide", "Hide", false) });
        }
        rows.push(act("rename", "Rename", false));
        if flag("removable") && !permanent && owner {
            rows.push(act("uninstall", "Uninstall", true));
        }
        let text = |k: &str| app.get(k).and_then(Value::as_str).unwrap_or("").to_owned();
        let picture = Some(text("iconUrl")).filter(|p| !p.is_empty());
        Spec { head: Head { glyph: "circle-help".into(), tint: None, name: text("title"), line: if on_dock { "On the dock" } else { "Apps" }.into(), picture }, rows, notice: None }
    }

    #[cfg(test)]
    pub(super) fn menu_ids(&self) -> Vec<String> {
        self.menu_view().map(|(s, _)| s.rows.iter().filter_map(|r| r.id().map(str::to_owned)).collect()).unwrap_or_default()
    }

    /// The option the sheet's cursor is on.
    #[cfg(test)]
    pub(super) fn menu_front(&self) -> String {
        self.menu_view().and_then(|(s, st)| Some(s.rows[st.at(&s)?].id()?.to_owned())).unwrap_or_default()
    }

    /// The open tile sheet and the cursor in it.
    pub fn menu_view(&self) -> Option<(super::popup::Spec, &super::popup::State)> {
        let app = self.menu_app.as_ref()?;
        Some((Self::menu_spec(app, self.menu_source, self.is_owner()), &self.menu_state))
    }

    fn open_menu(&mut self, app: Value, source: &'static str, out: &mut Vec<Effect>) {
        let spec = Self::menu_spec(&app, source, self.is_owner());
        self.menu_state = super::popup::State::new(&spec);
        self.menu_source = source;
        self.menu_app = Some(app);
        self.open_layer(Layer::Menu, SCOPE_MENU);
        self.redraw(out);
    }

    /// The question: Left and Right move between the answers, OK gives the one in front, Back (and Menu) is Keep it. Only Uninstall removes, and
    /// only from this layer.
    fn confirm_key(&mut self, name: &str, dir: Option<Dir>, out: &mut Vec<Effect>) {
        match (name, dir) {
            (_, Some(Dir::Left | Dir::Right)) => {
                let i = usize::from(dir == Some(Dir::Right));
                if let Some(c) = &mut self.confirm {
                    c.index = i;
                }
                self.focus.focus(Id(CONFIRM_ID + i as u32));
            }
            ("ok", _) => {
                let asked = self.confirm.clone();
                self.end_confirm();
                if let Some(c) = asked.filter(|c| c.index == 1) {
                    out.push(Effect::Luna { tag: LAUNCH_TAG, uri: "luna://com.webos.appInstallService/remove".into(), payload: json!({"id": c.app_id}), subscribe: false });
                }
            }
            ("back", _) | ("menu", _) => self.end_confirm(),
            _ => {}
        }
    }

    fn end_confirm(&mut self) {
        self.confirm = None;
        for i in 0..CONFIRM_ANSWERS.len() as u32 {
            self.focus.unregister(Id(CONFIRM_ID + i));
        }
        self.close_layer();
    }

    /// Where the surface put the question's answers: they are focusables of the layer (for the pointer's cue and click), and the one in front has the focus.
    pub fn set_confirm_frames(&mut self, answers: &[ui::geometry::Frame]) {
        let Some(index) = self.confirm.as_ref().map(|c| c.index) else { return };
        for (i, f) in answers.iter().enumerate() {
            self.focus.register(Id(CONFIRM_ID + i as u32), *f, CONFIRM_REGION, SCOPE_CONFIRM);
        }
        if self.focus.current() != Some(Id(CONFIRM_ID + index as u32)) {
            self.focus.focus(Id(CONFIRM_ID + index as u32));
        }
    }

    fn menu_key(&mut self, name: &str, out: &mut Vec<Effect>) {
        let Some((spec, _)) = self.menu_view() else { return };
        let name = if name == "menu" { "back" } else { name };
        let ask = self.menu_state.key(&spec, name);
        self.menu_asked(ask, &spec, out);
    }

    /// What the sheet's cursor or the pointer asked for: Back and a click beside it put it away, an option does its one thing.
    fn menu_asked(&mut self, ask: Option<super::popup::Ask>, spec: &super::popup::Spec, out: &mut Vec<Effect>) {
        use super::popup::Ask;
        match ask {
            Some(Ask::Close) => {
                self.close_layer();
                self.menu_app = None;
            }
            Some(Ask::Pick { id, .. }) => self.menu_pick(&id, out),
            _ => self.menu_state.reveal(&self.onhome_metrics, spec),
        }
        self.redraw(out);
    }

    /// The pointer on the sheet: a click on an option picks it, a click beside the sheet puts it away.
    fn menu_pressed(&mut self, x: f32, y: f32, out: &mut Vec<Effect>) {
        let Some((spec, state)) = self.menu_view() else { return };
        let lay = super::popup::layout(&self.onhome_metrics, &spec, state.top);
        let ask = self.menu_state.press(&spec, &lay, x, y);
        self.menu_asked(ask, &spec, out);
    }

    /// The pointer on a clock sheet: a click on a row picks it, a click beside the sheet puts it away.
    fn clock_pressed(&mut self, x: f32, y: f32, out: &mut Vec<Effect>) {
        let twelve = self.twelve_hour();
        let Some((spec, state)) = self.clock_sheet_view() else { return };
        let lay = super::popup::layout(&self.onhome_metrics, &spec, state.top);
        let ask = match self.cpage.sheet.as_mut() {
            Some(super::clock_page::Sheet::Alarm { state, .. } | super::clock_page::Sheet::Timer { state, .. }) => state.press(&spec, &lay, x, y),
            None => None,
        };
        self.apply_clock(ask, twelve, out);
    }

    fn clock_moved(&mut self, x: f32, y: f32, out: &mut Vec<Effect>) {
        let Some((spec, state)) = self.clock_sheet_view() else { return };
        let lay = super::popup::layout(&self.onhome_metrics, &spec, state.top);
        let moved = match self.cpage.sheet.as_mut() {
            Some(super::clock_page::Sheet::Alarm { state, .. } | super::clock_page::Sheet::Timer { state, .. }) => state.hover(&spec, &lay, x, y),
            None => false,
        };
        if moved {
            self.redraw(out);
        }
    }

    fn apply_clock(&mut self, ask: Option<super::popup::Ask>, twelve: bool, out: &mut Vec<Effect>) {
        for o in self.cpage.sheet_ask(ask, twelve) {
            match o {
                super::clock_page::Out::Post(path, body) => out.push(Effect::Post { path, body }),
                super::clock_page::Out::Delete(path) => out.push(Effect::Request { tag: super::clock_page::TAG, method: "DELETE".into(), path, body: None }),
                _ => {}
            }
        }
        self.redraw(out);
    }

    fn menu_moved(&mut self, x: f32, y: f32, out: &mut Vec<Effect>) {
        let Some((spec, state)) = self.menu_view() else { return };
        let lay = super::popup::layout(&self.onhome_metrics, &spec, state.top);
        if self.menu_state.hover(&spec, &lay, x, y) {
            self.redraw(out);
        }
    }

    fn menu_pick(&mut self, id: &str, out: &mut Vec<Effect>) {
        let app = self.menu_app.clone().unwrap_or(Value::Null);
        let app_id = app.get("id").and_then(Value::as_str).unwrap_or("").to_owned();
        self.close_layer();
        match id {
            "open" => {
                let (params, title) = (app.get("params").cloned().unwrap_or(json!({})), app.get("title").and_then(Value::as_str).unwrap_or("").to_owned());
                self.launch(&app_id, &params, &title, out);
            }
            "move" => {
                if self.layer == Layer::Apps {
                    self.apps.unregister(&mut self.focus);
                    self.close_layer();
                }
                if let Some(i) = self.dock.points.iter().position(|p| p.id == app_id) {
                    self.dock.focus(i);
                    self.register_dock();
                    self.focus.focus(Id(DOCK_ID + i as u32));
                    self.dock.begin_move();
                }
            }
            "hide-dock" => {
                let mut hide: Vec<Value> = self.theme.pointer("/apps/dockHide").and_then(Value::as_array).cloned().unwrap_or_default();
                hide.push(json!(app_id));
                self.keep_apps(json!({"dockHide": hide}), out);
            }
            "hide" | "show" => {
                let mut hidden: Vec<Value> = self.theme.pointer("/apps/hidden").and_then(Value::as_array).cloned().unwrap_or_default();
                hidden.retain(|v| v.as_str() != Some(&app_id));
                if id == "hide" {
                    hidden.push(json!(app_id));
                }
                self.keep_apps(json!({"hidden": hidden}), out);
            }
            "rename" => {
                let title = app.get("title").and_then(Value::as_str).unwrap_or("").to_owned();
                self.search.configure(&self.theme, self.text_scale);
                self.search.open_entry(&format!("Rename {title}"), &title, self.now);
                self.open_layer(Layer::Search, SCOPE_SEARCH);
                self.search.register(&mut self.focus);
                return;
            }
            // never removed on one OK: the question comes first, and Keep it has the focus
            "uninstall" => {
                let title = app.get("title").and_then(Value::as_str).unwrap_or("").to_owned();
                let icon = app.get("iconUrl").and_then(Value::as_str).unwrap_or("").to_owned();
                self.confirm = Some(Confirm { app_id, title, icon, index: 0 });
                self.open_layer(Layer::Confirm, SCOPE_CONFIRM);
                self.menu_app = None;
                return;
            }
            _ => {}
        }
        self.menu_app = None;
    }

    // ---- the pointer
    fn pointer(&mut self, x: f32, y: f32, buttons: u32, visible: bool, out: &mut Vec<Effect>) {
        if !self.active {
            return;
        }
        if !visible {
            let editor_pointer = self.editor.as_mut().is_some_and(Editor::cancel_pointer);
            let had_cursor = std::mem::take(&mut self.cursor_visible);
            if self.focus.pointer_gone().from.is_some() || editor_pointer || had_cursor {
                self.redraw(out);
            }
            self.pointer_down = false;
            self.pointer_armed = false;
            self.click_press = None;
            self.dock_drag = None;
            self.item_press = None;
            self.control_press = None;
            self.carry_press = None;
            for (_, s) in &mut self.smarts {
                s.cancel_press();
                s.hover_item(None);
                s.hover_room_at(None);
                s.hover_control(None);
            }
            return;
        }
        self.cursor_visible = true;
        self.pointer_at = (x, y);
        let was = self.pointer_down;
        let down = buttons & 1 != 0;
        if !down {
            self.pointer_armed = true;
        }
        // a button down that was never seen going down is not a press
        let pressed = down && (was || self.pointer_armed);
        self.pointer_down = pressed;
        if pressed && !was {
            // a click: focuses what is under it and acts on it, as OK would
            if self.edit_menu.is_some() {
                self.edit_menu_pressed(x, y, out);
                return;
            }
            if let Some(ed) = &mut self.editor {
                let outs = ed.press_at(x, y, self.now);
                self.sync_edit_menu();
                self.edit_outs(outs, out);
                self.redraw(out);
                return;
            }
            // the popover: a click is the row it is on, and a click anywhere else puts it away
            if self.layer == Layer::Popover {
                match self.focus.click(x, y) {
                    Some(id) => self.popover_click(id),
                    None => self.close_layer(),
                }
                self.redraw(out);
                return;
            }
            if self.layer == Layer::Dashboards && self.dash_sheet.is_some() {
                self.dash_pressed(x, y, out);
                return;
            }
            if self.layer == Layer::Menu && self.menu_app.is_some() {
                self.menu_pressed(x, y, out);
                return;
            }
            if self.layer == Layer::Clock && self.cpage.sheet.is_some() {
                self.clock_pressed(x, y, out);
                return;
            }
            // a history or a colour sheet: a click is on a chip, the ring, a track or a swatch, and a click beside the sheet puts it away
            if self.layer == Layer::OnHome && self.popup.is_some() {
                self.popup_pressed(x, y, out);
                self.redraw(out);
                return;
            }
            // a lifted card follows the pointer from its press on; the press is not the card's own
            if self.layer == Layer::None
                && let Some(wid) = self.smarts.iter().find(|(_, s)| s.is_moving()).map(|(id, _)| id.clone())
            {
                self.inner = Some(wid.clone());
                self.carry_press = Some(wid);
                self.redraw(out);
                return;
            }
            // a room pill of a smart-home card chooses that room
            if self.layer == Layer::None
                && let Some((wid, i)) = self.smarts.iter().find_map(|(id, s)| s.room_at(x, y).map(|i| (id.clone(), i)))
            {
                let now = self.now;
                let done = self.smart_mut(&wid).map(|s| s.click_room(i, now));
                self.inner = Some(wid.clone());
                if let Some(id) = self.widget_id(&wid) {
                    self.focus.focus(id);
                }
                if let Some(done) = done {
                    self.smart_out(&wid, done, out);
                }
                self.redraw(out);
                return;
            }
            // a read-out of a smart-home card (a brightness bar, a swatch, a speed): it acts on the control and never switches the card
            if self.layer == Layer::None
                && let Some((wid, c)) = self.smarts.iter().find_map(|(id, s)| s.control_at(x, y).map(|c| (id.clone(), c)))
            {
                let now = self.now;
                let done = self.smart_mut(&wid).map(|s| s.control_down(&c, x, now));
                self.control_press = Some(wid.clone());
                self.inner = Some(wid.clone());
                if let Some(done) = done {
                    self.smart_out(&wid, done, out);
                }
                self.redraw(out);
                return;
            }
            // an item of a smart-home card: the card is entered with the item in front, and the press lands when the button is let go over it
            if self.layer == Layer::None
                && let Some((wid, i)) = self.smart_hit(x, y)
            {
                self.press_item(&wid, i);
                self.redraw(out);
                return;
            }
            // a picked-up tile: pressed on, it follows the pointer; a press anywhere else puts it down where it is
            if self.layer == Layer::None && self.dock.moving {
                let lifted = Id(DOCK_ID + self.dock.index as u32);
                match self.focus.frame(lifted).filter(|f| x >= f.x && x < f.x + f.w && y >= f.y && y < f.y + f.h) {
                    Some(f) => {
                        // the hover cue would stay on the place it was taken from: it comes back with the next pointer move after the drop
                        self.focus.pointer_gone();
                        self.dock_drag = Some((x - (f.x + f.w / 2.0), y - (f.y + f.h / 2.0)));
                    }
                    None => self.action("ok", out),
                }
                self.redraw(out);
                return;
            }
            if let Some(id) = self.focus.hit(x, y).filter(|id| self.focus.is_live(*id)) {
                self.focus.click(x, y);
                self.click_press = Some((id, self.now));
            }
            return;
        }
        if !self.pointer_down && was {
            // the picked-up tile let go: it is put down where the pointer left it in the order
            if self.dock_drag.take().is_some() {
                self.action("ok", out);
                self.redraw(out);
                return;
            }
            if let Some(wid) = self.carry_press.take() {
                let now = self.now;
                let done = self.smart_mut(&wid).map(|s| s.drop_lifted(now));
                if let Some(done) = done {
                    self.smart_out(&wid, done, out);
                }
                self.redraw(out);
                return;
            }
            if let Some(wid) = self.control_press.take() {
                let now = self.now;
                let done = self.smart_mut(&wid).map(|s| s.control_up(x, now));
                if let Some(done) = done {
                    self.smart_out(&wid, done, out);
                }
                self.redraw(out);
                return;
            }
            if self.layer == Layer::OnHome {
                let now = self.now;
                if let Some(p) = self.popup.as_mut() {
                    p.release(now);
                }
                self.popup_tick(out);
            }
            let landed = self.click_press.take().map(|(id, _)| id);
            if let Some((wid, i, _, held)) = self.item_press.take() {
                let over = self.smart_of(&wid).and_then(|s| s.hit(x, y)) == Some(i);
                let (now, free) = (self.now, self.layer == Layer::None);
                let done = self.smart_mut(&wid).map(|s| {
                    if held || !over || !free {
                        s.cancel_press();
                        SmartOut::Nothing
                    } else {
                        s.press_up(now)
                    }
                });
                if let Some(done) = done {
                    self.smart_out(&wid, done, out);
                }
                self.redraw(out);
                return;
            }
            if let Some(ed) = &mut self.editor {
                let outs = ed.release(self.now);
                self.sync_edit_menu();
                self.edit_outs(outs, out);
                self.redraw(out);
                return;
            }
            // the click: what the button went down on, released over the same control
            if let Some(id) = landed.filter(|id| self.focus.hit(x, y) == Some(*id)) {
                if self.layer == Layer::Apps {
                    let action = self.apps.clicked(id, &mut self.focus);
                    self.apps_out(action, out);
                    self.redraw(out);
                    return;
                }
                if self.layer == Layer::Search {
                    let result = self.search.clicked(id, &mut self.focus, self.now);
                    self.search_out(result, out);
                    self.redraw(out);
                    return;
                }
                if self.layer == Layer::Clock && self.cpage.sheet.is_none() && id.0 >= super::clock_page::ID && id.0 < super::clock_page::ID + super::clock_page::MAX_ITEMS {
                    self.cpage.on_tabs = false;
                    self.focus.focus(id);
                    self.action("ok", out);
                    return;
                }
                if let Some(i) = id.0.checked_sub(CONFIRM_ID).filter(|i| (*i as usize) < CONFIRM_ANSWERS.len()).filter(|_| self.layer == Layer::Confirm) {
                    if let Some(c) = &mut self.confirm {
                        c.index = i as usize;
                    }
                    self.action("ok", out);
                    return;
                }
                if let Some(i) = Self::dock_index_of(id) {
                    self.dock.focus(i);
                    self.register_dock();
                }
                self.moved_at = self.now;
                self.action("ok", out);
            }
            return;
        }
        if let Some(wid) = self.carry_press.clone() {
            if self.smart_mut(&wid).is_some_and(|s| s.drag_over(x, y)) {
                self.redraw(out);
            }
            return;
        }
        if let Some(wid) = self.control_press.clone() {
            let now = self.now;
            let done = self.smart_mut(&wid).map(|s| s.control_move(x, now));
            if let Some(done) = done {
                self.smart_out(&wid, done, out);
            }
            self.redraw(out);
            return;
        }
        if self.edit_menu.is_some() {
            self.edit_menu_moved(x, y, out);
            return;
        }
        if let Some(ed) = &mut self.editor {
            let outs = ed.drag(x, y, self.now);
            if !outs.is_empty() {
                self.edit_outs(outs, out);
                self.redraw(out);
            }
        }
        if self.layer == Layer::Dashboards && self.dash_sheet.is_some() {
            self.dash_moved(x, y, out);
            return;
        }
        if self.layer == Layer::Menu && self.menu_app.is_some() {
            self.menu_moved(x, y, out);
            return;
        }
        if self.layer == Layer::Clock && self.cpage.sheet.is_some() {
            self.clock_moved(x, y, out);
            return;
        }
        if self.layer == Layer::OnHome && self.popup.is_some() {
            self.popup_moved(x, y, out);
            return;
        }
        if self.pointer_down && self.dock_drag.is_some() {
            self.dock_dragged(x, y, out);
            return;
        }
        let h = self.focus.hover(x, y, true);
        let mut moved = h.from != h.to;
        if self.layer == Layer::None {
            for (_, s) in &mut self.smarts {
                let at = s.hit(x, y);
                moved |= s.hover_item(at);
                let ctl = s.control_at(x, y);
                moved |= s.hover_control(ctl);
                let pill = s.room_at(x, y);
                moved |= s.hover_room_at(pill);
            }
        }
        if moved {
            self.redraw(out);
        }
    }

    /// The pointer moved with a tile held: the tile takes the place under the pointer and the tiles between slide across, and it is drawn at the pointer.
    fn dock_dragged(&mut self, x: f32, y: f32, out: &mut Vec<Effect>) {
        if let Some(r) = self.dock_rect()
            && let Some(j) = self.dock.hit(x - r.x as f32, y - r.y as f32)
            && self.dock.swap_to(j)
        {
            self.register_dock();
            self.focus.focus(Id(DOCK_ID + j as u32));
        }
        self.redraw(out);
    }

    /// Whether a focused dock tile shows its name: the profile's `apps.showNames`, off until it is switched on.
    pub fn dock_names(&self) -> bool {
        self.theme.pointer("/apps/showNames").and_then(Value::as_bool).unwrap_or(false)
    }

    /// The widget the pointer carries while editing and where its centre is, on the stage.
    pub fn edit_carry(&self) -> Option<(&str, (f32, f32))> {
        self.editor.as_ref()?.carried()
    }

    /// Where the tile the pointer holds is drawn: its centre in the dock's grid, as the tiles' places are given; none while nothing is held.
    pub fn dock_carry(&self) -> Option<(f32, f32)> {
        let (gx, gy) = self.dock_drag.filter(|_| self.dock.moving)?;
        let r = self.dock_rect()?;
        Some((self.pointer_at.0 - gx - r.x as f32, self.pointer_at.1 - gy - r.y as f32 + self.dock.scroll_px()))
    }

    fn edit_outs(&mut self, outs: Vec<EditorOut>, out: &mut Vec<Effect>) {
        for o in outs {
            match o {
                EditorOut::Preview(l) => self.preview_layout(l),
                EditorOut::Keep(l) => {
                    self.preview_layout(l.clone());
                    if self.dashboard_edit.is_some() {
                        self.save_dashboard(out);
                    } else {
                        self.write_layout(&l, out);
                    }
                }
                EditorOut::Leave => {
                    let guarded = self.dashboard_edit.is_some();
                    self.edit_end(out);
                    Self::dashboard_notice("Home saved", out);
                    if guarded { out.push(Effect::Read { tag: LAYOUT_TAG, path: "theme/layout.json".into() }); }
                }
            }
        }
    }

    /// Whether the weather card's picture may move: Home in front with the screen on, no screensaver over it, no layer over the cards, Home not
    /// calm ([`Home::set_calm`]) and the theme's `weather.animated` not off.
    pub fn weather_art_runs(&self) -> bool {
        self.active && self.screen_on && !self.saver_up && self.layer == Layer::None && !self.calm && self.weather_animated()
    }

    /// The theme's `weather.animated` (default on): the weather card's sprites move. The frame gate switches it off with the wallpaper's motion for the
    /// surfaces it measures at rest (`lumatv theme set '{"weather":{"animated":false}}'`): a card that draws every refresh keeps every flip of the screen
    /// "after an animating frame" and every burst of frames from ending, whatever the surface under test does.
    fn weather_animated(&self) -> bool {
        self.theme.pointer("/weather/animated").and_then(Value::as_bool).unwrap_or(true)
    }

    /// Whether the full weather view's picture may move: that view is up, Home in front, the screen on and no screensaver.
    pub fn weather_view_runs(&self) -> bool {
        self.active && self.screen_on && !self.saver_up && self.layer == Layer::Weather
    }

    /// Home is in front with nothing open on it: no layer, no layout editor, no card's inner focus, no tile being moved.
    pub fn at_rest(&self) -> bool {
        self.active && self.screen_on && self.layer == Layer::None && self.editor.is_none() && self.inner.is_none() && !self.dock.moving
    }

    /// What Home asked other kinds for since the last take.
    pub fn take_requests(&mut self) -> Vec<Request> {
        std::mem::take(&mut self.requests)
    }

    /// Whether the search sheet is over the library (opened from its Search button).
    pub fn search_over_apps(&self) -> bool {
        self.layer == Layer::Search && self.stack.contains(&Layer::Apps)
    }

    // ---- the view
    pub fn focus_view(&self) -> FocusView {
        FocusView { id: self.focus.current(), rested: self.now >= self.moved_at + self.rest_ms, hover: self.focus.hovered() }
    }

    /// Whether the view changed since it was last taken.
    pub fn take_dirty(&mut self) -> bool {
        std::mem::replace(&mut self.dirty, false)
    }

    /// Where the status bar's glass, the box of its buttons and the buttons are, for the tests and the harness's crops: `{pill: [x, y, w, h], group: [x, y, w, h], items: [[type, x, y, w, h], ...]}`.
    fn status_state(&self) -> Value {
        let (pill, group) = (self.status_pill(), self.status_group());
        let items: Vec<Value> = self.status_items().iter().zip(self.status_frames()).map(|(it, f)| json!([kind_of(it), f.0, f.1, f.2, f.3])).collect();
        json!({"pill": [pill.x, pill.y, pill.w, pill.h], "group": [group.x, group.y, group.w, group.h], "items": items})
    }

    /// What `ctl shell` and the tests read.
    pub fn state(&self) -> Value {
        json!({
            "home": self.active,
            "layer": match self.layer { Layer::None => "", Layer::Clock => "clock", Layer::Apps => "apps", Layer::Search => "search", Layer::Edit => "edit", Layer::Picker => "picker", Layer::Menu => "menu", Layer::Confirm => "confirm", Layer::Popover => "popover", Layer::Weather => "weather", Layer::OnHome => "onhome", Layer::Dashboards => "dashboards", Layer::Calendar => "calendar" },
            "focus": self.focus.current().map(|i| i.0),
            "focusLayer": self.focus.current().map(|id| if Self::dock_index_of(id).is_some() { "dock" } else if self.widget_of(id).is_some() { if self.inner.is_some() { "widget" } else { "widgets" } } else { "statusbar" }),
            "widgetFocusId": self.focus.current().and_then(|id| self.widget_of(id)),
            "dockIndex": self.dock.index,
            "dockMoving": self.dock.moving,
            "editing": self.editor.is_some(),
            "editor": self.editor.as_ref().map(Editor::state_json),
            "search": if self.layer == Layer::Search { self.search.state() } else { Value::Null },
            "popover": self.popover.as_ref().map(|p| json!({"index": p.index, "first": p.first, "row": p.def().key, "values": popover::ROWS.iter().map(|d| popover::text(d, self.theme.get("wallpaperMotion").unwrap_or(&Value::Null))).collect::<Vec<_>>()})),
            "wallHole": self.wall_hole,
            "wall": self.wall.state(),
            "cards": self.cards().iter().map(|e| { let r = self.rect(e); json!([e.id, r.x, r.y, r.w, r.h]) }).collect::<Vec<_>>(),
            "layout": grid::entries(&self.layout).iter().map(|e| json!([e.id, e.col, e.row, e.span, e.rows, e.hidden as u8])).collect::<Vec<_>>(),
            "dock": self.dock.ids(),
            "profile": self.profile_name(),
            "unread": self.unread.count,
            "cameraFrames": self.stills.revision,
            "statusBar": self.status_state(),
            "onhome": json!({
                "tiles": self.onhome_tile_count(),
                "items": self.smarts.first().map(|(_, s)| s.items().len()),
                "focus": self.smarts.first().and_then(|(_, s)| s.focus_id()),
                "offset": self.smarts.first().map(|(_, s)| s.offset()),
                "sheet": self.sheet_id(),
                "sheetKind": self.popup.as_ref().map_or("", |p| p.kind()),
                "notice": self.onhome_notice(),
            }),
            "apps": self.apps.state(),
            "picker": self.picker.state(),
            "launching": self.launching,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn home() -> Home {
        let theme = lumatv_tokens::Tokens::shipped().json().clone();
        let shipped: Value = serde_json::from_str(include_str!("../../../../payload/theme/layout.json")).unwrap();
        let mut h = Home::new(theme, shipped, json!({}));
        h.start(1000);
        h.update(&Input::Topic { topic: "foreground".into(), data: json!({"app": "com.webos.app.home", "home": true, "covered": false}) }, 1000);
        let mut lps = vec![json!({"id": APPS_TILE, "title": "Apps", "unmovable": true, "icon": "/a.png"})];
        for (id, t) in [("netflix", "Netflix"), ("youtube", "YouTube"), ("plex", "Plex")] {
            lps.push(json!({"id": id, "title": t, "icon": format!("/{id}.png"), "iconColor": "#101010", "removable": true}));
        }
        h.update(&Input::Luna { tag: LP_TAG, payload: json!({"launchPoints": lps}) }, 1001);
        h
    }
    #[test]
    fn the_home_key_closes_every_layer_at_once_and_leaves_the_front_alone() {
        type Open = fn(&mut Home, &mut Vec<Effect>);
        let opens: [(&str, Layer, Open); 10] = [
            ("apps", Layer::Apps, Home::open_apps),
            ("search", Layer::Search, Home::open_search),
            ("picker", Layer::Picker, Home::open_picker),
            ("weather", Layer::Weather, Home::open_weather),
            ("clock", Layer::Clock, Home::open_clock),
            ("calendar", Layer::Calendar, Home::open_calendar),
            ("dashboards", Layer::Dashboards, Home::open_dashboards),
            ("menu", Layer::Menu, |h, o| h.open_menu(json!({"id": "netflix", "title": "Netflix"}), "test", o)),
            ("popover", Layer::Popover, |h, o| h.open_popover(0, o)),
            ("edit", Layer::Edit, |h, o| { let ed = Editor::new(&h.layout, "", h.now, h.text_scale); h.open_editor(ed, o) }),
        ];
        for (name, layer, open) in opens {
            let mut h = home();
            h.profiles = json!({"ready": true, "active": "a", "profiles": [{"id": "a", "name": "A", "initial": "A", "color": "#A79BF5", "owner": true, "active": true}]});
            let mut out = Vec::new();
            open(&mut h, &mut out);
            assert_eq!(h.layer, layer, "{name} is open");
            h.update(&Input::Topic { topic: "homekey".into(), data: json!({"n": 1, "switcher": true}) }, 2000);
            assert_eq!(h.layer, Layer::None, "{name}: the Home key closes it");
            assert!(h.requests.is_empty(), "{name}: and does not ask for the task manager");
            assert!(h.editor.is_none(), "{name}: and leaves no editor");
        }
        let mut h = home();
        h.update(&Input::Topic { topic: "homekey".into(), data: json!({"n": 1, "switcher": true}) }, 2000);
        assert_eq!(h.take_requests(), vec![Request::Switcher], "on Home's front it is still the task manager");
    }

    #[test]
    fn theme_poll_keeps_preview_and_adopts_unrelated_disk_changes() {
        let mut h = home();
        h.set_theme_preview(Some(json!({"clock": {"style": "preview"}})));
        h.update(&Input::Fetched { tag: THEME_TAG, status: 200, data: json!({"clock": {"style": "digital", "other": 1}}) }, 1100);
        assert_eq!(h.theme["clock"]["style"], "preview");
        assert_eq!(h.theme["clock"]["other"], 1);
        h.update(&Input::Fetched { tag: THEME_TAG, status: 200, data: json!({"clock": {"style": "analog", "other": 2}}) }, 1200);
        assert_eq!(h.theme["clock"]["style"], "preview");
        assert_eq!(h.theme["clock"]["other"], 2);
    }

    #[test]
    fn the_chrome_revision_moves_with_the_layout_and_the_themes_clock_and_tiles_only() {
        let mut h = home();
        let (layout, theme) = h.chrome_rev();
        let mut file = h.theme.clone();
        file["wallpaperMotion"] = json!({"speed": 2});
        h.set_theme(file.clone());
        assert_eq!(h.chrome_rev(), (layout, theme), "a key the chrome is not made from");
        file["clock"] = json!({"style": "restyled"});
        h.set_theme(file.clone());
        assert_eq!(h.chrome_rev(), (layout, theme + 1));
        file["tiles"] = json!({"inset": 3});
        h.set_theme(file);
        assert_eq!(h.chrome_rev(), (layout, theme + 2));
        h.preview_layout(h.layout.clone());
        assert_eq!(h.chrome_rev().0, layout, "the layout it already has");
        let mut next = h.layout.clone();
        next["grid"]["rows"] = json!(20);
        h.preview_layout(next);
        assert_eq!(h.chrome_rev().0, layout + 1);
        h.apply_layout(json!({"grid": {"rows": 18}}));
        assert_eq!(h.chrome_rev().0, layout + 2);
    }


    fn press(h: &mut Home, name: &str, at: u64) -> Vec<Effect> {
        let mut out = h.update(&Input::Key { name: name.into(), down: true, repeat: false }, at);
        out.extend(h.update(&Input::Key { name: name.into(), down: false, repeat: false }, at + 30));
        out
    }

    fn say_profiles(h: &mut Home, active: &str, created: u64, at: u64) {
        h.update(&Input::Helper { topic: "profiles".into(), data: json!({"ready": true, "active": active, "profiles": [
            {"id": "owner", "name": "Owner", "active": active == "owner", "profileCreated": 1},
            {"id": "ana", "name": "Ana", "active": active == "ana", "profileCreated": created}
        ]}) }, at);
        h.update(&Input::Tick, at + 250);
    }

    fn dashboard_reply(profile: &str, created: u64, layout: &Value) -> Value {
        json!({"ok": true, "data": {"profile": profile, "profileCreated": created, "active": "home", "revision": "r1", "dashboards": [{"id": "home", "name": "Home", "layout": layout}]}})
    }

    fn open_dashboard_fixture(h: &mut Home, reply: Value, at: u64) {
        let mut out = Vec::new();
        h.dashboard_tick(&mut out);
        let tag = out.iter().find_map(|e| match e {
            Effect::Request { tag, method, path, body: None } if method == "GET" && path == dashboard::PATH => Some(*tag),
            _ => None,
        }).expect("wait for a current dashboard revision");
        h.update(&Input::Fetched { tag, status: 200, data: reply }, at);
        h.dashboard_tick(&mut out);
        assert!(h.editor.is_some());
    }

    #[test]
    fn a_kept_step_is_saved_at_once_one_save_at_a_time_and_leaving_reads_the_file_back() {
        let mut h = home();
        let original = h.layout.clone();
        say_profiles(&mut h, "ana", 7, 1300);
        assert!(h.queue_dashboard("ana", Some(7), ""));
        open_dashboard_fixture(&mut h, dashboard_reply("ana", 7, &original), 1600);
        let saves = |out: &[Effect]| out.iter().filter_map(|e| match e {
            Effect::Request { tag, method, path, body: Some(_) } if method == "POST" && path == dashboard::PATH => Some(*tag),
            _ => None,
        }).collect::<Vec<_>>();
        let mut out = Vec::new();
        let outs = h.editor.as_mut().unwrap().remove(1700);
        h.edit_outs(outs, &mut out);
        let sent = saves(&out);
        assert_eq!(sent.len(), 1);
        out.clear();
        let outs = h.editor.as_mut().unwrap().remove(1800);
        h.edit_outs(outs, &mut out);
        assert!(saves(&out).is_empty(), "a second step waits for the first reply");
        let kept = h.editor.as_ref().unwrap().work.clone();
        let out = h.update(&Input::Fetched { tag: sent[0], status: 200, data: dashboard_reply("ana", 7, &kept) }, 1900);
        assert_eq!(saves(&out).len(), 1, "the reply sends the step kept meanwhile");
        assert!(h.editor.is_some(), "editing goes on after a save");
        let out = press(&mut h, "back", 2000);
        assert!(h.editor.is_none() && out.iter().any(|e| matches!(e, Effect::Read { tag, .. } if *tag == LAYOUT_TAG)));
    }


    fn two_dashboards(active: &str, revision: &str, layout: &Value) -> Value {
        json!({"ok": true, "data": {"profile": "ana", "profileCreated": 7, "active": active, "revision": revision, "dashboards": [
            {"id": "home", "name": "Home", "layout": layout}, {"id": "dashboard-2", "name": "Movies", "layout": layout}]}})
    }

    fn requests(out: &[Effect], method: &str) -> Vec<(u64, Option<Value>)> {
        out.iter().filter_map(|e| match e {
            Effect::Request { tag, method: m, path, body } if m == method && path == dashboard::PATH => Some((*tag, body.clone())),
            _ => None,
        }).collect()
    }

    #[test]
    fn the_dashboards_sheet_switches_and_home_reads_the_layout_of_the_one_it_made_active() {
        let mut h = home();
        say_profiles(&mut h, "ana", 7, 1300);
        let mut out = Vec::new();
        h.open_dashboards(&mut out);
        assert_eq!(h.layer, Layer::Dashboards);
        let read = requests(&out, "GET");
        assert_eq!(read.len(), 1);
        h.update(&Input::Fetched { tag: read[0].0, status: 200, data: two_dashboards("home", "r1", &h.layout.clone()) }, 1600);
        press(&mut h, "down", 1700);
        let sent = requests(&press(&mut h, "ok", 1800), "POST");
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0].1.as_ref().unwrap()["action"], "activate");
        let out = h.update(&Input::Fetched { tag: sent[0].0, status: 200, data: two_dashboards("dashboard-2", "r2", &h.layout.clone()) }, 1900);
        assert_eq!(h.layer, Layer::None, "the sheet is put away");
        assert!(out.iter().any(|e| matches!(e, Effect::Read { tag, .. } if *tag == LAYOUT_TAG)));
    }

    #[test]
    fn a_dashboard_made_from_the_editors_menu_restarts_the_editor_on_the_new_one() {
        let mut h = home();
        let original = h.layout.clone();
        say_profiles(&mut h, "ana", 7, 1300);
        assert!(h.queue_dashboard("ana", Some(7), ""));
        open_dashboard_fixture(&mut h, dashboard_reply("ana", 7, &original), 1600);
        let mut out = Vec::new();
        h.open_new_dashboard(&mut out);
        assert_eq!(h.editor.as_ref().unwrap().popup(), Some(super::super::editor::Popup::NewDashboard));
        let read = requests(&out, "GET");
        h.update(&Input::Fetched { tag: read[0].0, status: 200, data: two_dashboards("home", "r1", &original) }, 1700);
        press(&mut h, "down", 1800);
        press(&mut h, "down", 1900);
        let sent = requests(&press(&mut h, "ok", 2000), "POST");
        let body = sent[0].1.clone().unwrap();
        assert_eq!((body["action"].as_str(), body["id"].as_str(), body["activate"].as_bool()), (Some("save"), Some(""), Some(true)));
        h.update(&Input::Fetched { tag: sent[0].0, status: 200, data: two_dashboards("dashboard-2", "r2", &original) }, 2100);
        assert_eq!((h.layer, h.editor.as_ref().and_then(|e| e.popup())), (Layer::Edit, None), "editing goes on, the menu is gone");
        assert_eq!(h.dashboard_edit.as_ref().unwrap().id, "dashboard-2");
    }

    fn said(out: &[Effect], words: &str) -> bool {
        out.iter().any(|e| matches!(e, Effect::Luna { payload, .. } if payload["message"] == words))
    }

    #[test]
    fn a_held_ok_on_a_card_starts_editing_with_a_toast_and_back_leaves_it_with_another() {
        let mut h = home();
        press(&mut h, "down", 1100);
        for i in 0..6 {
            if h.focus.current().and_then(|id| h.widget_of(id)) == Some("weather") {
                break;
            }
            press(&mut h, "right", 1200 + i * 100);
        }
        let out = hold_ok(&mut h, 2000);
        assert_eq!(h.layer, Layer::Edit);
        assert!(said(&out, "Editing Home"));
        let out = press(&mut h, "back", 3000);
        assert_eq!(h.layer, Layer::None);
        assert!(said(&out, "Home saved"));
    }

    #[test]
    fn a_held_ok_inside_an_entered_card_does_not_start_editing() {
        let mut h = home();
        h.walk_to_card("news", 1200);
        press(&mut h, "ok", 2000);
        assert!(h.inner.is_some(), "the news card is entered");
        hold_ok(&mut h, 2500);
        assert_eq!(h.layer, Layer::None);
    }

    impl Home {
        /// The arrows from where Home opens (the status bar's first button, over the weather card) to the card `widget`: down onto the weather
        /// card, then left along the cards, and down where the left runs out.
        pub(crate) fn walk_to_card(&mut self, widget: &str, at: u64) {
            let mut t = at;
            let mut tap = |h: &mut Home, key: &str| {
                h.update(&Input::Key { name: key.into(), down: true, repeat: false }, t);
                h.update(&Input::Key { name: key.into(), down: false, repeat: false }, t + 30);
                t += 100;
            };
            tap(self, "down");
            for _ in 0..8 {
                if self.focus.current().and_then(|id| self.widget_of(id)) == Some(widget) {
                    return;
                }
                let before = self.focus.current();
                tap(self, "left");
                if self.focus.current() == before {
                    tap(self, "down");
                }
            }
        }
    }

    /// The arrows from where Home opens to the dock's tile under the home card: down onto the weather card, left past the news card to the
    /// home card, down.
    fn to_the_dock_under_the_home_card(h: &mut Home, at: u64) {
        for (i, key) in ["down", "left", "left", "down"].into_iter().enumerate() {
            press(h, key, at + i as u64 * 100);
        }
    }

    #[test]
    fn ok_on_the_weather_card_opens_the_weather_view_left_and_right_walk_it_and_back_closes() {
        let mut h = home();
        // down from the status bar to the cards, then right along them to the weather card
        press(&mut h, "down", 1100);
        for i in 0..6 {
            if h.focus.current().and_then(|id| h.widget_of(id)) == Some("weather") {
                break;
            }
            press(&mut h, "right", 1200 + i * 100);
        }
        assert_eq!(h.focus.current().and_then(|id| h.widget_of(id)), Some("weather"), "the focus reached the weather card");
        press(&mut h, "ok", 2000);
        assert_eq!(h.layer, Layer::Weather);
        assert_eq!(h.state()["layer"], "weather");
        assert!(h.weather_view_runs() && !h.weather_art_runs(), "the view's picture moves, the card's under it does not");
        assert_eq!(h.wview.page, super::super::weather_view::Page::Now);
        press(&mut h, "left", 2100);
        assert_eq!(h.wview.page, super::super::weather_view::Page::Now, "nothing before the first page");
        press(&mut h, "down", 2150);
        assert_eq!(h.wview.page, super::super::weather_view::Page::Now, "Down no longer pages");
        press(&mut h, "right", 2200);
        assert_eq!(h.wview.page, super::super::weather_view::Page::Radar);
        assert!(h.radar.open || h.weather.pointer("/doc/lat").is_none(), "the helper's radar is asked for when the page comes (with a place to ask for)");
        press(&mut h, "right", 2250);
        assert_eq!(h.wview.page, super::super::weather_view::Page::Details);
        assert!(!h.radar.open, "and let go when the page goes");
        press(&mut h, "right", 2400);
        assert_eq!(h.wview.page, super::super::weather_view::Page::Details, "nor is there a page after the last");
        press(&mut h, "down", 2450);
        press(&mut h, "left", 2460);
        assert_eq!(h.wview.page, super::super::weather_view::Page::Radar, "Left goes back");
        press(&mut h, "right", 2470);
        assert_eq!(h.wview.page, super::super::weather_view::Page::Details);
        press(&mut h, "back", 2500);
        assert_eq!(h.layer, Layer::None, "Back closes it");
        assert!(h.weather_art_runs() && !h.weather_view_runs());
        // opened again it starts on the first page; a reading that arrives while it is up draws it again
        press(&mut h, "ok", 3000);
        assert_eq!(h.wview.page, super::super::weather_view::Page::Now);
        let out = h.update(&Input::Helper { topic: "weather.more".into(), data: json!({"doc": {"hourly": []}}) }, 3100);
        assert!(out.contains(&Effect::Redraw));
    }

    /// The owner's own layout (clock left, weather right of it, the bar's buttons at the top): Home starts on the bar's first button, so OK
    /// there is that button's; the weather card is one Down from the bar's right end, or Down then Right from the chip, and OK enters it.
    #[test]
    fn the_weather_card_is_reached_from_the_status_bar_and_ok_enters_it() {
        let mut theme = lumatv_tokens::Tokens::shipped().json().clone();
        theme["layout"] = json!({"statusBar": {"profile": "left", "date": "centre"}});
        let mut layout: Value = serde_json::from_str(include_str!("../../../../payload/theme/layout.json")).unwrap();
        layout["grid"] = json!({"rows": 16});
        layout["widgets"] = json!([
            {"col": 0, "id": "clock", "row": 0, "rows": 4, "span": 7, "type": "clock"},
            {"col": 7, "id": "weather", "row": 0, "rows": 9, "span": 5, "type": "weather"},
            {"col": 0, "fade": 110, "gap": 16, "id": "dock", "padY": 40, "row": 9, "rows": 7, "span": 12, "tile": 120, "type": "dock"},
            {"col": 0, "id": "onhome", "row": 4, "rows": 5, "span": 7, "title": "Smart home", "type": "onhome"}]);
        let days: Vec<Value> = (0..7).map(|i| json!({"day": format!("D{i}"), "kind": "cloud", "hi": "60\u{b0}", "lo": "40\u{b0}"})).collect();
        let on_weather = |h: &Home| h.focus.current().and_then(|id| h.widget_of(id)) == Some("weather");
        for keys in [&["right", "right", "down"][..], &["down", "right"][..]] {
            let mut h = Home::new(theme.clone(), layout.clone(), json!({}));
            h.start(1000);
            h.update(&Input::Topic { topic: "foreground".into(), data: json!({"app": "com.webos.app.home", "home": true, "covered": false}) }, 1000);
            h.update(&Input::Helper { topic: "weather".into(), data: json!({"doc": {"display": {"place": "Atlanta", "days": days}}, "state": "fresh"}) }, 1050);
            assert_eq!(h.focus.current().map(|id| id.0), Some(STATUS_ID), "Home starts on the bar's first button");
            for (i, k) in keys.iter().enumerate() {
                press(&mut h, k, 1100 + i as u64 * 100);
            }
            assert!(on_weather(&h), "{keys:?} reaches the weather card");
            press(&mut h, "ok", 2000);
            assert_eq!(h.weather_look("weather"), super::super::weather_card::Look { head: false, focus: Some(0), open: None }, "{keys:?}: OK enters the card on today");
        }
    }

    #[test]
    fn the_weather_card_is_entered_on_today_walks_its_days_opens_one_and_is_the_week_again_when_left() {
        let mut h = home();
        let days: Vec<Value> = (0..7).map(|i| json!({"day": format!("D{i}"), "kind": "cloud", "hi": "60\u{b0}", "lo": "40\u{b0}"})).collect();
        h.update(&Input::Helper { topic: "weather".into(), data: json!({"doc": {"display": {"place": "Atlanta", "days": days}}, "state": "fresh"}) }, 1050);
        press(&mut h, "down", 1100);
        for i in 0..6 {
            if h.focus.current().and_then(|id| h.widget_of(id)) == Some("weather") {
                break;
            }
            press(&mut h, "right", 1200 + i * 100);
        }
        press(&mut h, "ok", 2000);
        assert_eq!(h.weather_look("weather"), super::super::weather_card::Look { head: false, focus: Some(0), open: None }, "entered on today");
        press(&mut h, "down", 2100);
        press(&mut h, "down", 2200);
        assert_eq!(h.weather_look("weather").focus, Some(2), "Down walks the days");
        press(&mut h, "ok", 2300);
        assert_eq!(h.weather_look("weather").open, Some(2), "OK opens the day under the focus");
        press(&mut h, "right", 2400);
        assert_eq!(h.weather_look("weather"), super::super::weather_card::Look { head: false, focus: Some(3), open: Some(3) }, "Right opens the next day");
        press(&mut h, "left", 2500);
        press(&mut h, "left", 2600);
        press(&mut h, "left", 2700);
        assert_eq!(h.weather_look("weather").open, Some(0), "and stops at today");
        press(&mut h, "ok", 2800);
        assert_eq!(h.weather_look("weather"), super::super::weather_card::Look { head: false, focus: Some(0), open: None }, "OK closes the day, the focus stays");
        press(&mut h, "ok", 2900);
        press(&mut h, "back", 3000);
        assert_eq!((h.weather_open, h.layer), (None, Layer::None), "Back closes the day first");
        assert_eq!(h.inner.as_deref(), Some("weather"));
        press(&mut h, "up", 3100);
        assert!(h.weather_look("weather").head, "Up from today reaches the reading");
        press(&mut h, "back", 3200);
        assert!(h.inner.is_none() && h.inner_index.is_none() && h.weather_open.is_none(), "Back leaves the card");
        press(&mut h, "ok", 3300);
        assert_eq!(h.weather_look("weather"), super::super::weather_card::Look { head: false, focus: Some(0), open: None }, "entered again it is the week, on today");
        press(&mut h, "up", 3400);
        press(&mut h, "ok", 3500);
        assert_eq!(h.layer, Layer::Weather, "OK on the reading opens the full-screen weather");
    }

    #[test]
    fn the_date_stands_in_the_top_bar_where_the_theme_says_clear_of_the_buttons_and_is_not_there_hidden_or_in_the_card() {
        let mut h = home();
        assert_eq!(h.date_place(), super::super::bar_date::Place::Centre, "the middle until chosen");
        let mut at = 1100;
        let mut place = |h: &mut Home, p: &str| {
            at += 100;
            h.update(&Input::Fetched { tag: THEME_TAG, status: 200, data: json!({"layout": {"statusBar": {"profile": "left", "date": p}}}) }, at);
            h.date_box(300.0)
        };
        let row = h.status_row();
        let centre = place(&mut h, "centre").expect("a place in the middle").0;
        assert!((centre.x + 150.0 - (row.x + row.w / 2.0)).abs() < 1.0, "centred on the row: {centre:?}");
        let left = place(&mut h, "left").expect("a place at the left, past the chip").0;
        let right = place(&mut h, "right").expect("a place at the right, before the buttons").0;
        assert!(left.x < centre.x && right.x > centre.x, "{left:?} {centre:?} {right:?}");
        for f in [centre, left, right] {
            assert!(f.x >= row.x - 0.5 && f.right() <= row.x + row.w + 0.5, "inside the row: {f:?}");
            for b in h.status_frames() {
                assert!(f.right() <= b.0 + 0.5 || f.x >= b.0 + b.2 - 0.5, "{f:?} is on a button {b:?}");
            }
        }
        assert!(place(&mut h, "hidden").is_none(), "hidden");
        assert!(place(&mut h, "clock").is_none(), "in the clock card, not in the bar");
    }

    #[test]
    fn on_the_map_the_wheel_and_up_and_down_zoom_between_the_whole_earth_and_the_closest_view_and_left_and_right_still_page() {
        use super::super::radar_zoom::{KEY_STEP, WHEEL_STEP, Z_GLOBE, Z_HOME, Z_MAX};
        use super::super::weather_view::Page;
        let mut h = home();
        h.update(&Input::Helper { topic: "weather".into(), data: json!({"doc": {"lat": 33.75, "lon": -84.39, "display": {"place": "Atlanta"}}}) }, 1002);
        press(&mut h, "down", 1100);
        for i in 0..6 {
            if h.focus.current().and_then(|id| h.widget_of(id)) == Some("weather") {
                break;
            }
            press(&mut h, "right", 1200 + i * 100);
        }
        press(&mut h, "ok", 2000);
        let wheel = |h: &mut Home, name: &str, at: u64| {
            h.update(&Input::Key { name: name.into(), down: true, repeat: false }, at);
            h.update(&Input::Key { name: name.into(), down: false, repeat: false }, at + 5);
        };
        wheel(&mut h, "wheelup", 2050);
        assert!(!h.radar.open && h.radar.zoom.target == Z_HOME, "the wheel does nothing off the map");
        assert!(!h.radar_takes_keys(), "and the compositor is not asked for it there");
        press(&mut h, "right", 2100);
        assert_eq!(h.wview.page, Page::Radar);
        assert!(h.radar.open && h.radar_takes_keys(), "on the map the wheel and the channel keys are Home's");
        assert!(h.radar.zoom_by(0.0, None, 0).is_empty() && h.radar.zoom.target == Z_HOME, "it opens at the home view");
        // wheel up zooms in a notch, wheel down out, about the middle of the map with no pointer
        wheel(&mut h, "wheelup", 2200);
        assert_eq!((h.radar.zoom.target, h.radar.zoom.anchor), (Z_HOME + WHEEL_STEP, None));
        wheel(&mut h, "wheeldown", 2300);
        wheel(&mut h, "wheeldown", 2400);
        assert_eq!(h.radar.zoom.target, Z_HOME - WHEEL_STEP);
        // with the pointer shown the zoom is about it
        h.update(&Input::Pointer { x: 1500.0, y: 300.0, buttons: 0, visible: true }, 2450);
        wheel(&mut h, "wheelup", 2500);
        assert_eq!((h.radar.zoom.target, h.radar.zoom.anchor), (Z_HOME, Some((1500.0, 300.0))));
        // Up and Down zoom the same way, a step each
        press(&mut h, "up", 2600);
        assert_eq!((h.radar.zoom.target, h.radar.zoom.anchor), (Z_HOME + KEY_STEP, None));
        press(&mut h, "down", 2700);
        assert_eq!(h.radar.zoom.target, Z_HOME);
        assert_eq!(h.wview.page, Page::Radar, "neither pages");
        // the ends: no further than the closest view, and no further out than the whole earth
        for i in 0..20 {
            wheel(&mut h, "wheelup", 3000 + i * 10);
        }
        assert_eq!(h.radar.zoom.target, Z_MAX);
        wheel(&mut h, "wheelup", 3300);
        assert_eq!(h.radar.zoom.target, Z_MAX, "the clamp holds");
        for i in 0..40 {
            wheel(&mut h, "wheeldown", 4000 + i * 10);
        }
        assert_eq!(h.radar.zoom.target, Z_GLOBE);
        assert!(h.radar.globe(), "all the way out is the globe");
        wheel(&mut h, "wheeldown", 5000);
        assert_eq!((h.radar.zoom.target, h.wview.page), (Z_GLOBE, Page::Radar), "and a wheel past it neither zooms nor leaves the page");
        // the digits are no keys of the view now, and Left and Right page
        press(&mut h, "3", 5100);
        assert_eq!(h.radar.zoom.target, Z_GLOBE);
        press(&mut h, "left", 5200);
        assert_eq!(h.wview.page, Page::Now);
        assert!(!h.radar.open && h.radar.zoom.target == Z_HOME, "leaving the map lets its view go: it opens at the home view again");
    }

    #[test]
    fn a_calm_home_rests_the_weather_and_stills_the_wallpaper() {
        let mut h = home();
        assert!(h.weather_art_runs() && !h.wallpaper_held(), "Home alone: everything moves");
        assert!(h.set_calm(true), "something is over it: it changed");
        assert!(!h.weather_art_runs(), "the weather's sprites rest");
        assert!(h.wallpaper_held(), "the wallpaper is held");
        assert!(!h.set_calm(true), "the same again changes nothing, so no frame is asked for");
        assert!(h.set_calm(false));
        assert!(h.weather_art_runs() && !h.wallpaper_held(), "back to Home alone");
    }

    #[test]
    fn the_wallpaper_stands_still_while_the_screen_is_off_and_moves_again_when_it_comes_on() {
        let mut h = home();
        let off = h.update(&Input::Topic { topic: "screen".into(), data: json!({"on": false}) }, 2000);
        assert!(h.wallpaper_held() && off.contains(&Effect::Redraw), "standby: Home is drawn once more, held");
        let again = h.update(&Input::Topic { topic: "screen".into(), data: json!({"on": false}) }, 2100);
        assert!(!again.contains(&Effect::Redraw), "the same state again asks for nothing");
        let on = h.update(&Input::Topic { topic: "screen".into(), data: json!({"on": true}) }, 2200);
        assert!(!h.wallpaper_held() && on.contains(&Effect::Redraw), "awake: the wallpaper goes on");
    }

    #[test]
    fn the_themes_weather_animated_switch_rests_the_sprites_and_nothing_else() {
        let mut h = home();
        assert!(h.weather_art_runs(), "on unless the theme says otherwise");
        let mut theme = h.theme.clone();
        theme["weather"]["animated"] = json!(false);
        h.set_theme(theme);
        assert!(!h.weather_art_runs(), "off: the sprites rest");
        assert!(!h.wallpaper_held(), "the wallpaper's own switch is its own");
        let mut theme = h.theme.clone();
        theme["weather"]["animated"] = json!(true);
        h.set_theme(theme);
        assert!(h.weather_art_runs());
    }

    /// A Home whose layout has a smart-home card on it, fed the helper's `onhome` topic.
    fn smart_home(tiles: Value) -> Home {
        let theme = lumatv_tokens::Tokens::shipped().json().clone();
        let shipped: Value = serde_json::from_str(include_str!("../../../../payload/theme/layout.json")).unwrap();
        let layout = json!({"grid": {"rows": 16}, "widgets": [{"id": "clock", "type": "clock", "col": 0, "row": 0, "span": 6, "rows": 4}, {"id": "smart", "type": "onhome", "col": 0, "row": 4, "span": 6, "rows": 5, "title": "Smart home"},
                                         {"id": "weather", "type": "weather", "col": 6, "row": 0, "span": 6, "rows": 9},
                                         {"id": "dock", "type": "dock", "col": 0, "row": 9, "span": 12, "rows": 7, "tile": 120, "gap": 16, "padY": 40, "fade": 110}]});
        let mut h = Home::new(theme, shipped, layout);
        h.start(1000);
        h.update(&Input::Topic { topic: "foreground".into(), data: json!({"app": "com.webos.app.home", "home": true, "covered": false}) }, 1000);
        h.update(&Input::Luna { tag: LP_TAG, payload: json!({"launchPoints": [json!({"id": APPS_TILE, "title": "Apps", "unmovable": true, "icon": "/a.png"})]}) }, 1001);
        h.update(&Input::Helper { topic: "onhome".into(), data: json!({"state": "connected", "words": "3 things", "tiles": tiles}) }, 1002);
        h
    }

    fn lamp() -> Value {
        json!({"id": "light.lamp", "name": "Lamp", "group": "lights", "words": "On \u{b7} 50%", "tone": "on", "icon": "lightbulb", "available": true, "can": ["toggle"], "verbs": ["turn_on", "turn_off", "toggle"],
               "ctl": {"on": true, "dimmable": true, "brightness": 50, "kelvin": null}})
    }

    fn thermostat() -> Value {
        json!({"id": "climate.t", "name": "Thermostat", "group": "climate", "words": "68\u{b0}", "tone": "off", "icon": "thermometer", "available": true, "can": ["sheet"], "verbs": ["set_temperature", "set_hvac_mode"],
               "ctl": {"mode": "heat", "modes": ["off", "heat"], "current": 68.0, "target": 70.0, "min": 50.0, "max": 90.0, "step": 1.0, "unit": "\u{b0}F", "action": ""}})
    }

    fn sensor() -> Value {
        json!({"id": "sensor.t", "name": "Hall", "group": "sensors", "words": "21\u{b0}C", "tone": "info", "icon": "thermometer", "available": true, "can": [], "verbs": [], "ctl": {}})
    }

    fn into_smart_card(h: &mut Home) {
        h.walk_to_card("smart", 1100);
        assert_eq!(h.focus.current().and_then(|id| h.widget_of(id)), Some("smart"), "the focus reached the smart-home card");
        press(h, "ok", 2000);
        assert_eq!(h.inner.as_deref(), Some("smart"), "OK on the card enters it");
    }

    /// The body of the act a press sent, whatever the tag it was sent under.
    fn act_of(out: &[Effect]) -> Option<Value> {
        out.iter().find_map(|e| match e {
            Effect::Request { method, path, body, .. } if method == "POST" && path == "/v1/onhome/act" => body.clone(),
            _ => None,
        })
    }

    fn act_tag_of(out: &[Effect]) -> Option<u64> {
        out.iter().find_map(|e| match e {
            Effect::Request { tag, method, path, .. } if method == "POST" && path == "/v1/onhome/act" => Some(*tag),
            _ => None,
        })
    }

    /// Whether the card shows the item on, as it shows it now (the topic's, or what a press put in its place).
    fn item_on(h: &Home, id: &str) -> Option<bool> {
        h.smart_of("smart")?.items().iter().find(|i| i.id == id).map(|i| i.on)
    }

    fn item_in_front(h: &Home) -> Option<usize> {
        h.smart_of("smart").and_then(Smart::focused)
    }

    /// Puts the item `id` in front with the arrows, whatever the layout is. Returns the time after the last key.
    fn go_to_item(h: &mut Home, id: &str, mut at: u64) -> u64 {
        for _ in 0..30 {
            let s = h.smart_of("smart").expect("the card's state");
            let want = s.items().iter().position(|i| i.id == id).expect("the item");
            let cur = s.focused().expect("the card is entered");
            if cur == want {
                return at;
            }
            let ((row, col), (to_row, to_col)) = ((s.plan().placed[cur].row, s.plan().placed[cur].col), (s.plan().placed[want].row, s.plan().placed[want].col));
            let key = if to_row > row { "down" } else if to_row < row { "up" } else if to_col > col { "right" } else { "left" };
            press(h, key, at);
            at += 10;
        }
        panic!("the arrows did not reach {id}");
    }

    #[test]
    fn the_smart_home_card_is_entered_with_ok_the_arrows_move_among_its_items_and_back_leaves_it() {
        let mut h = smart_home(json!([lamp(), thermostat(), sensor()]));
        assert_eq!(item_in_front(&h), None, "no item is in front until the card is entered");
        into_smart_card(&mut h);
        assert_eq!(item_in_front(&h), Some(0), "the first item is in front");
        let mut at = 2100;
        for id in ["climate.t", "sensor.t", "light.lamp"] {
            at = go_to_item(&mut h, id, at);
        }
        // an arrow that has nowhere to go leaves the item in front where it is, and the card entered
        for k in ["up", "left", "left"] {
            press(&mut h, k, 2500);
        }
        assert_eq!((item_in_front(&h), h.inner.as_deref()), (Some(0), Some("smart")));
        // Back leaves the card; entered again, the item that was in front is in front
        press(&mut h, "back", 3000);
        assert!(h.inner.is_none());
        press(&mut h, "ok", 3100);
        assert_eq!((h.inner.as_deref(), item_in_front(&h)), (Some("smart"), Some(0)));
        assert!(h.take_requests().is_empty(), "entering is not a press on an item");
    }

    #[test]
    fn ok_on_a_lamp_turns_it_at_once_a_refusal_puts_it_back_and_says_why_and_an_answer_keeps_it() {
        let mut h = smart_home(json!([lamp(), thermostat(), sensor()]));
        into_smart_card(&mut h);
        assert_eq!(item_on(&h, "light.lamp"), Some(true));
        let out = press(&mut h, "ok", 2100);
        assert_eq!(act_of(&out), Some(json!({"id": "light.lamp", "verb": "off", "value": null})), "asks for the other state, not a toggle");
        assert_eq!(item_on(&h, "light.lamp"), Some(false), "shown off in the step of the key, before Home Assistant has said anything");
        assert_eq!(h.layer, Layer::None);
        // refused: the lamp is what the topic says again, and the card says why for a moment
        let tag = act_tag_of(&out).expect("a request was made");
        let refused = json!({"ok": false, "error": {"code": "unavailable", "message": "Home Assistant cannot reach it right now"}});
        h.update(&Input::Fetched { tag, status: 409, data: refused }, 2200);
        assert_eq!(item_on(&h, "light.lamp"), Some(true));
        assert_eq!(h.onhome_notice(), Some("Home Assistant cannot reach it right now"));
        h.update(&Input::Tick, 6300);
        assert_eq!(h.onhome_notice(), None, "the words go by themselves");
        // done: it stays as shown while the topic catches up, and follows the topic after
        let out = press(&mut h, "ok", 6400);
        let tag = act_tag_of(&out).expect("a request was made");
        h.update(&Input::Fetched { tag, status: 200, data: json!({"ok": true}) }, 6500);
        assert_eq!((item_on(&h, "light.lamp"), h.onhome_notice()), (Some(false), None));
        let mut off = lamp();
        off["ctl"]["on"] = json!(false);
        h.update(&Input::Helper { topic: "onhome".into(), data: json!({"state": "connected", "tiles": [off, thermostat(), sensor()]}) }, 6600);
        assert_eq!(item_on(&h, "light.lamp"), Some(false));
    }

    #[test]
    fn one_press_of_ok_makes_one_control_however_the_frames_and_answers_follow() {
        let mut h = smart_home(json!([lamp(), thermostat(), sensor()]));
        into_smart_card(&mut h);
        let acts = |out: &[Effect]| out.iter().filter(|e| matches!(e, Effect::Request { path, .. } if path == "/v1/onhome/act")).count();
        let mut out = press(&mut h, "ok", 2100);
        assert_eq!(acts(&out), 1);
        let tag = act_tag_of(&out).unwrap();
        out.clear();
        for t in (2150..2700).step_by(50) {
            out.extend(h.update(&Input::Tick, t));
        }
        out.extend(h.update(&Input::Fetched { tag, status: 200, data: json!({"ok": true}) }, 2250));
        out.extend(h.update(&Input::Tick, 2300));
        assert_eq!(acts(&out), 0, "nothing sends the control again");
    }

    #[test]
    fn ok_on_a_camera_opens_the_cameras_viewer_and_a_held_ok_on_a_lamp_is_not_a_press() {
        let mut h = smart_home(json!([lamp()]));
        h.update(&Input::Helper { topic: "cameras".into(), data: json!({"cameras": [{"id": "front", "name": "Front door", "online": true}]}) }, 1100);
        into_smart_card(&mut h);
        assert_eq!(h.smart_of("smart").map(|s| s.items()[0].id.clone()), Some("camera:front".to_owned()), "a camera comes first");
        let out = press(&mut h, "ok", 2100);
        assert!(act_of(&out).is_none(), "a camera is not operated");
        assert_eq!((h.layer, h.state()["onhome"]["sheetKind"].clone()), (Layer::OnHome, json!("camera")), "its pop-up first");
        assert!(h.take_requests().is_empty());
        press(&mut h, "ok", 2150);
        assert_eq!(h.take_requests(), vec![Request::CameraFull("front".to_owned())], "Full screen opens the viewer");
        // the lamp: held, OK opens what is under a hold and sends nothing; its release is not a press
        go_to_item(&mut h, "light.lamp", 2200);
        h.update(&Input::Key { name: "ok".into(), down: true, repeat: false }, 3000);
        let out = h.update(&Input::Tick, 3800);
        assert!(act_of(&out).is_none(), "a hold is not an OK");
        let layer = h.layer;
        h.update(&Input::Key { name: "ok".into(), down: false, repeat: false }, 3850);
        assert_eq!(h.layer, layer, "the release of a hold presses nothing");
        assert_eq!(item_on(&h, "light.lamp"), Some(true), "and the lamp is as it was");
    }

    fn number_sensor() -> Value {
        json!({"id": "sensor.t", "name": "Hall", "group": "sensors", "words": "21.4\u{b0}C", "tone": "info", "icon": "thermometer", "available": true, "can": [], "verbs": [],
               "ctl": {"kind": "number", "value": 21.4, "unit": "\u{b0}C", "class": "temperature"}})
    }

    fn history_doc(range: &str) -> Value {
        json!({"history": {"id": "sensor.t", "kind": "number", "range": range, "from": 1000.0, "to": 87_400_000.0, "unit": "\u{b0}C", "class": "temperature", "source": "history",
                           "points": [[1000.0, 20.0], [2000.0, 22.0]], "stats": {"min": 20.0, "max": 22.0, "avg": 21.0, "min_at": 1000.0, "max_at": 2000.0, "now": 22.0, "now_at": 2000.0}}})
    }

    fn history_request(out: &[Effect]) -> Option<String> {
        out.iter().find_map(|e| match e {
            Effect::Request { tag, method, path, .. } if *tag == HISTORY_TAG && method == "GET" => Some(path.clone()),
            _ => None,
        })
    }

    #[test]
    fn ok_on_a_sensor_opens_its_history_the_helpers_answer_fills_it_left_and_right_walk_the_ranges_and_back_closes_it() {
        let rows = |h: &Home| h.popup_view().map(|(s, _)| s.rows.iter().filter_map(|r| r.id().map(str::to_owned)).collect::<Vec<_>>()).unwrap_or_default();
        let mut h = smart_home(json!([lamp(), number_sensor()]));
        into_smart_card(&mut h);
        go_to_item(&mut h, "sensor.t", 2100);
        let out = press(&mut h, "ok", 2500);
        assert_eq!(history_request(&out).as_deref(), Some("/v1/onhome/history?id=sensor.t&range=24h"), "the history is asked for as the pop-up opens");
        assert_eq!((h.layer, h.state()["onhome"]["sheetKind"].clone(), rows(&h)), (Layer::OnHome, json!("history"), vec!["range".to_owned(), "foot".to_owned()]), "loading: the ranges only");
        h.update(&Input::Fetched { tag: HISTORY_TAG, status: 200, data: history_doc("24h") }, 2600);
        assert_eq!(rows(&h), ["chart", "range", "foot"]);
        // the range is still in front: Right is the next range, asked for; the answer for the one that was left is not taken
        let out = press(&mut h, "right", 2700);
        assert_eq!(history_request(&out).as_deref(), Some("/v1/onhome/history?id=sensor.t&range=7d"));
        h.update(&Input::Fetched { tag: HISTORY_TAG, status: 200, data: history_doc("24h") }, 2800);
        assert_eq!(rows(&h), ["range", "foot"], "still loading");
        // a refusal says why, in the helper's words
        h.update(&Input::Fetched { tag: HISTORY_TAG, status: 503, data: json!({"error": {"message": "Home Assistant is not linked"}}) }, 2900);
        assert!(matches!(h.popup_view(), Some((s, _)) if s.rows.iter().any(|r| matches!(r, super::super::popup::Row::Note(w) if w == "Home Assistant is not linked"))));
        press(&mut h, "back", 3000);
        assert_eq!((h.layer, h.popup.is_none()), (Layer::None, true), "Back closes it");
        // opened again, and the sensor leaves Home: the pop-up goes with it
        press(&mut h, "ok", 3100);
        assert!(h.popup.is_some());
        h.update(&Input::Helper { topic: "onhome".into(), data: json!({"state": "connected", "tiles": [lamp()]}) }, 3200);
        assert_eq!((h.layer, h.popup.is_none()), (Layer::None, true));
    }

    #[test]
    fn a_held_ok_on_a_colour_lamp_opens_its_pop_up_and_what_is_changed_is_sent_a_quarter_of_a_second_apart() {
        let mut h = smart_home(json!([colour_lamp()]));
        into_smart_card(&mut h);
        go_to_item(&mut h, "light.strip", 2100);
        h.update(&Input::Key { name: "ok".into(), down: true, repeat: false }, 3000);
        h.update(&Input::Tick, 3800);
        h.update(&Input::Key { name: "ok".into(), down: false, repeat: false }, 3850);
        assert_eq!((h.layer, h.state()["onhome"]["sheetKind"].clone()), (Layer::OnHome, json!("colour")), "the colour pop-up, not the controls");
        // the brightness is in front: Left turns it down and the call goes at once
        let out = press(&mut h, "left", 4000);
        let body = act_of(&out).expect("a call");
        assert_eq!((body["id"].as_str(), body["verb"].as_str()), (Some("light.strip"), Some("brightness")));
        // a held key: more changes within the quarter of a second wait, and the last one is sent when it is up
        assert!(act_of(&press(&mut h, "left", 4050)).is_none());
        assert!(act_of(&press(&mut h, "left", 4100)).is_none());
        assert!(h.due_at().is_some_and(|d| d <= 4250), "the call that waits is due");
        let out = h.update(&Input::Tick, 4260);
        assert!(act_of(&out).is_some(), "sent");
        // Back closes it
        press(&mut h, "back", 5000);
        assert_eq!((h.layer, h.popup.is_none()), (Layer::None, true));
    }

    #[test]
    fn the_pointer_drags_the_brightness_on_the_colour_pop_up_and_a_click_beside_it_puts_it_away() {
        let mut h = smart_home(json!([colour_lamp()]));
        into_smart_card(&mut h);
        go_to_item(&mut h, "light.strip", 2100);
        h.update(&Input::Key { name: "ok".into(), down: true, repeat: false }, 3000);
        h.update(&Input::Tick, 3800);
        h.update(&Input::Key { name: "ok".into(), down: false, repeat: false }, 3850);
        let (spec, state) = h.popup_view().expect("the pop-up");
        let lay = super::super::popup::layout(&h.onhome_metrics, &spec, state.top);
        let i = spec.rows.iter().position(|r| r.id() == Some("brightness")).expect("a brightness track");
        let track = lay.rows[i].parts[0];
        let at = |t: f32| (track.x + track.w * t, track.y + track.h / 2.0);
        let click = |h: &mut Home, (x, y): (f32, f32), now: u64| {
            h.update(&Input::Pointer { x, y, buttons: 0, visible: true }, now);
            let out = h.update(&Input::Pointer { x, y, buttons: 1, visible: true }, now + 10);
            let mut up = h.update(&Input::Pointer { x, y, buttons: 0, visible: true }, now + 20);
            up.extend(out);
            up
        };
        let out = click(&mut h, at(0.25), 4000);
        let body = act_of(&out).expect("a press on the track sets the row to where it is");
        assert_eq!(body["verb"], "brightness");
        assert!((body["value"].as_f64().unwrap() - 25.0).abs() <= 1.0, "{body}");
        // held, the thumb follows the pointer along the track, and past its end
        let (x, y) = at(0.5);
        h.update(&Input::Pointer { x, y, buttons: 1, visible: true }, 5000);
        h.update(&Input::Pointer { x: x + 900.0, y: y + 30.0, buttons: 1, visible: true }, 5050);
        let out = h.update(&Input::Pointer { x: x + 900.0, y: y + 30.0, buttons: 0, visible: true }, 6000);
        assert_eq!(act_of(&out).map(|b| b["value"].clone()), Some(json!(100)), "its last value goes when the pointer is up");
        // a click beside the pop-up is Back
        click(&mut h, (5.0, 5.0), 7000);
        assert_eq!((h.layer, h.popup.is_none()), (Layer::None, true));
    }

    fn colour_lamp() -> Value {
        json!({"id": "light.strip", "name": "Strip", "group": "lights", "words": "On \u{b7} 60%", "tone": "on", "icon": "lightbulb", "available": true, "can": ["toggle"],
               "verbs": ["turn_on", "turn_off", "toggle", "colour", "brightness", "effect"],
               "ctl": {"on": true, "dimmable": true, "brightness": 60, "colour": true, "rgb": [255, 0, 128], "kelvin": null, "effect": "Rainbow", "effects": ["None", "Rainbow", "Pulse"]}})
    }

    /// The owner's own tiles (the helper's own words for his real lamps, fans and thermostats: `onhome::owner_tile`) as a card's topic.
    fn owner(ids: &[&str]) -> Value {
        Value::Array(ids.iter().map(|id| super::super::onhome::owner_tile(id)).collect())
    }

    /// OK held as long as a hold is, and let go.
    fn hold_ok(h: &mut Home, at: u64) -> Vec<Effect> {
        h.update(&Input::Key { name: "ok".into(), down: true, repeat: false }, at);
        let out = h.update(&Input::Tick, at + 800);
        h.update(&Input::Key { name: "ok".into(), down: false, repeat: false }, at + 850);
        out
    }

    fn arranged(out: &[Effect]) -> Vec<Value> {
        out.iter().filter_map(|e| match e {
            Effect::Request { method, path, body, .. } if method == "POST" && path == "/v1/onhome/arrange" => body.clone(),
            _ => None,
        }).collect()
    }

    #[test]
    fn a_room_button_opens_its_pop_up_and_rename_asks_for_the_name_and_posts_it_and_hide_posts_the_room() {
        let mut tiles = owner(&["light.master_bedroom_corner_light", "fan.living_room_vent_fan"]);
        tiles[0]["area"] = json!("Bedroom");
        tiles[1]["area"] = json!("Living room");
        let mut h = smart_home(tiles);
        into_smart_card(&mut h);
        press(&mut h, "up", 2100);
        press(&mut h, "right", 2200);
        press(&mut h, "menu", 2300);
        assert_eq!(h.layer, Layer::OnHome, "Menu on a room button opens its pop-up");
        press(&mut h, "right", 2400);
        press(&mut h, "ok", 2500);
        assert_eq!(h.layer, Layer::Search, "Rename asks for the name");
        let mut out = Vec::new();
        h.search_out(SearchOut::Entered("Sleep".into()), &mut out);
        assert_eq!(arranged(&out), [json!({"room_name": "Bedroom", "to": "Sleep"})]);
        assert_eq!(h.smart_of("smart").unwrap().room_labels(), ["All", "Sleep", "Living room"]);
        press(&mut h, "menu", 2700);
        press(&mut h, "right", 2800);
        press(&mut h, "right", 2900);
        let out = press(&mut h, "ok", 3000);
        assert_eq!(arranged(&out).len(), 1, "Hide posts the room");
        assert!(h.layer == Layer::None && h.smart_of("smart").unwrap().has_plus());
    }

    #[test]
    fn a_short_ok_on_a_lamp_a_fan_and_a_switch_switches_it_at_once_and_opens_no_menu_and_no_sheet() {
        let pump = json!({"id": "switch.pump", "name": "Pump", "group": "switches", "words": "Off", "tone": "off", "icon": "power", "available": true, "can": ["toggle"], "verbs": ["turn_on", "turn_off", "toggle"], "ctl": {"on": false}});
        let mut tiles = owner(&["light.master_bedroom_corner_light", "fan.living_room_vent_fan"]);
        tiles.as_array_mut().unwrap().push(pump);
        let mut h = smart_home(tiles);
        into_smart_card(&mut h);
        let mut at = 2100;
        for (id, was) in [("light.master_bedroom_corner_light", true), ("fan.living_room_vent_fan", true), ("switch.pump", false)] {
            at = go_to_item(&mut h, id, at) + 100;
            assert_eq!(item_on(&h, id), Some(was), "{id}");
            let out = press(&mut h, "ok", at);
            assert_eq!(act_of(&out), Some(json!({"id": id, "verb": if was { "off" } else { "on" }, "value": null})), "{id}: one control, sent in the step of the key");
            assert_eq!(item_on(&h, id), Some(!was), "{id}: shown switched before Home Assistant has said anything");
            assert!(h.layer == Layer::None && h.popup.is_none(), "{id}: no sheet, no other screen");
            at += 100;
        }
    }

    #[test]
    fn a_held_ok_on_a_colour_bulb_opens_its_colour_pop_up_and_switches_nothing() {
        let ids = |h: &Home| h.popup_view().map(|(s, _)| s.rows.iter().filter_map(|r| r.id().map(str::to_owned)).collect::<Vec<_>>()).unwrap_or_default();
        let mut h = smart_home(owner(&["light.master_bedroom_corner_light", "light.living_room_floor_lamp", "light.kitchen_lights"]));
        into_smart_card(&mut h);
        let at = go_to_item(&mut h, "light.master_bedroom_corner_light", 2100) + 100;
        let out = hold_ok(&mut h, at);
        assert!(act_of(&out).is_none() && item_on(&h, "light.master_bedroom_corner_light") == Some(true), "a hold is not an OK");
        assert_eq!((h.layer, h.state()["onhome"]["sheetKind"].clone()), (Layer::OnHome, json!("colour")), "the colour pop-up, not the controls");
        assert_eq!(ids(&h), ["power", "brightness", "colour", "foot"], "the wheel is behind the last swatch");
        press(&mut h, "back", at + 1000);
        // the floor lamp that is off: held, it opens its pop-up too
        let at = go_to_item(&mut h, "light.living_room_floor_lamp", at + 1100) + 100;
        hold_ok(&mut h, at);
        assert_eq!(ids(&h), ["power", "brightness", "colour", "foot"]);
        press(&mut h, "back", at + 1000);
        // a lamp that only dims: the one slider
        let at = go_to_item(&mut h, "light.kitchen_lights", at + 1100) + 100;
        hold_ok(&mut h, at);
        assert_eq!(ids(&h), ["power", "brightness", "foot"]);
    }

    #[test]
    fn a_short_ok_on_a_lamp_the_tv_may_not_switch_says_why_and_opens_nothing() {
        // as the helper makes it while Home Assistant allows the TV no control of lights (what the owner had)
        let mut tile = super::super::onhome::owner_tile("light.master_bedroom_corner_light");
        tile["can"] = json!([]);
        tile["verbs"] = json!([]);
        tile["why"] = json!("Home Assistant does not let the TV control this");
        let mut h = smart_home(json!([tile]));
        into_smart_card(&mut h);
        let out = press(&mut h, "ok", 2100);
        assert!(act_of(&out).is_none(), "nothing to send");
        assert_eq!(h.onhome_notice(), Some("Home Assistant does not let the TV control this"));
        assert!(h.layer == Layer::None && h.popup.is_none(), "and no screen with nothing on it");
        hold_ok(&mut h, 2300);
        assert!(h.layer == Layer::None && h.popup.is_none(), "a hold has nothing under it either");
        h.update(&Input::Tick, 8000);
        assert_eq!(h.onhome_notice(), None, "the words go by themselves");
    }

    #[test]
    fn ok_on_a_thermostat_opens_its_pop_up_and_a_step_asks_for_set_temperature_when_it_has_rested_and_a_mode_when_chosen() {
        let mut bedjet = super::super::onhome::owner_tile("climate.master_bedroom_bedjet");
        bedjet["ctl"]["mode"] = json!("heat");
        let mut h = smart_home(json!([super::super::onhome::owner_tile("climate.living_room_thermostat"), bedjet]));
        into_smart_card(&mut h);
        let at = go_to_item(&mut h, "climate.master_bedroom_bedjet", 2100) + 100;
        let out = press(&mut h, "ok", at);
        assert!(act_of(&out).is_none(), "opening it asks nothing");
        assert_eq!((h.layer, h.state()["onhome"]["sheetKind"].clone()), (Layer::OnHome, json!("thermostat")), "its own pop-up, not the rows of the controls");
        // Right is a step up: nothing goes while it is turned, and one call goes when it has rested (the helper makes it `climate.set_temperature`)
        assert!(act_of(&press(&mut h, "right", at + 100)).is_none());
        assert!(act_of(&press(&mut h, "right", at + 150)).is_none());
        assert!(h.due_at().is_some_and(|d| d <= at + 150 + 300));
        let out = h.update(&Input::Tick, at + 460);
        assert_eq!(act_of(&out), Some(json!({"id": "climate.master_bedroom_bedjet", "verb": "temperature", "value": 74.0})), "two steps up from 72");
        assert!(act_of(&h.update(&Input::Tick, at + 900)).is_none(), "once");
        // Down to the modes: walking to Cool changes nothing, OK asks for it
        press(&mut h, "down", at + 1000);
        assert!(act_of(&press(&mut h, "right", at + 1100)).is_none());
        let out = press(&mut h, "ok", at + 1200);
        assert_eq!(act_of(&out), Some(json!({"id": "climate.master_bedroom_bedjet", "verb": "hvac_mode", "value": "cool"})));
        // Back, and the arrows take the card to the living room's, which holds a range (one end moves, and both go in the call)
        press(&mut h, "back", at + 1300);
        assert_eq!((h.layer, h.popup.is_none()), (Layer::None, true));
        let at = go_to_item(&mut h, "climate.living_room_thermostat", at + 1400) + 100;
        press(&mut h, "ok", at);
        let ids = h.popup_view().map(|(s, _)| s.rows.iter().filter_map(|r| r.id().map(str::to_owned)).collect::<Vec<_>>());
        assert_eq!(ids, Some(vec!["low".to_owned(), "high".to_owned(), "mode".to_owned(), "foot".to_owned()]), "a low, a high and the modes");
        press(&mut h, "left", at + 100);
        let out = h.update(&Input::Tick, at + 500);
        assert_eq!(act_of(&out), Some(json!({"id": "climate.living_room_thermostat", "verb": "range", "value": {"low": 66.0, "high": 76.0}})));
        // Home Assistant said no: the card says so in its words, over the pop-up
        h.update(&Input::Fetched { tag: ONHOME_TAG, status: 409, data: json!({"ok": false, "error": {"code": "refused", "message": "Home Assistant does not let the TV do that"}}) }, at + 600);
        assert_eq!(h.onhome_notice(), Some("Home Assistant does not let the TV do that"));
        assert_eq!(h.popup_view().and_then(|(s, _)| s.notice).as_deref(), Some("Home Assistant does not let the TV do that"));
    }

    #[test]
    fn the_pointer_steps_a_set_point_and_picks_a_mode_on_the_thermostat_pop_up_and_a_click_beside_it_puts_it_away() {
        use super::super::popup::Row;
        let mut bedjet = super::super::onhome::owner_tile("climate.master_bedroom_bedjet");
        bedjet["ctl"]["mode"] = json!("heat");
        let mut h = smart_home(json!([bedjet]));
        into_smart_card(&mut h);
        press(&mut h, "ok", 2100);
        let (spec, state) = h.popup_view().expect("the pop-up");
        let lay = super::super::popup::layout(&h.onhome_metrics, &spec, state.top);
        let centre = |f: ui::geometry::Frame| (f.x + f.w / 2.0, f.y + f.h / 2.0);
        let set = spec.rows.iter().position(|r| matches!(r, Row::Stepper { .. })).expect("a stepper");
        let mode = spec.rows.iter().position(|r| matches!(r, Row::Segments { id, .. } if id == "mode")).expect("the modes");
        let click = |h: &mut Home, (x, y): (f32, f32), now: u64| {
            h.update(&Input::Pointer { x, y, buttons: 0, visible: true }, now);
            let out = h.update(&Input::Pointer { x, y, buttons: 1, visible: true }, now + 10);
            let mut up = h.update(&Input::Pointer { x, y, buttons: 0, visible: true }, now + 20);
            up.extend(out);
            up
        };
        click(&mut h, centre(lay.rows[set].parts[1]), 3000);
        let out = h.update(&Input::Tick, 3400);
        assert_eq!(act_of(&out).map(|b| (b["verb"].clone(), b["value"].clone())), Some((json!("temperature"), json!(73.0))), "a click on the plus is a step up");
        let out = click(&mut h, centre(lay.rows[mode].parts[2]), 4000);
        assert_eq!(act_of(&out).map(|b| (b["verb"].clone(), b["value"].clone())), Some((json!("hvac_mode"), json!("cool"))), "a click on a mode chooses it");
        click(&mut h, (5.0, 5.0), 5000);
        assert_eq!((h.layer, h.popup.is_none()), (Layer::None, true), "a click beside the pop-up is Back");
    }

    #[test]
    fn a_turn_of_the_wheel_scrolls_the_card_under_the_pointer_a_stride_and_nothing_else() {
        let tiles: Vec<Value> = (0..16).map(|i| json!({"id": format!("light.l{i}"), "name": format!("Lamp {i}"), "group": "lights", "words": "Off", "tone": "off", "icon": "lightbulb", "available": true, "can": ["toggle"], "verbs": ["turn_on", "turn_off", "toggle"], "ctl": {"on": false}})).collect();
        let mut h = smart_home(Value::Array(tiles));
        let card = h.smart_of("smart").and_then(|s| s.screen_rect(0)).expect("the first item");
        let max = h.smart_of("smart").map(|s| s.plan().max_offset()).unwrap();
        assert!(max > 0 && h.wheel_scrolls(), "more items than the card holds: it scrolls");
        let wheel = |h: &mut Home, name: &str, at: u64| {
            h.update(&Input::Key { name: name.into(), down: true, repeat: false }, at);
            h.update(&Input::Key { name: name.into(), down: false, repeat: false }, at + 10);
        };
        // the pointer is elsewhere: the card does not move
        h.update(&Input::Pointer { x: 1500.0, y: 200.0, buttons: 0, visible: true }, 2000);
        wheel(&mut h, "wheeldown", 2100);
        assert_eq!(h.smart_of("smart").map(Smart::offset), Some(0));
        // over the card: a stride a notch, never beyond the ends
        h.update(&Input::Pointer { x: card.x + 10.0, y: card.y + 10.0, buttons: 0, visible: true }, 2200);
        wheel(&mut h, "wheeldown", 2300);
        assert_eq!(h.smart_of("smart").map(Smart::offset), Some(1));
        for i in 0..20 {
            wheel(&mut h, "wheeldown", 2400 + i * 20);
        }
        assert_eq!(h.smart_of("smart").map(Smart::offset), Some(max));
        wheel(&mut h, "wheelup", 3000);
        assert_eq!(h.smart_of("smart").map(Smart::offset), Some(max - 1));
        for i in 0..20 {
            wheel(&mut h, "wheelup", 3100 + i * 20);
        }
        assert_eq!(h.smart_of("smart").map(Smart::offset), Some(0));
        assert_eq!((h.layer, item_in_front(&h)), (Layer::None, None), "the wheel moves the view, not the focus");
    }

    #[test]
    fn on_opening_the_editor_the_cards_keep_their_places_and_the_selection_frame_is_the_selected_cards_rectangle() {
        let mut h = smart_home(json!([lamp()]));
        let rev = h.chrome_rev();
        let mut out = Vec::new();
        h.edit_home("smart", &mut out);
        assert_ne!(h.chrome_rev(), rev, "the cards are drawn again for the editor's layout, though it looks the same");
        let ed = h.editor.as_ref().expect("the editor");
        let card = ed.entry().expect("the selected card");
        assert_eq!(Some(h.rect(&card)), ed.target_rect(), "the card is drawn where the editor puts its frame");
    }

    fn lock_tile(state: &str, can: &str) -> Value {
        json!({"id": "lock.front", "name": "Front door", "group": "locks", "words": state, "tone": "ok", "icon": "lock", "available": true, "can": [can], "verbs": ["lock"], "sensitive": ["unlock"], "ctl": {"state": state}})
    }

    fn requests_to(out: &[Effect], path: &str) -> Vec<Value> {
        out.iter().filter_map(|e| match e {
            Effect::Request { path: p, body, .. } if p == path => body.clone(),
            _ => None,
        }).collect()
    }

    #[test]
    fn an_open_lock_is_locked_by_one_ok_and_a_locked_one_asks_first_and_unlocks_only_after_the_answer() {
        // open: OK locks at once, through the ordinary route
        let mut h = smart_home(json!([lock_tile("unlocked", "lock")]));
        into_smart_card(&mut h);
        let out = press(&mut h, "ok", 2100);
        assert_eq!(act_of(&out), Some(json!({"id": "lock.front", "verb": "lock", "value": null})));
        assert_eq!(h.layer, Layer::None);
        // locked: OK opens the question, nothing is sent
        let mut h = smart_home(json!([lock_tile("locked", "unlock")]));
        into_smart_card(&mut h);
        let out = press(&mut h, "ok", 2100);
        assert!(act_of(&out).is_none() && requests_to(&out, "/v1/onhome/unlock").is_empty());
        assert_eq!((h.layer, h.popup.as_ref().map(|p| p.asking())), (Layer::OnHome, Some(true)));
        // Cancel in front: OK on it does nothing and shows the sheet's rows; the question can be asked again
        let out = press(&mut h, "ok", 2200);
        assert!(out.iter().all(|e| !matches!(e, Effect::Read { .. } | Effect::Request { .. })));
        assert_eq!(h.popup.as_ref().map(|p| p.asking()), Some(false));
        press(&mut h, "ok", 2300);
        assert_eq!(h.popup.as_ref().map(|p| p.asking()), Some(true));
        // Back leaves the question, and the sheet
        press(&mut h, "back", 2400);
        assert_eq!((h.layer, h.popup.as_ref().map(|p| p.asking())), (Layer::OnHome, Some(false)));
        press(&mut h, "ok", 2500);
        // down to Unlock, OK: the token is read, and only then is the unlock asked, once, with that token
        press(&mut h, "down", 2600);
        let out = press(&mut h, "ok", 2700);
        assert!(out.iter().any(|e| matches!(e, Effect::Read { tag, path } if *tag == UNLOCK_TAG && path == "onhome/shell.json")));
        assert!(requests_to(&out, "/v1/onhome/unlock").is_empty(), "nothing is asked before the token is read");
        assert!(act_of(&out).is_none(), "an unlock is never an ordinary act");
        assert_eq!(h.layer, Layer::None);
        let out = h.update(&Input::Fetched { tag: UNLOCK_TAG, status: 200, data: json!({"token": "abc"}) }, 2800);
        assert_eq!(requests_to(&out, "/v1/onhome/unlock"), vec![json!({"id": "lock.front", "token": "abc"})]);
        // a token that cannot be read: said, nothing asked
        let mut h = smart_home(json!([lock_tile("locked", "unlock")]));
        into_smart_card(&mut h);
        press(&mut h, "ok", 2100);
        press(&mut h, "down", 2200);
        press(&mut h, "ok", 2300);
        let out = h.update(&Input::Fetched { tag: UNLOCK_TAG, status: 404, data: Value::Null }, 2400);
        assert!(requests_to(&out, "/v1/onhome/unlock").is_empty());
        assert_eq!(h.onhome_notice(), Some("The TV cannot unlock from here"));
        // a token that arrives with nothing asked for is nothing
        let out = h.update(&Input::Fetched { tag: UNLOCK_TAG, status: 200, data: json!({"token": "abc"}) }, 2500);
        assert!(requests_to(&out, "/v1/onhome/unlock").is_empty());
    }

    #[test]
    fn no_sequence_of_keys_on_the_card_or_a_sheet_sends_an_unlock_through_the_ordinary_route() {
        for state in ["locked", "unlocked"] {
            let mut h = smart_home(json!([lock_tile(state, if state == "locked" { "unlock" } else { "lock" }), lamp()]));
            into_smart_card(&mut h);
            for (i, k) in ["ok", "down", "ok", "up", "left", "right", "ok", "down", "down", "ok", "back", "menu", "ok", "ok", "back", "back"].iter().enumerate() {
                let out = press(&mut h, k, 2100 + i as u64 * 100);
                if let Some(body) = act_of(&out) {
                    assert!(!matches!(body["verb"].as_str(), Some("unlock" | "open")), "{state} {k}: {body}");
                }
            }
        }
    }

    #[test]
    fn a_refusal_comes_back_in_words_on_the_card_and_the_sheet_and_goes_by_itself() {
        let mut h = smart_home(json!([lamp()]));
        into_smart_card(&mut h);
        press(&mut h, "ok", 2100);
        let refused = json!({"ok": false, "error": {"code": "unavailable", "message": "Home Assistant cannot reach it right now"}});
        h.update(&Input::Fetched { tag: ONHOME_TAG, status: 409, data: refused }, 2200);
        assert_eq!(h.onhome_notice(), Some("Home Assistant cannot reach it right now"));
        h.update(&Input::Tick, 6300);
        assert_eq!(h.onhome_notice(), None);
        // a 200 says nothing
        h.update(&Input::Fetched { tag: ONHOME_TAG, status: 200, data: json!({"ok": true}) }, 6400);
        assert_eq!(h.onhome_notice(), None);
    }

    #[test]
    fn a_sheet_closes_when_its_thing_leaves_home_and_a_card_with_no_tile_opens_the_settings_page() {
        let mut h = smart_home(json!([thermostat()]));
        into_smart_card(&mut h);
        press(&mut h, "ok", 2100);
        assert_eq!(h.layer, Layer::OnHome);
        h.update(&Input::Helper { topic: "onhome".into(), data: json!({"state": "connected", "tiles": []}) }, 2200);
        assert_eq!(h.layer, Layer::None, "the thing is gone from Home: so is its sheet");
        // with no tile the card has no inner layer: OK opens the page
        let mut h = smart_home(json!([]));
        h.update(&Input::Helper { topic: "onhome".into(), data: json!({"state": "unpaired", "tiles": []}) }, 1100);
        h.walk_to_card("smart", 1200);
        press(&mut h, "ok", 2100);
        assert!(h.inner.is_none());
        assert_eq!(h.take_requests(), vec![Request::SettingsPage("onhome".into())]);
    }

    #[test]
    fn camera_stills_pause_when_home_is_hidden_asleep_or_has_a_sheet() {
        let mut h = home();
        h.cameras = json!({"state": "ready"});
        assert!(h.camera_stills_visible());
        h.layer = Layer::Apps;
        assert!(!h.camera_stills_visible());
        h.layer = Layer::None;
        h.update(&Input::Topic { topic: "screen".into(), data: json!({"on": false}) }, 2000);
        assert!(!h.camera_stills_visible());
        h.update(&Input::Topic { topic: "screen".into(), data: json!({"on": true}) }, 2100);
        assert!(h.camera_stills_visible());
        h.active = false;
        assert!(!h.camera_stills_visible());
        h.active = true;
        h.cameras = json!({"state": "offline"});
        assert!(!h.camera_stills_visible());
    }

    #[test]
    fn camera_stills_pause_while_something_is_over_home_and_come_again_when_it_is_calm_no_more() {
        let mut h = home();
        h.cameras = json!({"state": "ready"});
        h.stills.configure(&[("front".into(), 100, 56, true)]);
        assert!(h.stills.due_at(h.camera_stills_visible()).is_some(), "a still is asked for");
        h.set_calm(true);
        assert!(!h.camera_stills_visible());
        assert_eq!(h.stills.due_at(h.camera_stills_visible()), None, "nothing is asked for while a panel or Settings is over it");
        h.set_calm(false);
        assert!(h.camera_stills_visible());
        assert!(h.stills.due_at(h.camera_stills_visible()).is_some(), "and the stills come again");
    }

    #[test]
    fn the_shipped_layout_is_drawn_where_it_always_was() {
        let h = home();
        assert_eq!(
            h.state()["cards"],
            json!([["clock", 64, 134, 584, 222], ["home", 64, 376, 584, 238], ["news", 668, 134, 735, 480], ["weather", 1423, 134, 433, 480]])
        );
        assert_eq!(h.dock_rect(), Some(Rect { x: 64, y: 634, w: 1792, h: 392 }));
    }

    #[test]
    fn the_focus_walks_the_status_bar_the_cards_and_the_dock() {
        let mut h = home();
        assert_eq!(h.state()["focusLayer"], "statusbar");
        press(&mut h, "down", 2000);
        assert_eq!(h.state()["widgetFocusId"], "news", "down from the bar's first button: the card under it, the bar being in the middle of the screen");
        press(&mut h, "down", 2200);
        assert_eq!(h.state()["focusLayer"], "dock");
        assert!(h.dock.index > 0, "the tile under the news card, not the first");
        press(&mut h, "left", 2300);
        press(&mut h, "left", 2350);
        press(&mut h, "left", 2400);
        press(&mut h, "left", 2450);
        press(&mut h, "left", 2500);
        assert_eq!(h.dock.index, 0, "the row's end holds");
        press(&mut h, "up", 2600);
        assert_eq!(h.state()["widgetFocusId"], "news", "up into the cards lands on the card remembered there");
        press(&mut h, "left", 2650);
        assert_eq!(h.state()["widgetFocusId"], "home", "left from the news card: the home card's centre is nearer the news card's");
        press(&mut h, "down", 2750);
        assert_eq!(h.state()["focusLayer"], "dock");
        press(&mut h, "back", 2780);
        assert_eq!(h.state()["widgetFocusId"], "home", "back from the dock goes to the lowest card by x");
        press(&mut h, "up", 2800);
        assert_eq!(h.state()["widgetFocusId"], "clock");
        press(&mut h, "up", 2850);
        assert_eq!(h.state()["focusLayer"], "statusbar");
    }

    fn side_dock_home(apps: usize) -> Home {
        let mut h = home();
        h.apply_layout(json!({"grid": {"cols": 12, "rows": 16}, "widgets": [
            {"id": "clock", "type": "clock", "col": 0, "row": 0, "span": 7, "rows": 7},
            {"id": "weather", "type": "weather", "col": 7, "row": 0, "span": 5, "rows": 7},
            {"id": "home", "type": "homeassistant", "col": 0, "row": 4, "span": 7, "rows": 5, "hidden": true},
            {"id": "dock", "type": "dock", "col": 0, "row": 7, "span": 7, "rows": 9, "tile": 120, "gap": 16, "padY": 40, "fade": 110},
            {"id": "onhome", "type": "onhome", "col": 7, "row": 7, "span": 5, "rows": 9}
        ]}));
        let mut lps = vec![json!({"id": APPS_TILE, "title": "Apps", "unmovable": true})];
        lps.extend((1..apps).map(|i| json!({"id": format!("app{i}"), "title": format!("App {i}")})));
        h.update(&Input::Luna { tag: LP_TAG, payload: json!({"launchPoints": lps}) }, 1100);
        h
    }

    #[test]
    fn left_from_the_right_cards_crosses_to_the_dock_and_clock_after_a_profile_switch() {
        let mut h = side_dock_home(14);
        assert_eq!(h.state()["cards"], json!([["clock", 64, 134, 1037, 379], ["weather", 1121, 134, 735, 379], ["onhome", 1121, 533, 735, 493]]));
        assert_eq!((h.dock.cols(), h.dock.total_rows()), (5, 3));
        h.dock.focus(2);
        h.focus.focus(Id(DOCK_ID + 2));
        assert!(h.focus.focus(h.widget_id("onhome").unwrap()));
        say_profiles(&mut h, "owner", 1, 1200);
        h.open_picker(&mut Vec::new());
        press(&mut h, "right", 1600);
        let picker = Id(super::super::picker::TILE_ID + 1);
        assert_eq!(h.focus.current(), Some(picker));

        say_profiles(&mut h, "ana", 1, 1700);
        assert_eq!(h.layer, Layer::None);
        assert!(!h.focus.is_live(picker), "the closed picker cannot take focus");
        assert_eq!(h.state()["picker"]["up"], false);
        assert_eq!(h.state()["widgetFocusId"], "onhome", "the picker returns the focus to the card");
        press(&mut h, "left", 2000);
        assert_eq!((h.focus.current(), h.dock.index), (Some(Id(DOCK_ID + 4)), 4), "the top-right dock icon, not the tile remembered at index 2");

        assert!(h.focus.focus(h.widget_id("weather").unwrap()));
        press(&mut h, "left", 2100);
        assert_eq!(h.state()["widgetFocusId"], "clock");
    }

    #[test]
    fn left_enters_the_rightmost_tile_on_the_top_visible_dock_row_when_scrolled() {
        let mut h = side_dock_home(35);
        h.dock.focus(30);
        h.register_dock();
        h.focus.focus(Id(DOCK_ID + 30));
        assert_eq!(h.dock.scroll_row, 2);
        assert!(h.focus.focus(h.widget_id("onhome").unwrap()));
        press(&mut h, "left", 2000);
        assert_eq!((h.focus.current(), h.dock.index, h.dock.scroll_row), (Some(Id(DOCK_ID + 20)), 20, 2));
    }

    #[test]
    fn a_theme_that_hides_a_tile_or_a_launch_point_that_goes_closes_the_dock_up_and_keeps_the_focus_on_the_dock() {
        let mut h = home();
        let mut lps = vec![json!({"id": APPS_TILE, "title": "Apps", "unmovable": true, "icon": "/a.png"})];
        lps.extend((1..6).map(|n| json!({"id": format!("app{n}"), "title": format!("App {n}"), "icon": "/a.png", "iconColor": "#101010"})));
        h.update(&Input::Luna { tag: LP_TAG, payload: json!({"launchPoints": lps}) }, 1100);
        h.dock.focus(2);
        h.register_dock();
        h.focus.focus(Id(DOCK_ID + 2));
        h.update(&Input::Fetched { tag: THEME_TAG, status: 200, data: json!({"apps": {"dockHide": ["app1"]}}) }, 1200);
        assert_eq!(h.dock.ids(), [APPS_TILE, "app2", "app3", "app4", "app5"]);
        assert_eq!((h.dock.index, h.focus.current()), (1, Some(Id(DOCK_ID + 1))), "the focus follows app2 to its new place");
        assert!(h.focus.focus(Id(DOCK_ID + 4)) && !h.focus.focus(Id(DOCK_ID + 5)), "five tiles are registered, no stale sixth");
        assert!(h.apps.by_id("app1").is_some_and(|a| !a.on_dock) && h.apps.by_id("app2").is_some_and(|a| a.on_dock), "the Apps library sees the same dock");
        lps.remove(3);
        h.update(&Input::Luna { tag: LP_TAG, payload: json!({"launchPoints": lps}) }, 1300);
        assert_eq!(h.dock.ids(), [APPS_TILE, "app2", "app4", "app5"]);
        assert_eq!(h.focus.current(), Some(Id(DOCK_ID + 1)), "the focused app was not the one that went");
        h.dock.focus(2);
        h.register_dock();
        h.focus.focus(Id(DOCK_ID + 2));
        lps.remove(3);
        h.update(&Input::Luna { tag: LP_TAG, payload: json!({"launchPoints": lps}) }, 1400);
        assert_eq!((h.dock.index, h.focus.current()), (2, Some(Id(DOCK_ID + 2))), "the focused app went: the tile that took its place");
    }

    #[test]
    fn right_at_the_end_of_a_dock_row_rolls_over_to_the_next_row_and_left_at_its_start_comes_back() {
        let mut h = home();
        let mut lps = vec![json!({"id": APPS_TILE, "title": "Apps", "unmovable": true, "icon": "/a.png"})];
        lps.extend((1..30).map(|n| json!({"id": format!("app{n}"), "title": format!("App {n}"), "icon": "/a.png", "iconColor": "#101010"})));
        h.update(&Input::Luna { tag: LP_TAG, payload: json!({"launchPoints": lps}) }, 1100);
        let cols = h.dock.cols();
        assert_eq!((cols, h.dock.points.len(), h.dock.visible_rows()), (12, 30, 2));
        let at = |h: &mut Home, i: usize| {
            h.dock.focus(i);
            h.register_dock();
            h.focus.focus(Id(DOCK_ID + i as u32));
        };
        at(&mut h, cols - 1);
        press(&mut h, "right", 2000);
        assert_eq!((h.dock.index, h.focus.current()), (cols, Some(Id(DOCK_ID + cols as u32))), "the next row's first tile");
        press(&mut h, "left", 2100);
        assert_eq!((h.dock.index, h.focus.current()), (cols - 1, Some(Id(DOCK_ID + cols as u32 - 1))), "the row above's last tile");
        press(&mut h, "left", 2200);
        assert_eq!(h.dock.index, cols - 2, "inside a row the arrows are as before");
        at(&mut h, 0);
        press(&mut h, "left", 2300);
        assert_eq!(h.dock.index, 0, "the start of the dock holds");
        at(&mut h, 29);
        press(&mut h, "right", 2400);
        assert_eq!(h.dock.index, 29, "the end of the dock holds");
        // onto a row that is below the two shown: the dock scrolls to it and the tile is registered inside the card
        at(&mut h, 2 * cols - 1);
        press(&mut h, "right", 2500);
        let (card, tile) = (h.dock_rect().unwrap(), h.focus.frame(Id(DOCK_ID + 2 * cols as u32)).unwrap());
        assert_eq!((h.dock.index, h.dock.scroll_row), (2 * cols, 1));
        assert!(tile.y >= card.y as f32 && tile.bottom() <= (card.y + card.h) as f32, "{tile:?} in {card:?}");
    }

    #[test]
    fn ok_on_a_tile_launches_and_a_digit_opens_a_tile_and_apps_opens_the_library() {
        let mut h = home();
        to_the_dock_under_the_home_card(&mut h, 2000);
        assert_eq!(h.state()["focusLayer"], "dock");
        h.focus_dock_tile(1);
        let out = press(&mut h, "ok", 2400);
        assert!(out.iter().any(|e| matches!(e, Effect::Luna { uri, payload, .. } if uri.ends_with("/launch") && payload["id"] == "netflix")));
        let out = press(&mut h, "3", 2600);
        assert!(out.iter().any(|e| matches!(e, Effect::Luna { payload, .. } if payload["id"] == "youtube")));
        assert_eq!(h.dock.index, 2);
        press(&mut h, "1", 2700);
        assert_eq!(h.layer, Layer::Apps);
        press(&mut h, "back", 2800);
        assert_eq!(h.layer, Layer::None);
    }

    #[test]
    fn a_held_ok_on_a_card_opens_the_editor_and_its_release_is_not_an_ok() {
        let mut h = home();
        press(&mut h, "down", 2000);
        h.update(&Input::Key { name: "ok".into(), down: true, repeat: false }, 3000);
        assert!(h.editor.is_none());
        h.update(&Input::Tick, 3800);
        assert_eq!(h.layer, Layer::Edit);
        h.update(&Input::Key { name: "ok".into(), down: true, repeat: true }, 3850);
        h.update(&Input::Key { name: "ok".into(), down: false, repeat: false }, 3900);
        assert_eq!(h.editor.as_ref().map(|e| e.state()), Some(super::super::editor::State::On), "the release of the hold opened nothing");
        assert_eq!(h.editor.as_ref().map(|e| e.target().clone()), Some(super::super::editor::Target::Widget("news".into())));
    }

    #[test]
    fn a_held_ok_on_a_tile_opens_its_options_and_move_picks_it_up() {
        let mut h = home();
        press(&mut h, "2", 1500);
        h.close_all();
        assert_eq!(h.dock.index, 1);
        h.update(&Input::Key { name: "ok".into(), down: true, repeat: false }, 3000);
        h.update(&Input::Tick, 3800);
        assert_eq!(h.layer, Layer::Menu);
        assert_eq!(h.menu_ids(), vec!["open", "move", "hide-dock", "rename", "uninstall"]);
        h.update(&Input::Key { name: "ok".into(), down: false, repeat: false }, 3900);
        assert_eq!(h.layer, Layer::Menu, "the release of the hold is not an OK");
        press(&mut h, "down", 4000);
        press(&mut h, "ok", 4100);
        assert!(h.dock.moving);
        press(&mut h, "right", 4200);
        assert_eq!(h.dock.ids()[2], "netflix");
        let out = press(&mut h, "ok", 4300);
        assert!(out.iter().any(|e| matches!(e, Effect::Write { path, text } if path == "theme/theme.json" && text.contains("dockOrder"))));
        assert!(!h.dock.moving);
    }

    #[test]
    fn the_dock_shows_no_names_until_the_themes_apps_say_so_and_another_profiles_theme_does_not_inherit_them() {
        let mut h = home();
        assert!(!h.dock_names());
        h.update(&Input::Fetched { tag: THEME_TAG, status: 200, data: json!({"apps": {"showNames": true}}) }, 1100);
        assert!(h.dock_names());
        h.update(&Input::Fetched { tag: THEME_TAG, status: 200, data: json!({"apps": {"dockHide": []}}) }, 1200);
        assert!(!h.dock_names(), "a theme without the key is off");
    }

    fn tile_centre(h: &Home, i: usize) -> (f32, f32) {
        let f = h.focus.frame(Id(DOCK_ID + i as u32)).expect("a registered tile");
        (f.x + f.w / 2.0, f.y + f.h / 2.0)
    }

    fn pointer(h: &mut Home, (x, y): (f32, f32), buttons: u32, at: u64) -> Vec<Effect> {
        h.update(&Input::Pointer { x, y, buttons, visible: true }, at)
    }

    #[test]
    fn a_picked_up_tile_is_dragged_by_the_pointer_and_dropped_where_it_was_let_go() {
        let mut h = home();
        h.focus_dock_tile(1);
        assert!(h.dock.begin_move());
        let held = h.dock.ids()[1].clone();
        let from = tile_centre(&h, 1);
        let grab = (from.0 + 12.0, from.1 - 9.0);
        pointer(&mut h, grab, 0, 2000);
        pointer(&mut h, grab, 1, 2010);
        assert!(h.dock.moving, "a press on the tile does not end the move");
        let rect = h.dock_rect().unwrap();
        assert_eq!(h.dock_carry(), Some((from.0 - rect.x as f32, from.1 - rect.y as f32 + h.dock.scroll_px())), "held where it stands, by the grip it was taken with");
        // over the fourth place: the tile takes it and the three it passed close up behind
        let over = tile_centre(&h, 3);
        pointer(&mut h, (over.0 + 12.0, over.1 - 9.0), 1, 2050);
        assert_eq!((h.dock.index, h.dock.ids()[3].as_str()), (3, held.as_str()));
        assert_eq!(h.focus.current(), Some(Id(DOCK_ID + 3)), "the focus goes with it");
        let carry = h.dock_carry().expect("held");
        assert_eq!(carry.0, over.0 - rect.x as f32, "drawn under the pointer, not in its place");
        // off the card: nothing changes
        pointer(&mut h, (rect.x as f32 - 40.0, over.1), 1, 2060);
        assert_eq!(h.dock.index, 3);
        let out = pointer(&mut h, over, 0, 2100);
        assert!(!h.dock.moving && h.dock_carry().is_none());
        assert!(out.iter().any(|e| matches!(e, Effect::Write { path, text } if path == "theme/theme.json" && text.contains("dockOrder"))), "the order is saved");
        assert_eq!(h.dock.ids()[3], held);
    }

    #[test]
    fn a_press_beside_a_picked_up_tile_puts_it_down_and_back_while_it_is_held_puts_it_back() {
        let mut h = home();
        h.focus_dock_tile(1);
        assert!(h.dock.begin_move());
        let before = h.dock.ids();
        let other = tile_centre(&h, 3);
        pointer(&mut h, other, 0, 2000);
        pointer(&mut h, other, 1, 2010);
        assert!(!h.dock.moving, "the press put it down");
        assert_eq!(h.dock.ids(), before, "where it stood, and the tile pressed was not opened");
        pointer(&mut h, other, 0, 2020);
        h.focus_dock_tile(1);
        assert!(h.dock.begin_move());
        let at = tile_centre(&h, 1);
        pointer(&mut h, at, 0, 3000);
        pointer(&mut h, at, 1, 3010);
        let over = tile_centre(&h, 3);
        pointer(&mut h, over, 1, 3050);
        assert_eq!(h.dock.index, 3);
        press(&mut h, "back", 3100);
        assert_eq!((h.dock.ids(), h.dock.moving, h.dock_carry()), (before, false, None));
        let out = pointer(&mut h, over, 0, 3200);
        assert!(!out.iter().any(|e| matches!(e, Effect::Write { .. } | Effect::Luna { .. })), "the release after Back saves and opens nothing");
    }

    #[test]
    fn all_apps_can_be_moved_from_its_menu_and_never_hidden_or_removed() {
        let mut h = home();
        h.dock.focus(0);
        h.open_tile_menu(&mut Vec::new());
        assert_eq!(h.menu_ids(), vec!["open", "move", "rename"]);
    }

    #[test]
    fn a_click_on_an_option_of_a_tile_sheet_picks_it_and_a_click_beside_it_puts_it_away() {
        let mut h = home();
        press(&mut h, "2", 1500);
        h.close_all();
        h.open_tile_menu(&mut Vec::new());
        let (spec, st) = h.menu_view().expect("the sheet");
        let words: Vec<&str> = spec.rows.iter().filter_map(|r| if let super::super::popup::Row::Action { label, .. } = r { Some(label.as_str()) } else { None }).collect();
        assert_eq!(&words[1..3], ["Move", "Hide"], "the words of a card's footer");
        let lay = super::super::popup::layout(&h.onhome_metrics, &spec, st.top);
        let f = lay.rows[spec.rows.iter().position(|r| r.id() == Some("move")).unwrap()].frame;
        let (x, y) = (f.x + f.w / 2.0, f.y + f.h / 2.0);
        h.update(&Input::Pointer { x, y, buttons: 0, visible: true }, 3000);
        h.update(&Input::Pointer { x, y, buttons: 1, visible: true }, 3010);
        assert!(h.dock.moving, "a click on Move picks the tile up");
        let mut h = home();
        h.open_tile_menu(&mut Vec::new());
        h.update(&Input::Pointer { x: 4.0, y: 4.0, buttons: 0, visible: true }, 3000);
        h.update(&Input::Pointer { x: 4.0, y: 4.0, buttons: 1, visible: true }, 3010);
        assert_eq!(h.layer, Layer::None, "a click beside the sheet puts it away");
    }

    fn removals(out: &[Effect]) -> usize {
        out.iter().filter(|e| matches!(e, Effect::Luna { uri, .. } if uri.ends_with("/remove"))).count()
    }

    /// Home with the tile menu of the second tile (Netflix) up and its Uninstall row in front.
    fn menu_on_uninstall() -> Home {
        let mut h = home();
        press(&mut h, "2", 1500);
        h.close_all();
        h.update(&Input::Key { name: "ok".into(), down: true, repeat: false }, 3000);
        h.update(&Input::Tick, 3800);
        h.update(&Input::Key { name: "ok".into(), down: false, repeat: false }, 3900);
        assert_eq!(h.layer, Layer::Menu);
        for k in 0..4 {
            press(&mut h, "down", 4000 + k * 100);
        }
        assert_eq!(h.menu_front(), "uninstall");
        h
    }

    #[test]
    fn uninstall_asks_first_keep_it_has_the_focus_and_back_or_ok_on_it_removes_nothing() {
        let mut h = menu_on_uninstall();
        let out = press(&mut h, "ok", 5000);
        assert_eq!((h.layer, removals(&out)), (Layer::Confirm, 0), "OK on Uninstall asks, it does not remove");
        assert_eq!(h.confirm.as_ref().map(|c| (c.app_id.as_str(), c.index)), Some(("netflix", 0)), "Keep it is in front");
        // the surface reports the answers' places: the safe one has the focus
        h.set_confirm_frames(&[ui::geometry::Frame::new(700.0, 600.0, 160.0, 64.0), ui::geometry::Frame::new(880.0, 600.0, 200.0, 64.0)]);
        assert_eq!(h.focus.current(), Some(Id(CONFIRM_ID)));
        let out = press(&mut h, "ok", 5200);
        assert_eq!((h.layer, removals(&out)), (Layer::None, 0), "OK on the default is Keep it");
        assert!(h.confirm.is_none());
        // Back is Keep it as well
        let mut h = menu_on_uninstall();
        press(&mut h, "ok", 5000);
        let out = press(&mut h, "back", 5200);
        assert_eq!((h.layer, removals(&out)), (Layer::None, 0));
    }

    #[test]
    fn only_ok_on_uninstall_after_moving_to_it_removes_and_once() {
        let mut h = menu_on_uninstall();
        press(&mut h, "ok", 5000);
        h.set_confirm_frames(&[ui::geometry::Frame::new(700.0, 600.0, 160.0, 64.0), ui::geometry::Frame::new(880.0, 600.0, 200.0, 64.0)]);
        let mut out = press(&mut h, "right", 5100);
        assert_eq!((h.layer, removals(&out)), (Layer::Confirm, 0), "moving to Uninstall removes nothing");
        assert_eq!(h.focus.current(), Some(Id(CONFIRM_ID + 1)));
        // the press and the release of one OK is one answer
        out = h.update(&Input::Key { name: "ok".into(), down: true, repeat: false }, 5200);
        assert_eq!(removals(&out), 0, "a press alone answers nothing");
        out = h.update(&Input::Key { name: "ok".into(), down: false, repeat: false }, 5240);
        assert_eq!((h.layer, removals(&out)), (Layer::None, 1));
        assert!(out.iter().any(|e| matches!(e, Effect::Luna { payload, .. } if payload["id"] == "netflix")));
        let again = h.update(&Input::Key { name: "ok".into(), down: false, repeat: false }, 5300);
        assert_eq!(removals(&again), 0, "a release with no press is nothing");
    }

    #[test]
    fn a_click_on_an_answer_gives_it_and_only_apps_lg_lets_go_that_are_not_protected_have_the_row() {
        let mut h = menu_on_uninstall();
        press(&mut h, "ok", 5000);
        let (keep, remove) = (ui::geometry::Frame::new(700.0, 600.0, 160.0, 64.0), ui::geometry::Frame::new(880.0, 600.0, 200.0, 64.0));
        h.set_confirm_frames(&[keep, remove]);
        let at = |f: &ui::geometry::Frame| (f.x + 10.0, f.y + 10.0);
        let click = |h: &mut Home, (x, y): (f32, f32), t: u64| {
            let mut all = Vec::new();
            for (b, dt) in [(0, 0), (1, 20), (0, 40)] {
                all.extend(h.update(&Input::Pointer { x, y, buttons: b, visible: true }, t + dt));
            }
            all
        };
        let out = click(&mut h, at(&keep), 5100);
        assert_eq!((h.layer, removals(&out)), (Layer::None, 0), "a click on Keep it keeps it");
        let mut h = menu_on_uninstall();
        press(&mut h, "ok", 5000);
        h.set_confirm_frames(&[keep, remove]);
        let out = click(&mut h, at(&remove), 5100);
        assert_eq!((h.layer, removals(&out)), (Layer::None, 1));
        // the row is only for what LG lets go and is not LG's, LumaTV's or the Homebrew Channel's
        let rows = |lp: Value| Home::menu_spec(&json!({"id": lp["id"], "removable": super::super::dock::removable_app(&lp), "onDock": true}), "dock", true).rows.iter().any(|r| r.id() == Some("uninstall"));
        assert!(rows(json!({"id": "org.webosbrew.hyperhdr.loader", "removable": true})));
        assert!(!rows(json!({"id": "org.nphil.lumatv", "removable": true})));
        assert!(!rows(json!({"id": "org.nphil.lumatv.card", "removable": true})));
        assert!(!rows(json!({"id": "org.webosbrew.hbchannel", "removable": true})));
        assert!(!rows(json!({"id": "com.webos.app.browser", "removable": true})));
        assert!(!rows(json!({"id": "netflix", "removable": true, "systemApp": true})));
        assert!(!rows(json!({"id": "netflix", "removable": false})));
        assert!(!rows(json!({"id": "netflix"})));
        // and only for the owner
        let app = json!({"id": "netflix", "removable": true, "onDock": true});
        assert!(!Home::menu_spec(&app, "dock", false).rows.iter().any(|r| r.id() == Some("uninstall")), "a second profile cannot uninstall");
    }

    #[test]
    fn the_files_are_read_every_two_seconds_and_a_new_layout_is_applied() {
        let mut h = home();
        h.update(&Input::Fetched { tag: THEME_TAG, status: 404, data: Value::Null }, 1100);
        h.update(&Input::Fetched { tag: LAYOUT_TAG, status: 404, data: Value::Null }, 1100);
        let out = h.update(&Input::Tick, 3100);
        assert!(out.iter().any(|e| matches!(e, Effect::Read { tag, .. } if *tag == LAYOUT_TAG)));
        let user = json!({"grid": {"rows": 16}, "widgets": [{"id": "clock", "type": "clock", "col": 0, "row": 0, "span": 6, "rows": 4},
            {"id": "dock", "type": "dock", "col": 0, "row": 9, "span": 12, "rows": 7, "tile": 120, "gap": 16, "padY": 40, "fade": 110}]});
        h.update(&Input::Fetched { tag: THEME_TAG, status: 404, data: Value::Null }, 3200);
        let out = h.update(&Input::Fetched { tag: LAYOUT_TAG, status: 200, data: user }, 3200);
        assert!(out.contains(&Effect::Redraw));
        assert_eq!(h.cards().len(), 1, "the owner's list of cards replaces the shipped one whole");
        assert_eq!(h.cards()[0].span, 6);
    }

    #[test]
    fn the_chip_is_laid_out_on_the_names_measured_width_and_its_avatar_is_set_in_the_left_cap() {
        let c = Chip::new(48.0, Some(50.0));
        assert_eq!((c.inset, c.avatar, c.name_x, c.width), (4.0, 40.0, 54.0, 54.0 + 50.0 + 17.0), "an even 4 px round a 40 px disc in a 48 px pill");
        assert_eq!(c.inset * 2.0 + c.avatar, 48.0);
        let big = Chip::new(108.0, Some(110.0));
        assert_eq!((big.inset, big.avatar), (9.0, 90.0), "the inset follows the pill's height");
        assert_eq!(Chip::new(48.0, None).width, 48.0, "no name: the avatar alone, a round button");
        let mut h = home();
        h.update(&Input::Helper { topic: "profiles".into(), data: json!({"ready": true, "active": "nitin", "owner": "nitin", "canAdmin": true, "switchedAt": 1,
            "profiles": [{"id": "nitin", "name": "Nitin", "initial": "N", "color": "#A79BF5", "active": true, "locked": false}]}) }, 1500);
        assert_eq!(h.name_to_measure().as_deref(), Some("Nitin"), "the surface is asked for the width");
        h.set_name_width("Nitin".into(), 50.0);
        assert_eq!(h.name_to_measure(), None);
        let widths: Vec<f32> = h.status_frames().iter().map(|f| f.2).collect();
        assert_eq!(widths.last().copied(), Some(Chip::new(48.0, Some(50.0)).width), "the chip is the last button, as wide as its parts");
        h.set_text_scale(2.0);
        assert_eq!(h.name_to_measure().as_deref(), Some("Nitin"), "a text size has its own width");
    }

    fn named(h: &mut Home) {
        h.update(&Input::Helper { topic: "profiles".into(), data: json!({"ready": true, "active": "nitin", "owner": "nitin", "canAdmin": true, "switchedAt": 1,
            "profiles": [{"id": "nitin", "name": "Nitin", "initial": "N", "color": "#A79BF5", "active": true, "locked": false}]}) }, 1500);
    }

    #[test]
    fn the_bar_reads_actions_then_who_is_watching_and_the_dpad_walks_it_in_that_order() {
        let mut h = home();
        let kinds: Vec<String> = h.status_items().iter().map(|it| kind_of(it).to_owned()).collect();
        assert_eq!(kinds, ["search", "cameras", "notifications", "settings", "profile"], "finding and watching first, the bell and the gear after, the chip last");
        let purposes: Vec<Purpose> = kinds.iter().map(|k| Purpose::of(k)).collect();
        assert_eq!(purposes, [Purpose::Action, Purpose::Action, Purpose::Action, Purpose::Action, Purpose::Identity]);
        let frames = h.status_frames();
        assert!(frames.windows(2).all(|w| w[0].0 + w[0].2 < w[1].0), "left to right, no overlap: {frames:?}");
        // the focus starts on the first and Right steps along the bar in the order it is drawn; Left comes back
        assert_eq!(h.focus.current(), Some(Id(STATUS_ID)));
        for i in 1..5u32 {
            press(&mut h, "right", 2000 + u64::from(i) * 100);
            assert_eq!(h.focus.current(), Some(Id(STATUS_ID + i)), "Right {i}");
        }
        press(&mut h, "right", 2600);
        assert_eq!(h.focus.current(), Some(Id(STATUS_ID + 4)), "the end of the bar holds");
        for i in (0..4u32).rev() {
            press(&mut h, "left", 3000 + u64::from(i) * 100);
            assert_eq!(h.focus.current(), Some(Id(STATUS_ID + i)), "Left to {i}");
        }
    }

    #[test]
    fn the_gaps_are_the_themes_spacing_inside_a_group_and_between_groups_and_the_pill_hugs_them() {
        let mut h = home();
        named(&mut h);
        h.set_name_width("Nitin".into(), 47.63);
        let frames = h.status_frames();
        let pill = h.status_pill();
        let (within, between) = (h.status_gaps.0, h.status_gaps.1);
        assert_eq!((within, between), (8.0, 20.0), "space(2) and space(5) of the shipped theme");
        for i in 0..3 {
            assert_eq!(frames[i + 1].0 - (frames[i].0 + frames[i].2), within, "buttons {i} and {}", i + 1);
        }
        assert_eq!(frames[4].0 - (frames[3].0 + frames[3].2), between, "the chip stands apart from the actions");
        assert_eq!((frames[0].0 - pill.x, pill.x + pill.w - (frames[4].0 + frames[4].2)), (STATUS_INSET, STATUS_INSET), "concentric with the pill's caps");
        assert!((pill.x + pill.w / 2.0 - 960.0).abs() <= 0.5, "the pill is in the middle of the screen until the owner moves it: {pill:?}");
        assert_eq!((frames[0].1 - pill.y, pill.y + pill.h - (frames[0].1 + frames[0].3)), (STATUS_INSET, STATUS_INSET));
        // a theme with another spacing scale moves the rhythm
        let mut theme = h.theme.clone();
        theme["space"] = json!([4, 6, 12, 16, 24, 24, 32, 40]);
        h.set_theme(theme);
        let again = h.status_frames();
        assert_eq!((again[1].0 - (again[0].0 + again[0].2), again[4].0 - (again[3].0 + again[3].2)), (6.0, 24.0));
    }

    #[test]
    fn switched_off_the_cameras_lose_their_button_and_get_it_back_when_switched_on() {
        let theme = lumatv_tokens::Tokens::shipped().json().clone();
        let shipped: Value = serde_json::from_str(include_str!("../../../../payload/theme/layout.json")).unwrap();
        let layout = json!({"grid": {"rows": 16}, "widgets": [{"id": "dock", "type": "dock", "col": 0, "row": 9, "span": 12, "rows": 7, "tile": 120, "gap": 16, "padY": 40, "fade": 110}]});
        let mut h = Home::new(theme, shipped, layout);
        h.start(1000);
        let kinds = |h: &Home| h.status_items().iter().map(|it| kind_of(it).to_owned()).collect::<Vec<_>>();
        assert_eq!(kinds(&h)[1], "cameras", "no word from the helper is not off");
        let rev = h.chrome_rev();
        h.update(&Input::Helper { topic: "cameras".into(), data: json!({"state": "off", "cameras": []}) }, 1100);
        assert_eq!(kinds(&h), ["search", "notifications", "settings", "profile"]);
        assert_ne!(h.chrome_rev(), rev, "the chrome is made again");
        h.update(&Input::Helper { topic: "cameras".into(), data: json!({"state": "unlinked", "cameras": []}) }, 1200);
        assert_eq!(kinds(&h)[1], "cameras");
    }

    #[test]
    fn switched_off_home_assistant_loses_its_card_and_gets_it_back_when_switched_on() {
        let theme = lumatv_tokens::Tokens::shipped().json().clone();
        let shipped: Value = serde_json::from_str(include_str!("../../../../payload/theme/layout.json")).unwrap();
        let layout = json!({"grid": {"rows": 16}, "widgets": [{"id": "smart", "type": "onhome", "col": 0, "row": 0, "span": 6, "rows": 4},
                                         {"id": "dock", "type": "dock", "col": 0, "row": 9, "span": 12, "rows": 7, "tile": 120, "gap": 16, "padY": 40, "fade": 110}]});
        let mut h = Home::new(theme, shipped, layout);
        h.start(1000);
        let cards = |h: &Home| h.cards().into_iter().map(|e| e.id).collect::<Vec<_>>();
        assert_eq!(cards(&h), ["smart"], "no word from the helper is not off");
        let switch = |state: &str| json!({"plugins": [], "firstParty": [{"id": "home-assistant", "state": state, "firstParty": true}]});
        let rev = h.chrome_rev();
        h.update(&Input::Helper { topic: "plugins".into(), data: switch("off") }, 1100);
        assert!(cards(&h).is_empty());
        let card = h.widget_id("smart").unwrap();
        assert!(h.focus.frame(card).is_none(), "nothing to reach");
        assert_ne!(h.chrome_rev(), rev, "the card is made again");
        h.update(&Input::Helper { topic: "plugins".into(), data: switch("on") }, 1200);
        assert_eq!(cards(&h), ["smart"]);
        assert!(h.focus.frame(card).is_some(), "the card is reached by the arrows again");
    }

    #[test]
    fn every_edge_of_the_bar_is_on_a_whole_pixel_at_every_text_size_and_name_width() {
        for scale in [1.0, 1.25, 1.5, 1.75, 2.0] {
            for name_width in [38.2, 47.63, 90.9] {
                let mut h = home();
                h.set_text_scale(scale);
                named(&mut h);
                h.set_name_width("Nitin".into(), name_width);
                let pill = h.status_pill();
                let whole = |v: f32| (v - v.round()).abs() < 1e-4;
                assert!([pill.x, pill.y, pill.w, pill.h].into_iter().all(whole), "pill at {scale} / {name_width}: {pill:?}");
                for f in h.status_frames() {
                    assert!([f.0, f.1, f.2, f.3].into_iter().all(whole), "button at {scale} / {name_width}: {f:?}");
                    assert_eq!(f.3 % 2.0, 0.0, "an even height: a glyph centred on it and a lift grown about it keep whole edges ({f:?})");
                }
                let chip = h.chip();
                assert!([chip.inset, chip.avatar, chip.name_x, chip.width].into_iter().all(whole), "chip at {scale} / {name_width}: {chip:?}");
                for f in [h.bell_frame(), h.camera_frame()] {
                    assert!(f.into_iter().all(whole), "{f:?}");
                }
            }
        }
    }

    #[test]
    fn the_camera_button_sits_beside_the_bell_and_asks_for_the_camera_list() {
        let mut h = home();
        let (bell, camera) = (h.bell_frame(), h.camera_frame());
        assert_eq!(camera[0] + camera[2] + h.status_gaps.0, bell[0], "next to the bell, a gap of the group's");
        while h.focus.current() != Some(Id(STATUS_ID + h.status_index("cameras").unwrap() as u32)) {
            press(&mut h, "right", 2000);
        }
        press(&mut h, "ok", 2100);
        assert_eq!(h.take_requests(), vec![Request::CameraList]);
        assert!(h.status_frames().len() == h.status_items().len(), "a frame for every button");
    }

    #[test]
    fn back_on_a_card_or_on_the_status_bar_asks_for_nothing() {
        let mut h = smart_home(json!([lamp()]));
        h.walk_to_card("smart", 1100);
        press(&mut h, "back", 2000);
        let mut bar = home();
        while bar.focus.current() != Some(Id(STATUS_ID + bar.status_index("cameras").unwrap() as u32)) {
            press(&mut bar, "right", 2000);
        }
        press(&mut bar, "back", 2100);
        assert!(h.take_requests().is_empty() && bar.take_requests().is_empty(), "a single Back at the top of Home is the compositor's, not a request of the task manager");
    }

    /// The owner placed the status bar (`layout.overlays.statusbar` of the theme).
    fn placed(h: &mut Home, anchor: &str, dx: f64) {
        let mut theme = h.theme.clone();
        theme["layout"] = json!({"overlays": {"statusbar": {"anchor": anchor, "dx": dx, "dy": 0}}});
        h.set_theme(theme);
    }

    const PLACES: [(&str, f64); 5] = [("top-left", 0.0), ("top", 0.0), ("top-right", 0.0), ("top", 0.2), ("top", -0.3)];

    #[test]
    fn the_status_bar_is_centred_by_default_follows_its_placement_and_keeps_its_buttons_and_their_order() {
        let mut h = home();
        named(&mut h);
        h.set_name_width("Nitin".into(), 47.63);
        let centre = |h: &Home| h.status_pill().x + h.status_pill().w / 2.0;
        assert!((centre(&h) - 960.0).abs() <= 0.5, "the middle of the screen until the owner moves it");
        let order: Vec<&str> = ["search", "cameras", "notifications", "settings", "profile"].to_vec();
        for (anchor, dx) in PLACES {
            placed(&mut h, anchor, dx);
            let pill = h.status_pill();
            assert!(pill.x >= 64.0 && pill.x + pill.w <= 1856.0 && pill.y == 54.0, "{anchor} {dx}: on the screen, in the safe area: {pill:?}");
            let frames = h.status_frames();
            assert!(frames.iter().all(|f| f.0 >= pill.x && f.0 + f.2 <= pill.x + pill.w && f.1 >= pill.y && f.1 + f.3 <= pill.y + pill.h), "{anchor} {dx}: {frames:?} in {pill:?}");
            assert!(frames.windows(2).all(|w| w[0].0 + w[0].2 < w[1].0), "left to right, no overlap");
            assert_eq!(order.iter().map(|k| h.status_index(k).unwrap()).collect::<Vec<_>>(), [0, 1, 2, 3, 4], "the D-pad order does not depend on where the pill is");
            // the focus engine has each button where it is drawn
            for (i, f) in frames.iter().enumerate() {
                let got = h.focus.frame(Id(STATUS_ID + i as u32)).map(|g| (g.x, g.w));
                assert_eq!(got, Some((f.0, f.2)), "{anchor} {dx}: button {i} is registered where it is drawn");
            }
        }
        placed(&mut h, "top-left", 0.0);
        assert_eq!(h.status_pill().x, 64.0);
        placed(&mut h, "top-right", 0.0);
        assert_eq!(h.status_pill().x + h.status_pill().w, 1856.0);
    }

    fn tuner_topic(h: &mut Home, streaming: bool, converting: bool) {
        h.update(&Input::Helper { topic: crate::tuner_use::TOPIC.into(), data: json!({"streaming": streaming, "clients": u8::from(streaming), "converting": converting}) }, 1600);
    }

    fn tuner_at(h: &mut Home, place: &str) {
        let mut theme = h.theme.clone();
        theme["layout"] = json!({"statusBar": {"tuner": place}});
        h.set_theme(theme);
    }

    #[test]
    fn the_tuner_glyphs_are_on_the_bar_only_while_in_use_at_the_end_the_owner_chose_and_never_take_a_focus_slot() {
        for scale in [1.0, 2.0] {
            let mut h = home();
            h.set_text_scale(scale);
            named(&mut h);
            h.set_name_width("Nitin".into(), 47.63);
            let (idle, buttons) = (h.status_pill(), h.status_frames());
            assert!(h.tuner_frame().is_none(), "text {scale}: nothing while idle");
            tuner_topic(&mut h, true, false);
            assert_eq!(h.tuner_glyphs(), ["antenna"]);
            let (pill, f) = (h.status_pill(), h.tuner_frame().unwrap());
            assert!(pill.w > idle.w && f.0 >= h.status_frames().last().map(|b| b.0 + b.2).unwrap() && f.0 + f.2 <= pill.x + pill.w, "text {scale}: right of the buttons, in the pill: {f:?} {pill:?}");
            assert_eq!(h.status_frames().len(), buttons.len(), "text {scale}: not a button");
            tuner_topic(&mut h, true, true);
            assert_eq!(h.tuner_glyphs(), ["antenna", "cpu"]);
            assert!(h.tuner_frame().unwrap().2 > f.2);
            tuner_at(&mut h, "left");
            let (pill, f, frames) = (h.status_pill(), h.tuner_frame().unwrap(), h.status_frames());
            assert!(f.0 >= pill.x && f.0 + f.2 < frames[0].0 && frames.windows(2).all(|w| w[0].0 + w[0].2 < w[1].0), "text {scale}: left of the buttons: {f:?} {frames:?}");
            tuner_at(&mut h, "off");
            assert!(h.tuner_frame().is_none() && h.status_pill().w == idle.w, "text {scale}: off takes no room");
            tuner_at(&mut h, "right");
            tuner_topic(&mut h, false, false);
            assert!(h.tuner_frame().is_none() && h.status_pill().w == idle.w, "text {scale}: the pill is as it was when the stream ends");
        }
    }

    /// The profile's choice of the chip's end of the bar (`layout.statusBar.profile`) with the bar placed as the owner may have it.
    fn chip_at(h: &mut Home, side: &str, anchor: &str, dx: f64, full: bool) {
        let mut theme = h.theme.clone();
        theme["layout"] = json!({"statusBar": {"profile": side}, "overlays": {"statusbar": {"anchor": anchor, "dx": dx, "dy": 0, "full": full}}});
        h.set_theme(theme);
    }

    #[test]
    fn the_chip_on_the_left_is_the_bars_left_end_the_buttons_its_right_end_and_the_dpad_walks_them_as_drawn() {
        for scale in [1.0, 2.0] {
            for (anchor, dx) in PLACES {
                let tag = format!("{anchor} {dx}, text {scale}");
                let mut h = home();
                h.set_text_scale(scale);
                named(&mut h);
                h.set_name_width("Nitin".into(), 47.63);
                chip_at(&mut h, "right", anchor, dx, false);
                assert_eq!(kinds(&h), ["search", "cameras", "notifications", "settings", "profile"], "{tag}: the right is what it was");
                let at_right = h.status_frames();
                assert_eq!(at_right.last().map(|f| f.0 + f.2), Some(h.status_pill().x + h.status_pill().w - STATUS_INSET), "{tag}: the chip ends the bar");

                chip_at(&mut h, "left", anchor, dx, false);
                assert_eq!(kinds(&h), ["profile", "search", "cameras", "notifications", "settings"], "{tag}: the chip first, as it is drawn");
                let (pill, group, frames) = (h.status_pill(), h.status_group(), h.status_frames());
                assert_eq!((pill.x, pill.x + pill.w), (64.0, 1856.0), "{tag}: the glass spans the bar's row, whatever the placement");
                assert_eq!(frames[0].0, pill.x + STATUS_INSET, "{tag}: the chip at the glass's left inset");
                assert_eq!(frames.last().map(|f| f.0 + f.2), Some(pill.x + pill.w - STATUS_INSET), "{tag}: the buttons end at its right inset");
                assert_eq!(group.x + group.w, pill.x + pill.w, "{tag}: their box is at the right end");
                assert!(frames.windows(2).all(|w| w[0].0 + w[0].2 < w[1].0), "{tag}: left to right, no overlap: {frames:?}");
                assert!(frames.iter().all(|f| f.1 == frames[0].1 && f.3 == frames[0].3 && f.1 >= pill.y && f.1 + f.3 <= pill.y + pill.h), "{tag}: one row, inside the glass");
                let within = h.status_gaps.0;
                for i in 1..4 {
                    let gap = frames[i + 1].0 - (frames[i].0 + frames[i].2);
                    assert_eq!(gap, within, "{tag}: the buttons' gaps are the theme's ({i})");
                }
                for (i, f) in frames.iter().enumerate() {
                    assert_eq!(h.focus.frame(Id(STATUS_ID + i as u32)).map(|g| (g.x, g.w)), Some((f.0, f.2)), "{tag}: button {i} is registered where it is drawn");
                }
                // every popup grows out of its button where it is now, on the screen
                for (kind, got) in [("cameras", h.camera_frame()), ("notifications", h.bell_frame()), ("settings", h.gear_frame()), ("profile", h.chip_frame())] {
                    let f = frames[h.status_index(kind).expect(kind)];
                    assert_eq!(got, [f.0, f.1, f.2, f.3], "{tag}: {kind}'s way in is its button");
                    assert!(got[0] >= 0.0 && got[0] + got[2] <= 1920.0, "{tag}: {kind} on the screen");
                }
                assert_eq!(h.focus.current(), Some(Id(STATUS_ID)), "{tag}: the focus starts on the chip, the first button");
                for i in 1..5u32 {
                    press(&mut h, "right", 2000 + u64::from(i) * 100);
                    assert_eq!(h.focus.current(), Some(Id(STATUS_ID + i)), "{tag}: Right {i}");
                }
                for i in (0..4u32).rev() {
                    press(&mut h, "left", 3000 + u64::from(i) * 100);
                    assert_eq!(h.focus.current(), Some(Id(STATUS_ID + i)), "{tag}: Left to {i}");
                }
                press(&mut h, "ok", 4000);
                assert_eq!(h.layer, Layer::Picker, "{tag}: OK on the chip opens Who's watching");
            }
        }
    }

    #[test]
    fn the_cards_and_the_status_bar_lead_to_each_other_with_the_chip_on_the_left_and_the_strip_fills_between() {
        let mut h = home();
        named(&mut h);
        h.set_name_width("Nitin".into(), 47.63);
        chip_at(&mut h, "left", "top", 0.0, false);
        press(&mut h, "down", 2000);
        assert_ne!(h.state()["focusLayer"], "statusbar", "down from the chip leaves the bar");
        press(&mut h, "up", 2100);
        assert_eq!(h.state()["focusLayer"], "statusbar", "and up comes back to it");
        // with Full width the unread's strip is the room between the chip and the buttons
        chip_at(&mut h, "left", "top", 0.0, true);
        h.set_unread(unread_of(3));
        let (frames, real) = (h.status_frames(), h.status_items().len() - h.strip().items.len());
        assert!(real < frames.len(), "a strip");
        let (chip, first_button) = (frames[0], frames[1]);
        assert!(frames[real..].iter().all(|f| f.0 >= chip.0 + chip.2 && f.0 + f.2 <= first_button.0), "the strip is between the chip and the buttons: {frames:?}");
    }

    #[test]
    fn every_popups_way_in_is_its_buttons_laid_out_frame_wherever_the_pill_sits_and_at_every_text_size() {
        for scale in [1.0, 2.0] {
            let mut h = home();
            h.set_text_scale(scale);
            named(&mut h);
            h.set_name_width("Nitin".into(), 47.63);
            for (anchor, dx) in PLACES {
                placed(&mut h, anchor, dx);
                let frames = h.status_frames();
                for (kind, got) in [("cameras", h.camera_frame()), ("notifications", h.bell_frame()), ("settings", h.gear_frame()), ("profile", h.chip_frame())] {
                    let f = frames[h.status_index(kind).expect(kind)];
                    assert_eq!(got, [f.0, f.1, f.2, f.3], "{kind} at {anchor} {dx}, text {scale}: the button as the bar lays it out now");
                }
            }
        }
    }

    /// The owner placed the status bar and chose whether its glass spreads across the row (`full`).
    fn placed_as(h: &mut Home, anchor: &str, dx: f64, full: bool) {
        let mut theme = h.theme.clone();
        theme["layout"] = json!({"overlays": {"statusbar": {"anchor": anchor, "dx": dx, "dy": 0, "full": full}}});
        h.set_theme(theme);
    }

    #[test]
    fn full_width_spreads_the_glass_edge_to_edge_of_the_cards_grid_while_the_grouped_buttons_stay_where_the_placement_puts_them() {
        for scale in [1.0, 2.0] {
            for (anchor, dx) in PLACES {
                let tag = format!("{anchor} {dx}, text {scale}");
                let mut h = home();
                h.set_text_scale(scale);
                named(&mut h);
                h.set_name_width("Nitin".into(), 47.63);
                let (grid, dock) = (grid::area(&h.drawn_layout()), h.dock_rect().expect("the dock"));
                assert_eq!((grid.x, grid.w), (dock.x, dock.w), "{tag}: the dock spans the cards' grid");
                placed_as(&mut h, anchor, dx, false);
                let (hugging, frames) = (h.status_pill(), h.status_frames());
                assert_eq!(h.status_group(), hugging, "{tag}: without Full width the glass is the box of the buttons");
                // read live: the same theme with one more key
                placed_as(&mut h, anchor, dx, true);
                let (pill, group, spread) = (h.status_pill(), h.status_group(), h.status_frames());
                assert_eq!((pill.x, pill.x + pill.w), (grid.x as f32, (grid.x + grid.w) as f32), "{tag}: edge to edge of the cards' grid");
                assert_eq!((pill.y, pill.h), (hugging.y, hugging.h), "{tag}: in the same row, as tall");
                assert_eq!((group, &spread), (hugging, &frames), "{tag}: the buttons stay grouped where the placement puts them");
                assert!(group.x >= pill.x && group.x + group.w <= pill.x + pill.w, "{tag}: the group is inside the glass: {group:?} in {pill:?}");
                let (within, between) = h.status_gaps;
                for i in 0..4 {
                    let gap = spread[i + 1].0 - (spread[i].0 + spread[i].2);
                    assert_eq!(gap, if i == 3 { between } else { within }, "{tag}: the gaps are the theme's spacing ({i})");
                }
                let whole = |v: f32| (v - v.round()).abs() < 1e-4;
                assert!([pill.x, pill.y, pill.w, pill.h, group.x, group.w].into_iter().all(whole), "{tag}: whole pixels: {pill:?} {group:?}");
                assert!(spread.iter().all(|f| [f.0, f.1, f.2, f.3].into_iter().all(whole)), "{tag}: {spread:?}");
                // the focus engine has each button where it is drawn, and every popup grows from its button's laid-out frame
                for (i, f) in spread.iter().enumerate() {
                    assert_eq!(h.focus.frame(Id(STATUS_ID + i as u32)).map(|g| (g.x, g.w)), Some((f.0, f.2)), "{tag}: button {i} is registered where it is drawn");
                }
                for (kind, got) in [("cameras", h.camera_frame()), ("notifications", h.bell_frame()), ("settings", h.gear_frame()), ("profile", h.chip_frame())] {
                    let f = spread[h.status_index(kind).expect(kind)];
                    assert_eq!(got, [f.0, f.1, f.2, f.3], "{tag}: {kind}'s way in is the button as the bar lays it out now");
                }
                // the D-pad walks the buttons in the order it always did
                assert_eq!(h.focus.current(), Some(Id(STATUS_ID)), "{tag}: the focus starts on Search");
                for i in 1..5u32 {
                    press(&mut h, "right", 2000 + u64::from(i) * 100);
                    assert_eq!(h.focus.current(), Some(Id(STATUS_ID + i)), "{tag}: Right {i}");
                }
                for i in (0..4u32).rev() {
                    press(&mut h, "left", 3000 + u64::from(i) * 100);
                    assert_eq!(h.focus.current(), Some(Id(STATUS_ID + i)), "{tag}: Left to {i}");
                }
            }
        }
    }

    fn unread_of(sources: usize) -> Unread {
        let notes = (0..sources).map(|i| strip::Note { source: format!("Source {i}"), icon: "bell".into(), title: format!("Title {i}"), time: 1000 - i as u64 }).collect();
        Unread::of(notes, sources)
    }

    fn kinds(h: &Home) -> Vec<String> {
        h.status_items().iter().map(|i| kind_of(i).to_owned()).collect()
    }

    #[test]
    fn the_strip_fills_the_free_side_only_with_full_width_and_only_with_something_unread() {
        let mut h = home();
        named(&mut h);
        h.set_name_width("Nitin".into(), 47.63);
        let real = h.status_items().len();
        h.set_unread(unread_of(3));
        placed_as(&mut h, "top-right", 0.0, false);
        assert_eq!(h.status_items().len(), real, "without Full width the bar is the buttons alone");
        placed_as(&mut h, "top-right", 0.0, true);
        assert_eq!(&kinds(&h)[real..], [strip::SOURCE, strip::SOURCE, strip::SOURCE, strip::TICKER]);
        assert_eq!(h.status_frames().len(), h.status_items().len(), "a frame for each");
        h.set_unread(Unread::default());
        assert_eq!(h.status_items().len(), real, "nothing unread: an empty glass");
    }

    #[test]
    fn the_strip_sits_on_the_free_left_of_a_bar_at_the_right_inside_the_glass_and_the_focus_has_it() {
        for scale in [1.0, 2.0] {
            let mut h = home();
            h.set_text_scale(scale);
            named(&mut h);
            h.set_name_width("Nitin".into(), 47.63);
            let real = h.status_items().len();
            placed_as(&mut h, "top-right", 0.0, true);
            h.set_unread(unread_of(9));
            let (pill, group, frames) = (h.status_pill(), h.status_group(), h.status_frames());
            let strip = &frames[real..];
            assert!(strip.len() >= 3, "text {scale}: glyphs and the ticker");
            assert_eq!(strip[0].0, pill.x + STATUS_INSET, "text {scale}: from the glass's inner edge");
            assert!(strip.iter().all(|f| f.0 + f.2 <= group.x && f.1 == frames[0].1 && f.3 == frames[0].3), "text {scale}: left of the buttons, in their row");
            assert!(strip.windows(2).all(|w| w[0].0 + w[0].2 < w[1].0), "text {scale}: in order, apart");
            assert_eq!(kinds(&h).last().map(String::as_str), Some(strip::TICKER));
            for (i, f) in frames.iter().enumerate() {
                assert_eq!(h.focus.frame(Id(STATUS_ID + i as u32)).map(|g| (g.x, g.w)), Some((f.0, f.2)), "text {scale}: {i} is registered where it is drawn");
            }
        }
    }

    #[test]
    fn with_the_ticker_off_only_the_glyphs_show_and_it_is_read_live() {
        let mut h = home();
        named(&mut h);
        h.set_name_width("Nitin".into(), 47.63);
        h.set_unread(unread_of(2));
        placed_as(&mut h, "top-right", 0.0, true);
        assert!(kinds(&h).iter().any(|k| k == strip::TICKER));
        let mut theme = h.theme.clone();
        theme["layout"] = json!({"overlays": {"statusbar": {"anchor": "top-right", "dx": 0, "dy": 0, "full": true, "ticker": false}}});
        h.set_theme(theme);
        let k = kinds(&h);
        assert_eq!(k.iter().filter(|k| *k == strip::SOURCE).count(), 2, "the icons stay");
        assert!(!k.iter().any(|k| k == strip::TICKER), "and the line goes");
    }

    #[test]
    fn ok_on_a_glyph_opens_the_bell_at_its_source_and_on_the_line_at_the_title_it_shows() {
        let mut h = home();
        named(&mut h);
        h.set_name_width("Nitin".into(), 47.63);
        placed_as(&mut h, "top-right", 0.0, true);
        h.set_unread(unread_of(2));
        // Left from Search walks the strip from its right end: the line, then the glyphs
        press(&mut h, "left", 5000);
        press(&mut h, "ok", 5100);
        assert_eq!(h.take_requests(), [Request::NotificationsAt("Source 0".into())], "the newest title is up");
        press(&mut h, "left", 5200);
        press(&mut h, "ok", 5300);
        assert_eq!(h.take_requests(), [Request::NotificationsAt("Source 1".into())]);
        press(&mut h, "left", 5400);
        press(&mut h, "ok", 5500);
        assert_eq!(h.take_requests(), [Request::NotificationsAt("Source 0".into())]);
    }

    #[test]
    fn the_line_turns_to_the_next_title_every_six_seconds_while_home_is_in_front() {
        let mut h = home();
        named(&mut h);
        h.set_name_width("Nitin".into(), 47.63);
        placed_as(&mut h, "top-right", 0.0, true);
        h.update(&Input::Tick, 1000);
        h.set_unread(unread_of(3));
        assert_eq!(h.ticker_title().map(|t| t.text.as_str()), Some("Title 0"));
        h.update(&Input::Tick, 1000 + strip::ROTATE_MS - 1);
        assert_eq!(h.ticker_title().map(|t| t.text.as_str()), Some("Title 0"));
        h.update(&Input::Tick, 1000 + strip::ROTATE_MS);
        assert_eq!(h.ticker_title().map(|t| t.text.as_str()), Some("Title 1"));
    }

    #[test]
    fn the_glass_follows_the_grids_edges_when_the_layouts_safe_margin_is_not_the_shipped_one() {
        let mut h = home();
        named(&mut h);
        h.set_name_width("Nitin".into(), 47.63);
        h.apply_layout(json!({"safe": {"x": 100}}));
        placed_as(&mut h, "top", 0.0, true);
        let (grid, pill) = (grid::area(&h.drawn_layout()), h.status_pill());
        assert_eq!((grid.x, grid.w), (100, 1720));
        assert_eq!((pill.x, pill.x + pill.w), (100.0, 1820.0), "the glass is as wide as the grid is now");
    }

    #[test]
    fn the_chip_keeps_the_last_person_the_helper_named_while_it_does_not_answer() {
        let mut h = home();
        let topic = json!({"ready": true, "active": "nitin", "owner": "nitin", "canAdmin": true, "switchedAt": 1,
            "profiles": [{"id": "nitin", "name": "Nitin", "initial": "N", "color": "#A79BF5", "active": true, "locked": false}]});
        let out = h.update(&Input::Helper { topic: "profiles".into(), data: topic }, 1500);
        let written = out.iter().find_map(|e| if let Effect::Write { path, text } = e { (path == "last-profile.json").then(|| text.clone()) } else { None });
        let written = written.expect("the person is kept in a file");
        // the helper stops: its topic is not ready, and the letter and name stay
        h.update(&Input::Helper { topic: "profiles".into(), data: json!({"ready": false}) }, 1600);
        assert_eq!(h.profile_name(), "Nitin");
        assert_eq!(h.profile().and_then(|p| p.get("initial")).and_then(Value::as_str), Some("N"));
        // a fresh start with the helper down reads the file
        let mut cold = home();
        let out = cold.start(1000);
        assert!(out.iter().any(|e| matches!(e, Effect::Read { tag, path } if *tag == KEPT_PROFILE_TAG && path == "last-profile.json")));
        assert_eq!(cold.profile_name(), "");
        cold.update(&Input::Fetched { tag: KEPT_PROFILE_TAG, status: 200, data: serde_json::from_str(&written).unwrap() }, 1010);
        assert_eq!(cold.profile_name(), "Nitin");
    }

    #[test]
    fn a_profile_switch_closes_what_was_open_and_reads_the_files_again() {
        let mut h = home();
        let topic = |active: &str, at: u64| json!({"ready": true, "active": active, "owner": "nitin", "canAdmin": true, "switchedAt": at,
            "profiles": [{"id": "nitin", "name": "Nitin", "initial": "N", "color": "#A79BF5", "active": active == "nitin", "locked": false},
                         {"id": "isabel", "name": "Isabel", "initial": "I", "color": "#EB6F92", "active": active == "isabel", "locked": false}]});
        h.update(&Input::Helper { topic: "profiles".into(), data: topic("nitin", 1) }, 1500);
        assert_eq!(h.profile_name(), "Nitin");
        press(&mut h, "1", 2000);
        assert_eq!(h.layer, Layer::Apps);
        h.update(&Input::Helper { topic: "profiles".into(), data: topic("nitin", 1) }, 2100);
        assert_eq!(h.layer, Layer::Apps, "the same person again changes nothing");
        let out = h.update(&Input::Helper { topic: "profiles".into(), data: topic("isabel", 2) }, 2200);
        assert_eq!(h.layer, Layer::None);
        assert_eq!(h.profile_name(), "Isabel");
        let out2 = h.update(&Input::Tick, 2201);
        assert!(out.iter().chain(out2.iter()).any(|e| matches!(e, Effect::Read { tag, .. } if *tag == THEME_TAG)), "the working copy is read at once");
    }

    #[test]
    fn words_heard_or_typed_elsewhere_land_in_the_search_field() {
        let mut h = home();
        h.update(&Input::Helper { topic: "voice".into(), data: json!({"ready": true, "state": "heard", "text": "net"}) }, 2000);
        assert_eq!(h.layer, Layer::Search);
        assert_eq!(h.search.text(), "net");
        assert_eq!(h.search.answers()[0].id, "netflix");
        h.update(&Input::Topic { topic: "keyboard.text".into(), data: json!({"text": "you"}) }, 2100);
        assert_eq!(h.search.text(), "you");
        let out = h.update(&Input::Topic { topic: "keyboard.text".into(), data: json!({"text": "you\n"}) }, 2200);
        assert_eq!(h.layer, Layer::None, "Done closes the sheet");
        assert!(!out.iter().any(|e| matches!(e, Effect::Luna { .. })), "Done on a search opens nothing by itself");
    }

    #[test]
    fn search_owns_digit_and_ok_repeats_and_pointer_clicks_use_the_shared_key_geometry() {
        let mut h = home();
        h.set_text_scale(2.0);
        press(&mut h, "search", 2000);
        press(&mut h, "7", 2100);
        assert_eq!(h.search.text(), "7", "digits type instead of opening Quick Access");
        h.update(&Input::Key { name: "ok".into(), down: true, repeat: false }, 2200);
        h.update(&Input::Key { name: "ok".into(), down: true, repeat: true }, 2600);
        h.update(&Input::Key { name: "ok".into(), down: false, repeat: false }, 2700);
        assert_eq!(h.search.text(), "7g", "a held character key types once, without Home's long-press action");
        let key = h.search.key_frames()[15];
        let (x, y) = (key.x + key.w / 2.0, key.y + key.h / 2.0);
        for (at, buttons) in [(2800, 0), (2810, 1), (2820, 0)] {
            h.update(&Input::Pointer { x, y, buttons, visible: true }, at);
        }
        assert_eq!(h.search.text(), "7ge", "the pointer activates the key it clicked, not the previous keyboard focus");
        press(&mut h, "back", 2900);
        assert_eq!(h.layer, Layer::None);
    }

    #[test]
    fn a_late_settings_page_registers_the_new_search_answer_before_a_pointer_click() {
        let mut h = home();
        press(&mut h, "search", 2000);
        h.update(&Input::Topic { topic: "keyboard.text".into(), data: json!({"text": "net"}) }, 2100);
        assert_eq!(h.search.answers().len(), 2);
        h.set_search_pages(vec![json!({"id": "network", "title": "Network", "sub": "Settings"})]);
        assert_eq!(h.search.answers()[2].kind, "web");
        let f = h.search.answer_frame(2);
        let (x, y) = (f.x + f.w / 2.0, f.y + f.h / 2.0);
        let mut out = Vec::new();
        for (at, buttons) in [(2200, 0), (2210, 1), (2220, 0)] {
            out.extend(h.update(&Input::Pointer { x, y, buttons, visible: true }, at));
        }
        assert_eq!(h.layer, Layer::None);
        assert!(out.iter().any(|e| matches!(e, Effect::Luna { payload, .. } if payload["id"] == "com.webos.app.browser" && payload["params"]["target"].as_str().is_some_and(|s| s.contains("net")))));
    }


    #[test]
    fn the_picker_shows_on_wake_when_the_owner_asked_for_it() {
        let mut h = home();
        let mut topic = json!({"ready": true, "active": "nitin", "owner": "nitin", "canAdmin": true, "pickerOnWake": true, "switchedAt": 1,
            "profiles": [{"id": "nitin", "name": "Nitin", "initial": "N", "color": "#A79BF5", "active": true, "locked": false}]});
        h.update(&Input::Helper { topic: "profiles".into(), data: topic.clone() }, 1500);
        h.update(&Input::Topic { topic: "screen".into(), data: json!({"on": false}) }, 1600);
        h.update(&Input::Topic { topic: "screen".into(), data: json!({"on": true}) }, 1700);
        assert_eq!(h.layer, Layer::Picker);
        press(&mut h, "back", 1800);
        assert_eq!(h.layer, Layer::None, "Back keeps the current person");
        topic["pickerOnWake"] = json!(false);
        h.update(&Input::Helper { topic: "profiles".into(), data: topic }, 1900);
        h.update(&Input::Topic { topic: "screen".into(), data: json!({"on": false}) }, 2000);
        h.update(&Input::Topic { topic: "screen".into(), data: json!({"on": true}) }, 2100);
        assert_eq!(h.layer, Layer::None);
    }

    #[test]
    fn a_hover_is_a_cue_and_a_click_selects() {
        let mut h = home();
        let r = h.dock_rect().unwrap();
        let (sx, sy) = h.dock.slot(1);
        let (x, y) = (r.x as f32 + sx as f32 + 10.0, r.y as f32 + sy as f32 + 10.0);
        h.update(&Input::Pointer { x, y, buttons: 0, visible: true }, 2000);
        assert_eq!(h.focus.hovered(), Some(Id(DOCK_ID + 1)));
        assert_eq!(h.state()["focusLayer"], "statusbar", "hover moved no focus");
        let out = h.update(&Input::Pointer { x, y, buttons: 1, visible: true }, 2100);
        assert!(!out.iter().any(|e| matches!(e, Effect::Luna { .. })), "the press selects; nothing opens yet");
        let out = h.update(&Input::Pointer { x, y, buttons: 0, visible: true }, 2200);
        assert!(out.iter().any(|e| matches!(e, Effect::Luna { payload, .. } if payload["id"] == "netflix")), "a click opens what is under it when the button comes up over it");
        h.update(&Input::Key { name: "left".into(), down: true, repeat: false }, 2300);
        assert_eq!(h.focus.hovered(), None, "the next key hides the cue");
    }

    fn launches(out: &[Effect]) -> usize {
        out.iter().filter(|e| matches!(e, Effect::Luna { uri, .. } if uri.ends_with("/launch"))).count()
    }

    /// The pointer over the first dock tile, the tile's centre.
    fn over_tile(h: &Home) -> (f32, f32) {
        let r = h.dock_rect().unwrap();
        let (sx, sy) = h.dock.slot(1);
        (r.x as f32 + sx as f32 + 60.0, r.y as f32 + sy as f32 + 60.0)
    }

    #[test]
    fn a_pointer_that_goes_to_sleep_opens_nothing() {
        let mut h = home();
        let (x, y) = over_tile(&h);
        h.update(&Input::Pointer { x, y, buttons: 0, visible: true }, 2000);
        h.update(&Input::Key { name: "right".into(), down: true, repeat: false }, 2100);
        let mut all = Vec::new();
        // the remote lies still: the pointer is hidden, with the button up and then, as a stray sample, with it down
        for (buttons, visible, at) in [(0, false, 2200), (1, false, 2210), (0, false, 2220), (0, true, 2230)] {
            all.extend(h.update(&Input::Pointer { x, y, buttons, visible }, at));
        }
        assert_eq!(launches(&all), 0, "{all:?}");
        // a release with no press seen is nothing, with the pointer shown
        all.extend(h.update(&Input::Pointer { x, y, buttons: 0, visible: true }, 2300));
        assert_eq!(launches(&all), 0);
    }

    #[test]
    fn a_button_already_down_when_the_pointer_shows_is_not_a_press_and_its_release_is_not_a_click() {
        let mut h = home();
        let (x, y) = over_tile(&h);
        let mut all = Vec::new();
        for (buttons, at) in [(1, 2000), (1, 2020), (0, 2040)] {
            all.extend(h.update(&Input::Pointer { x, y, buttons, visible: true }, at));
        }
        assert_eq!(launches(&all), 0, "{all:?}");
        // the same pointer, now armed, clicks as it should
        for (buttons, at) in [(1, 2100), (0, 2140)] {
            all.extend(h.update(&Input::Pointer { x, y, buttons, visible: true }, at));
        }
        assert_eq!(launches(&all), 1);
    }

    #[test]
    fn a_pointer_that_hides_or_leaves_the_tile_between_the_press_and_the_release_clicks_nothing() {
        let mut h = home();
        let (x, y) = over_tile(&h);
        let mut all = Vec::new();
        h.update(&Input::Pointer { x, y, buttons: 0, visible: true }, 2000);
        h.update(&Input::Pointer { x, y, buttons: 1, visible: true }, 2020);
        all.extend(h.update(&Input::Pointer { x, y, buttons: 0, visible: false }, 2040));
        all.extend(h.update(&Input::Pointer { x, y, buttons: 0, visible: true }, 2060));
        assert_eq!(launches(&all), 0, "hiding between press and release cancels it");
        h.update(&Input::Pointer { x, y, buttons: 1, visible: true }, 2100);
        all.extend(h.update(&Input::Pointer { x: 5.0, y: 5.0, buttons: 0, visible: true }, 2140));
        assert_eq!(launches(&all), 0, "released somewhere else");
    }

    fn notes_of(h: &mut Home) -> Vec<Note> {
        h.take_notes()
    }

    #[test]
    fn a_button_held_on_a_tile_opens_its_options_and_neither_its_release_nor_a_key_release_after_it_opens_or_picks_anything() {
        let mut h = home();
        let (x, y) = over_tile(&h);
        let mut all = Vec::new();
        h.update(&Input::Pointer { x, y, buttons: 0, visible: true }, 3000);
        all.extend(h.update(&Input::Pointer { x, y, buttons: 1, visible: true }, 3020));
        assert_eq!(h.layer, Layer::None);
        all.extend(h.update(&Input::Tick, 3020 + h.hold_ms + 10));
        assert_eq!(h.layer, Layer::Menu, "the hold opened the options");
        all.extend(h.update(&Input::Pointer { x, y, buttons: 0, visible: true }, 3020 + h.hold_ms + 60));
        assert_eq!(h.layer, Layer::Menu, "the release did not pick a row");
        assert_eq!(h.menu_front(), "open");
        assert_eq!(launches(&all), 0, "{all:?}");
        // Back leaves it; a stray OK release after that is nothing
        press(&mut h, "back", 4000);
        all.extend(h.update(&Input::Key { name: "ok".into(), down: false, repeat: false }, 4100));
        assert_eq!((h.layer, launches(&all)), (Layer::None, 0));
    }

    #[test]
    fn a_held_ok_that_opens_the_options_launches_nothing_whether_the_hold_is_found_at_a_tick_or_at_the_release() {
        let mut h = home();
        press(&mut h, "2", 1500);
        h.close_all();
        let mut all = Vec::new();
        // no tick between the press and its release: the release finds the hold and is the hold's
        h.update(&Input::Key { name: "ok".into(), down: true, repeat: false }, 3000);
        all.extend(h.update(&Input::Key { name: "ok".into(), down: false, repeat: false }, 3000 + h.hold_ms + 20));
        assert_eq!(h.layer, Layer::Menu);
        assert_eq!((h.menu_front().as_str(), launches(&all)), ("open", 0), "{all:?}");
        // with the remote's repeats between, the same
        press(&mut h, "back", 3500);
        h.update(&Input::Key { name: "ok".into(), down: true, repeat: false }, 4000);
        h.update(&Input::Tick, 4000 + h.hold_ms + 5);
        all.extend(h.update(&Input::Key { name: "ok".into(), down: true, repeat: true }, 4800));
        all.extend(h.update(&Input::Key { name: "ok".into(), down: false, repeat: false }, 4900));
        assert_eq!((h.layer, h.menu_front().as_str(), launches(&all)), (Layer::Menu, "open", 0), "{all:?}");
    }

    #[test]
    fn an_app_that_opens_tells_the_launch_screen_its_name_its_icon_and_where_its_tile_is_grown_by_the_lift_when_the_tile_had_the_focus() {
        let mut h = home();
        to_the_dock_under_the_home_card(&mut h, 2000);
        assert_eq!(h.state()["focusLayer"], "dock");
        h.focus_dock_tile(1);
        assert_eq!(h.focus.current(), Some(Id(DOCK_ID + 1)));
        press(&mut h, "ok", 2400);
        let notes = notes_of(&mut h);
        let Some(Note::Launch { id, title, icon, tile: Some(tile) }) = notes.first() else { panic!("a launch: {notes:?}") };
        assert_eq!((id.as_str(), title.as_str(), icon.as_str()), ("netflix", "Netflix", "/netflix.png"));
        let card = h.dock_rect().unwrap();
        let (sx, sy) = h.dock.slot(1);
        let (cx, cy) = (card.x as f32 + sx as f32 + h.dock.tile as f32 / 2.0, card.y as f32 + sy as f32 + h.dock.tile as f32 / 2.0);
        let k = lumatv_tokens::Tokens::shipped().focus.tile_scale;
        assert!((tile.w - h.dock.tile as f32 * k).abs() < 0.01 && (tile.x + tile.w / 2.0 - cx).abs() < 0.01 && (tile.y + tile.h / 2.0 - cy).abs() < 0.01, "the lifted tile about its centre: {tile:?}");
        assert!((tile.radius - lumatv_tokens::Tokens::shipped().radius(lumatv_tokens::Radius::Tile) * k).abs() < 0.01);
        // the library's launch of the same app is not from a lifted tile, and an app that is not on the dock has no tile at all
        h.open_apps(&mut Vec::new());
        let mut out = Vec::new();
        h.launch("netflix", &json!({}), "Netflix", &mut out);
        let notes = notes_of(&mut h);
        assert!(matches!(&notes[0], Note::Launch { tile: Some(t), .. } if (t.w - h.dock.tile as f32).abs() < 0.01), "{notes:?}");
        h.launch("not.on.the.dock", &json!({}), "", &mut out);
        assert!(matches!(&notes_of(&mut h)[0], Note::Launch { title, tile: None, icon, .. } if title == "not.on.the.dock" && icon.is_empty()));
    }

    #[test]
    fn the_web_search_opens_the_browser_with_no_launch_screen() {
        let mut h = home();
        let mut out = Vec::new();
        h.start_app("com.webos.app.browser", &json!({"target": "https://x"}), "Browser", &mut out);
        assert!(notes_of(&mut h).is_empty());
        assert!(out.iter().any(|e| matches!(e, Effect::Luna { payload, .. } if payload["id"] == "com.webos.app.browser")));
    }

    fn with_quick_access(h: &mut Home, slots: Value) {
        h.theme["remote"] = json!({"quickAccess": {"on": true, "slots": slots}});
    }

    #[test]
    fn with_quick_access_on_a_digit_says_what_it_opens_and_the_owners_own_choice_comes_before_the_dock() {
        let mut h = home();
        press(&mut h, "3", 1500);
        assert!(!notes_of(&mut h).iter().any(|n| matches!(n, Note::Toast { .. })), "off: the number keys are what they were and say nothing");
        with_quick_access(&mut h, json!({}));
        press(&mut h, "3", 2000);
        let notes = notes_of(&mut h);
        assert!(matches!(&notes[..], [Note::Launch { id, .. }, Note::Toast { digit, title, line }] if id == "youtube" && digit == "3" && title == "YouTube" && line == "Opening."), "{notes:?}");
        with_quick_access(&mut h, json!({"3": "plex"}));
        let out = press(&mut h, "3", 2200);
        assert!(out.iter().any(|e| matches!(e, Effect::Luna { payload, .. } if payload["id"] == "plex")), "the owner's choice: not the dock's third tile");
        assert!(matches!(&notes_of(&mut h)[..], [Note::Launch { id, .. }, Note::Toast { title, .. }] if id == "plex" && title == "Plex"));
        // the Apps tile opens the library, which is no launch to speak of
        press(&mut h, "1", 2400);
        assert_eq!(h.layer, Layer::Apps);
        assert!(notes_of(&mut h).is_empty());
    }

    #[test]
    fn a_digit_with_nothing_behind_it_asks_with_the_apps_no_digit_opens_and_the_answer_is_kept_and_opens_the_app() {
        let mut h = home();
        h.theme["apps"] = json!({"dockHide": ["extra.a", "extra.b", "extra.c", "extra.d", "extra.e"], "hidden": ["extra.e"]});
        let mut lps = vec![json!({"id": APPS_TILE, "title": "Apps", "unmovable": true, "icon": "/a.png"})];
        for (id, t) in [("netflix", "Netflix"), ("youtube", "YouTube"), ("plex", "Plex"), ("extra.a", "A"), ("extra.b", "B"), ("extra.c", "C"), ("extra.d", "D"), ("extra.e", "E")] {
            lps.push(json!({"id": id, "title": t, "icon": format!("/{id}.png")}));
        }
        h.update(&Input::Luna { tag: LP_TAG, payload: json!({"launchPoints": lps}) }, 1100);
        with_quick_access(&mut h, json!({"7": "extra.a"}));
        press(&mut h, "9", 2000);
        let notes = notes_of(&mut h);
        let [Note::Ask { digit, picks }] = &notes[..] else { panic!("a question: {notes:?}") };
        assert_eq!(digit, "9");
        assert_eq!(picks.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["extra.b", "extra.c", "extra.d"], "not the one a digit opens already, not the hidden one, not the dock's");
        assert!(h.layer == Layer::None && h.dock.focused().is_some_and(|p| p.id != "extra.b"), "asking opened nothing");
        let mut out = Vec::new();
        h.extras_intent(Intent::Assign { digit: "9".into(), app: "extra.b".into() }, &mut out);
        assert_eq!(h.theme.pointer("/remote/quickAccess/slots/9"), Some(&json!("extra.b")));
        assert_eq!(h.theme.pointer("/remote/quickAccess/slots/7"), Some(&json!("extra.a")), "the others stay");
        assert!(out.iter().any(|e| matches!(e, Effect::Theme { patch, .. } if patch["remote"]["quickAccess"]["slots"]["9"] == "extra.b" && patch["remote"]["quickAccess"]["on"] == true)), "kept for the next start");
        assert!(out.iter().any(|e| matches!(e, Effect::Luna { payload, .. } if payload["id"] == "extra.b")), "and the app opens");
        assert!(matches!(&notes_of(&mut h)[..], [Note::Launch { .. }, Note::Toast { line, .. }] if line == "Assigned. Opening."));
        h.extras_intent(Intent::More("9".into()), &mut out);
        assert_eq!(h.take_requests(), vec![Request::SettingsPage("remote".into())]);
    }

    #[test]
    fn the_remote_key_opens_the_on_screen_remote_over_a_quiet_home_and_a_story_opens_the_frame_out_of_its_card() {
        let mut h = home();
        press(&mut h, "screenremote", 2000);
        assert_eq!(notes_of(&mut h), vec![Note::Remote]);
        h.open_apps(&mut Vec::new());
        press(&mut h, "screenremote", 2200);
        assert!(notes_of(&mut h).is_empty(), "not over the library");
        h.close_all();
        h.news = json!({"doc": {"items": [{"link": "https://news.example/a", "title": "A story", "src": "BBC", "pubMs": 1_000u64}]}});
        let card = h.cards().into_iter().find(|e| e.kind == "news").expect("the shipped layout has a news card");
        let mut out = Vec::new();
        h.now = 1_000 + 3 * 3_600_000;
        assert!(h.inner_key(&card.id, "ok", &mut out));
        let notes = notes_of(&mut h);
        let [Note::Frame { page, from, to }] = &notes[..] else { panic!("a frame: {notes:?}") };
        assert_eq!((page.url.as_str(), page.title.as_str(), page.source.as_str(), page.ago.as_str()), ("https://news.example/a", "A story", "BBC", "3 h ago"));
        assert_eq!(page.subtitle, "BBC \u{b7} 3 h ago");
        let r = h.rect(&card);
        assert_eq!(*from, [r.x as f32, r.y as f32, r.w as f32, r.h as f32]);
        assert_eq!((to[0], to[1], to[2], to[3]), (200.0, 150.0, 1520.0, 860.0), "centred under the status bar");
        assert!(!out.iter().any(|e| matches!(e, Effect::Luna { .. })), "the browser is not opened: the frame is");
    }

    #[test]
    fn the_hole_takes_the_picture_away_only_once_the_clip_plays_and_has_settled_and_the_picture_is_back_when_home_stops_wanting_it() {
        use crate::home::wallvideo::{MANIFEST_TAG, STATUS_TAG};
        let mut h = home();
        h.theme["wallpaperMotion"]["source"] = json!("video");
        let manifest: Value = serde_json::from_str(include_str!("../../../../payload/vplane/clips/wall.json")).unwrap();
        h.update(&Input::Topic { topic: "wall".into(), data: json!({"hole": true}) }, 1100);
        assert!(!h.wall_hole, "the compositor's hole alone is not the clip: Home's own picture stays until the player plays");
        let out = h.update(&Input::Tick, 1200);
        assert!(out.iter().any(|e| matches!(e, Effect::Read { tag: MANIFEST_TAG, .. })), "the clips' manifest is read");
        // Home is in front with the screen on and has the manifest: it wants the clip, and asks for the player's status; the player says idle, the start goes out
        let out = h.update(&Input::Fetched { tag: MANIFEST_TAG, status: 200, data: manifest }, 1210);
        assert!(out.iter().any(|e| matches!(e, Effect::Read { tag: STATUS_TAG, .. })), "{out:?}");
        let out = h.update(&Input::Fetched { tag: STATUS_TAG, status: 200, data: json!({"ts": 1215, "seq": 1, "role": "saver", "state": "idle"}) }, 1230);
        let start = out.iter().find_map(|e| match e {
            Effect::Write { path, text } if path == crate::home::wallvideo::REQ_FILE => serde_json::from_str::<Value>(text).ok(),
            _ => None,
        });
        let start = start.expect("a start request");
        assert_eq!((start["op"].as_str(), start["clip"].as_str()), (Some("start"), Some("wall-silk")));
        h.update(&Input::Tick, 1450);
        h.update(&Input::Fetched { tag: STATUS_TAG, status: 200, data: json!({"ts": 1440, "seq": start["seq"], "role": "wall", "state": "playing"}) }, 1460);
        assert!(!h.wall_hole, "playing, but the first picture has not settled");
        let out = h.update(&Input::Tick, 1470 + 250);
        assert!(h.wall_hole && out.contains(&Effect::Redraw), "settled with the hole under Home: Home's picture and scrim go");
        assert_eq!(h.state()["wallHole"], true);
        assert_eq!(h.state()["wall"]["state"], "playing");
        // the owner turns the switch off: the picture is back in the same update
        h.theme["wallpaperMotion"]["source"] = json!("gpu");
        let out = h.update(&Input::Tick, 2000);
        assert!(!h.wall_hole && out.contains(&Effect::Redraw));
    }

    #[test]
    fn a_search_answer_that_is_a_settings_page_asks_the_shell_for_that_page() {
        let mut h = home();
        press(&mut h, "search", 2000);
        assert!(h.take_pages_wanted(), "Search has opened and wants the pages the shell has");
        h.set_search_pages(vec![json!({"id": "network", "title": "Network", "icon": "wifi", "sub": "Settings \u{b7} Connected"}), json!({"id": "sound", "title": "Sound", "icon": "volume-2", "sub": "Settings"})]);
        h.update(&Input::Topic { topic: "keyboard.text".into(), data: json!({"text": "net"}) }, 2100);
        let answers = h.search.answers();
        assert_eq!(answers.iter().map(|a| (a.kind, a.id.as_str())).collect::<Vec<_>>(), vec![("app", "netflix"), ("page", "network"), ("web", "web")]);
        assert_eq!(answers[1].sub, "Settings \u{b7} Connected");
        for i in 0..3 { press(&mut h, "up", 2200 + i * 100); }
        assert!(h.search.answer_index().is_some());
        while h.search.answer_index() != Some(1) {
            let key = if h.search.answer_index().unwrap() > 1 { "left" } else { "right" };
            press(&mut h, key, 2600);
        }
        let out = press(&mut h, "ok", 2800);
        assert_eq!(h.take_requests(), vec![Request::SettingsPage("network".into())]);
        assert_eq!(h.layer, Layer::None, "the sheet is closed behind it");
        assert!(!out.iter().any(|e| matches!(e, Effect::Luna { .. })), "nothing is launched");
        // a page picked is not an app: the next Search starts from the pages the shell gave
        press(&mut h, "search", 3000);
        assert!(h.take_pages_wanted() && h.search.answers().is_empty());
    }

    fn gear(h: &mut Home) {
        let at = h.status_index("settings").expect("the gear");
        for i in 0..8 {
            if h.focus.current() == Some(Id(STATUS_ID + at as u32)) {
                break;
            }
            press(h, "right", 1500 + i * 100);
        }
        h.open_popover(at, &mut Vec::new());
    }

    #[test]
    fn wallpaper_popover_values_change_at_once_and_are_written_to_the_theme_when_it_closes() {
        let mut h = home();
        gear(&mut h);
        assert_eq!(h.layer, Layer::Popover);
        assert!(h.take_requests().is_empty());
        press(&mut h, "down", 2200);
        assert_eq!(h.state()["popover"]["row"], "amplitude");
        let out = press(&mut h, "right", 2300);
        assert_eq!(h.theme["wallpaperMotion"]["amplitude"], 5.0, "Home behind has it at once");
        assert!(out.contains(&Effect::Redraw));
        assert_eq!(h.state()["popover"]["values"][1], "5 px");
        press(&mut h, "right", 2400);
        press(&mut h, "up", 2500);
        press(&mut h, "ok", 2600);
        assert_eq!(h.theme["wallpaperMotion"]["enabled"], false, "OK on the toggle turns it");
        let out = press(&mut h, "back", 2700);
        assert_eq!(h.layer, Layer::None);
        assert_eq!(h.focus.current(), Some(Id(STATUS_ID + h.status_index("settings").unwrap() as u32)), "the gear has the focus again");
        let patch = out.iter().find_map(|e| match e {
            Effect::Theme { tag: POPOVER_TAG, patch } => Some(patch.clone()),
            _ => None,
        });
        assert_eq!(patch, Some(json!({"wallpaperMotion": {"amplitude": 6.0, "enabled": false}})), "what was changed, once, at the close");
        assert!(!press(&mut h, "down", 2900).iter().any(|e| matches!(e, Effect::Theme { tag: POPOVER_TAG, .. })));
    }

    #[test]
    fn tv_settings_opens_and_pointer_controls_and_closes_the_wallpaper_panel() {
        let mut h = home();
        gear(&mut h);
        for i in 0..12 {
            press(&mut h, "down", 2300 + i * 40);
        }
        let out = press(&mut h, "ok", 2900);
        assert!(!out.iter().any(|e| matches!(e, Effect::Luna { .. })), "TV settings never launches LG's app");
        assert!(h.take_requests().contains(&Request::Settings), "it opens LumaTV's Settings");
        assert!(notes_of(&mut h).is_empty(), "no launch screen for it");
        // the pointer: a click on a slider's row is a step up, on the toggle it turns, away from the panel it closes
        gear(&mut h);
        let rows = h.popover_lay.clone().unwrap().rows;
        let centre = |r: &ui::geometry::Frame| (r.x + r.w / 2.0, r.y + r.h / 2.0);
        let click = |h: &mut Home, (x, y): (f32, f32), at: u64| {
            h.update(&Input::Pointer { x, y, buttons: 0, visible: true }, at);
            h.update(&Input::Pointer { x, y, buttons: 1, visible: true }, at + 20);
            h.update(&Input::Pointer { x, y, buttons: 0, visible: true }, at + 40);
        };
        click(&mut h, centre(&rows[2].1), 3000);
        assert_eq!(h.theme["wallpaperMotion"]["speed"], 1.1, "Speed took a step up");
        click(&mut h, centre(&rows[0].1), 3100);
        assert_eq!(h.theme["wallpaperMotion"]["enabled"], false);
        assert_eq!(h.layer, Layer::Popover, "a row's click leaves it up");
        click(&mut h, (200.0, 900.0), 3200);
        assert_eq!(h.layer, Layer::None, "a click elsewhere puts it away");
    }
}

