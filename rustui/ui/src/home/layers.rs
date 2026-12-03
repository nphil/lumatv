//! The layers that open over Home, drawn: the library (`docs/mocks/12-all-apps`), the search sheet with its keyboard
//! (`09-search-keyboard`), the layout editor (`38-home-edit*`: the free cells, the selection ring, the bar, the add list, the question),
//! "Who's watching?" with the PIN pad, and a tile's options (`16-context-menu`). Each is made when its layer opens and dropped when it
//! closes; what moves between focusables flows on the shared engine (the cursor of a keyboard glides on the focus spring too).

use super::apps::{self, Apps};
use super::editor::{self, Editor, State, Target};
use super::grid;
use super::model::{DOCK_CARD, Home, Layer};
use super::picker;
use super::search;
use super::surface::{HIDDEN, HomeSurface, Lift, faded};
use crate::kit::picture::Picture;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use crate::kit::pane::glass_of;
use super::widgets::Words;
use crate::kit::button::{Button, Place, Spec, Tone};
use crate::kit::flow::Lifted;
use crate::kit::focus::Region;
use crate::kit::hint::{Action, Hint, HintRow, Key, RowAt};
use crate::kit::viewport::Reach;
use crate::kit::pane::PaneKind;
use crate::kit::picture::{self};
use crate::kit::text::{Text, role_style, width_of};
use crate::kit::{Engine, Id, Kit};
use compositor_protocol::{Backdrop, Ease, Fill, GroupPose, PoseBinding, PoseProperties, Props, Rgba, Shape};
use lumatv_tokens::{Radius, TypeRole};
use serde_json::Value;
use ui::components::{Align, Block, plate};
use ui::geometry::Frame;
use ui::group::{Group, GroupId};
use ui::motion::{Motion, MotionBounds, MotionToken, Settle, SpringToken, Units};
use ui::lucent::palette::PaletteRole;
use ui::scene::{GlassLayer, ImageLayer, ShapeLayer};
use ui::text::Weight;

const PAD_X: Region = Region(22);
const PAD_Y: Region = Region(23);

fn other(e: ui::error::UiError) -> std::io::Error {
    std::io::Error::other(format!("{e}"))
}

/// The page-hiding scrim: the mode's `scrimHide`.
fn scrim(kit: &Kit, z: i32) -> ShapeLayer {
    let c = kit.tokens.extra(kit.mode).scrim_hide;
    kit.ui.scene.shape(1920, 1080, z, plate::solid(c, 0.0), Props::at(0.0, 0.0))
}

/// A glass cursor that glides to the focused key of a pad on the focus spring: a group for x over a group for y.
struct Cursor {
    outer: Group,
    inner: Group,
    glass: GlassLayer,
    rx: Region,
    ry: Region,
    w: f32,
    h: f32,
    at: Option<(f32, f32)>,
}

impl Cursor {
    #[allow(clippy::too_many_arguments)]
    fn new(kit: &mut Kit, engine: &mut Engine, rx: Region, ry: Region, w: f32, h: f32, radius: f32, z: i32) -> std::io::Result<Self> {
        let outer = kit.ui.scene.group(None, GroupPose { x: 1920.0, ..GroupPose::IDENTITY }).map_err(other)?;
        let inner = kit.ui.scene.group(Some(outer.id()), GroupPose { y: 1080.0, ..GroupPose::IDENTITY }).map_err(other)?;
        let scene = kit.ui.scene.clone();
        let mut g = glass_of(kit, PaneKind::Control, h, true, false);
        g.corner_radius = radius;
        let glass = scene.adopting(&inner, || kit.ui.scene.glass(w as u32, h as u32, z, g, HIDDEN));
        engine.flow.scroller(&kit.ui.scene, rx, &outer, GroupPose { x: 1920.0, ..GroupPose::IDENTITY }, true, 1920.0).map_err(other)?;
        engine.flow.scroller(&kit.ui.scene, ry, &inner, GroupPose { y: 1080.0, ..GroupPose::IDENTITY }, false, 1080.0).map_err(other)?;
        Ok(Self { outer, inner, glass, rx, ry, w, h, at: None })
    }

    /// Glides to `frame`'s place (the cursor's size is the pad's key; a wider key stretches it by remaking the glass).
    fn go(&mut self, kit: &Kit, engine: &mut Engine, frame: Frame) {
        if (frame.w - self.w).abs() > 0.5 || (frame.h - self.h).abs() > 0.5 {
            let mut g = glass_of(kit, PaneKind::Control, frame.h, true, false);
            g.corner_radius = kit.tokens.radius(Radius::Control);
            self.glass.restyle(g);
            let _ = (&self.outer, &self.inner);
        }
        let first = self.at.is_none();
        self.at = Some((frame.x, frame.y));
        let _ = engine.flow.scroll_to(self.rx, 1920.0 - frame.x);
        let _ = engine.flow.scroll_to(self.ry, 1080.0 - frame.y);
        self.glass.set(Props::at(0.0, 0.0));
        if first {
            // the first place is taken at once: the springs start from where the pad is, not from the corner
            let _ = engine.flow.scroll_to(self.rx, 1920.0 - frame.x);
        }
    }
}

// ---- the library
struct Cell {
    id: Id,
    icon: Option<ImageLayer>,
    name: Text,
    app: String,
}

pub struct AppsSurface {
    scrim: ShapeLayer,
    bar: GlassLayer,
    bar_text: Block,
    rail: GlassLayer,
    rail_rows: Words,
    rail_mark: ShapeLayer,
    rail_focus: ShapeLayer,
    /// The store row's glyph in the accent, made again when its row moves or the accent, text size or the row's frame changes.
    store_mark: Option<(ImageLayer, (f32, f32, Rgba, u32))>,
    page: GlassLayer,
    heading: Words,
    search: Button,
    /// The window the cells show in (clipped, still) and the group that scrolls them under it: a clip on the scrolled group would move with the cells.
    _viewport: Group,
    grid: Group,
    cells: Vec<Cell>,
    empty: Text,
    key: String,
    scroll: f32,
    z: i32,
}

impl AppsSurface {
    pub fn new(kit: &mut Kit, engine: &mut Engine, home: &Home, z: i32) -> std::io::Result<Self> {
        let scrim = scrim(kit, z);
        let bar_f = Frame::new(64.0, 56.0, 1792.0, 56.0);
        let bar = kit.ui.scene.glass(1792, 56, z + 1, glass_of(kit, PaneKind::Pill, 56.0, false, false), Props::at(bar_f.x, bar_f.y));
        let ink = kit.ui.look.ink();
        let ink2 = kit.ui.look.ink2();
        let t = super::clock::civil(home.now);
        let (time, ampm) = t.time_words(home.theme.pointer("/clock/twelveHour").and_then(Value::as_bool) != Some(false));
        let bar_lines = vec![
            (Frame::new(kit.space(5) + 36.0, 0.0, 400.0, 56.0), role_style(kit, TypeRole::Body, Some(Weight::SemiBold), ink, Align::Left), "Apps".to_owned()),
            (Frame::new(1792.0 - 300.0 - kit.space(6), 0.0, 300.0, 56.0), role_style(kit, TypeRole::Label, None, ink2, Align::Right), format!("{time} {ampm}").trim().to_owned()),
        ];
        let bar_text = Block::new(&mut kit.ui, bar_f, z + 2, bar_lines)?;
        let rail_f = apps::RAIL_FRAME;
        let rail = kit.ui.scene.glass(rail_f.w as u32, rail_f.h as u32, z + 1, glass_of(kit, PaneKind::Card, rail_f.h, false, false), Props::at(rail_f.x, rail_f.y));
        // the rows hold a title and a detail line at the text size; a row that cannot hold both at 200 % keeps the title alone
        let mut rows = Vec::new();
        let (lh, ch) = (kit.line(TypeRole::Label), kit.line(TypeRole::Caption));
        let row_h = home.apps.rail_frame(0, false).h;
        let two = lh + ch + 8.0 <= row_h;
        let rail_list = home.apps.rail();
        let pinned = rail_list.last().is_some_and(|s| s.id == "hidden");
        let regular = rail_list.len() - usize::from(pinned);
        for i in 0..12 {
            let hidden = pinned && i == 11;
            let f = home.apps.rail_frame(home.apps.rail_first + i, hidden);
            let top = if two { ((row_h - lh - ch) / 2.0).round() } else { ((row_h - lh) / 2.0).round() };
            let shown = hidden || i < regular.min(home.apps.rail_slots());
            let y = if shown { f.y - rail_f.y + top } else { 0.0 };
            rows.push((Frame::new(f.x - rail_f.x + 24.0, y, f.w - 48.0, lh), role_style(kit, TypeRole::Label, Some(Weight::SemiBold), ink, Align::Left), String::new()));
            rows.push((Frame::new(f.x - rail_f.x + 24.0, y + lh, f.w - 48.0, if two { ch } else { 0.0 }), role_style(kit, TypeRole::Caption, None, ink2, Align::Left), String::new()));
        }
        let mut rail_rows = Words::new(kit, rail_f, z + 3, rows)?;
        rail_rows.set_props(Props::at(rail_f.x, rail_f.y));
        let rail_mark = kit.ui.scene.shape(5, (row_h - 44.0).max(12.0) as u32, z + 3, plate::solid(kit.ui.look.accent(), 3.0), HIDDEN);
        let rail_focus = kit.ui.scene.shape((rail_f.w - 32.0) as u32, row_h as u32, z + 2, plate::solid(faded(ink, kit.tokens.states.focus_wash[0]), kit.tokens.radius(Radius::Row)), HIDDEN);
        let page_f = apps::PAGE_FRAME;
        let page = kit.ui.scene.glass(page_f.w as u32, page_f.h as u32, z + 1, glass_of(kit, PaneKind::Card, page_f.h, false, false), Props::at(page_f.x, page_f.y));
        let head_h = 56.0 * kit.text_scale.max(1.0);
        let title_w = (420.0 * kit.text_scale.max(1.0)).round();
        let sf = home.apps.search_frame();
        let sub_w = (sf.x - 24.0 - (page_f.x + 40.0 + title_w + 10.0)).max(0.0);
        let heading_lines = vec![
            (Frame::new(0.0, 0.0, title_w, head_h), role_style(kit, TypeRole::Title, None, ink, Align::Left), String::new()),
            (Frame::new(title_w + 10.0, 0.0, sub_w, head_h), role_style(kit, TypeRole::Caption, None, ink2, Align::Left), String::new()),
        ];
        let heading_frame = Frame::new(page_f.x + 40.0, page_f.y + 28.0, title_w + 10.0 + sub_w, head_h);
        let mut heading = Words::new(kit, heading_frame, z + 2, heading_lines)?;
        heading.set_props(Props::at(heading_frame.x, heading_frame.y));
        let mut search = Button::new(kit, engine, Place { id: Id(apps::SEARCH_ID), frame: sf, region: apps::TOP, scope: super::model::SCOPE_APPS, z: z + 3 }, Spec::new("Search apps", Tone::Plain).with_icon("search"))?;
        search.show(kit, true);
        let grid_y = home.apps.grid_y();
        let window = Frame::new(apps::GRID_X, grid_y, page_f.w - 80.0, page_f.h - (grid_y - page_f.y) - 70.0);
        let reach = Reach::of(kit.tokens.focus.tile_scale, 0.0, (apps::CELL_W, apps::CELL_H));
        let viewport = kit.ui.scene.group(None, GroupPose { clip: Some(reach.clip(window)), ..GroupPose::IDENTITY }).map_err(other)?;
        let grid = kit.ui.scene.group(Some(viewport.id()), GroupPose::IDENTITY).map_err(other)?;
        engine.flow.scroller(&kit.ui.scene, apps::CELLS, &grid, GroupPose::IDENTITY, false, 6000.0).map_err(other)?;
        let mut empty = Text::line_at(kit, page_f.x, page_f.y + page_f.h / 2.0, page_f.w, z + 3, role_style(kit, TypeRole::Label, None, ink2, Align::Centre), "Nothing here")?;
        empty.set_props(HIDDEN);
        Ok(Self { scrim, bar, bar_text, rail, rail_rows, rail_mark, rail_focus, store_mark: None, page, heading, search, _viewport: viewport, grid, cells: Vec::new(), empty, key: String::new(), scroll: 0.0, z })
    }

    fn build_cells(&mut self, kit: &mut Kit, engine: &mut Engine, home: &Home, icons: &LibraryIcons) -> std::io::Result<()> {
        let key = format!("{}|{}", home.apps.section, home.apps.list().iter().map(|a| a.id.as_str()).collect::<Vec<_>>().join(","));
        if key == self.key {
            return Ok(());
        }
        self.key = key;
        for c in self.cells.drain(..) {
            engine.flow.drop_lift(c.id);
        }
        let ink = kit.ui.look.ink();
        let room = kit.room();
        let most = room.layers.saturating_sub(24).min(room.groups.saturating_sub(4) * 3) / 3;
        let list: Vec<_> = home.apps.list().into_iter().cloned().collect();
        for (i, a) in list.iter().enumerate().take(most.min(apps::MAX_CELLS as usize)) {
            let id = Id(apps::CELL_ID + i as u32);
            let f = Frame::new(apps::GRID_X + (i % apps::COLS) as f32 * apps::COL_PITCH, home.apps.grid_y() + (i / apps::COLS) as f32 * apps::ROW_PITCH, apps::CELL_W, apps::CELL_H);
            let rest = GroupPose { x: f.x, y: f.y, pivot_x: f.w / 2.0, pivot_y: f.h / 2.0, ..GroupPose::IDENTITY };
            let group = kit.ui.scene.group(Some(self.grid.id()), rest).map_err(other)?;
            let scene = kit.ui.scene.clone();
            let z = self.z;
            let (icon, name) = scene.adopting(&group, || -> std::io::Result<_> {
                let mut icon = match icons.get(&a.icon, kit.tokens.radius(Radius::Tile)) {
                    Some(pic) => {
                        let mut layer = kit.ui.scene.image(pic.width, pic.height, z + 3, Props::at(0.0, 0.0))?;
                        pic.paint(&mut layer);
                        layer.damage(None);
                        Some(layer)
                    }
                    None => None,
                };
                if let Some(ic) = &mut icon {
                    let side = ic.width() as f32;
                    ic.set(Props { opacity: if a.hidden { 0.5 } else { 1.0 }, ..Props::at(((f.w - side) / 2.0).round(), 14.0 + (152.0 - side) / 2.0) });
                }
                let style = role_style(kit, TypeRole::Label, Some(Weight::SemiBold), ink, Align::Centre);
                let title = ui::components::text::ellipsise(&mut kit.ui.fonts, &a.title, style.ty, f.w - 24.0);
                let line = kit.line(TypeRole::Label);
                let mut name = Text::new(kit, Frame::new(12.0, 14.0 + 152.0 + 12.0, f.w - 24.0, line), z + 3, style, &title)?;
                name.set_props(Props::at(12.0, 14.0 + 152.0 + 12.0));
                Ok((icon, name))
            })?;
            // A picture tile: focus is the zoom of the cell and nothing around it (no plate, no glow).
            engine.flow.lift(id, Lifted { group, rest, scale: kit.tokens.focus.tile_scale, rise: 0.0, lit: None });
            self.cells.push(Cell { id, icon, name, app: a.id.clone() });
        }
        self.empty.set_props(if list.is_empty() { Props::at(apps::PAGE_FRAME.x, apps::PAGE_FRAME.y + apps::PAGE_FRAME.h / 2.0 - 20.0) } else { HIDDEN });
        Ok(())
    }

    pub fn update(&mut self, kit: &mut Kit, engine: &mut Engine, home: &Home, icons: &LibraryIcons, _now_ns: u64) -> std::io::Result<()> {
        self.build_cells(kit, engine, home, icons)?;
        let ink = kit.ui.look.ink();
        let ink2 = kit.ui.look.ink2();
        let rail = home.apps.rail();
        let mut changes: Vec<(usize, String, Rgba)> = Vec::new();
        for i in 0..12 {
            let section = if i == 11 { rail.last().filter(|s| s.id == "hidden") } else if i < home.apps.rail_slots() { rail.get(home.apps.rail_first + i).filter(|s| s.id != "hidden") } else { None };
            match section {
                Some(s) => {
                    let w = apps::RAIL_FRAME.w - 80.0;
                    let title_style = role_style(kit, TypeRole::Label, Some(Weight::SemiBold), ink, Align::Left);
                    let sub_style = role_style(kit, TypeRole::Caption, None, ink2, Align::Left);
                    // the store row keeps room for its glyph
                    let w = if s.id == apps::STORE { w - 48.0 * kit.text_scale.max(1.0) } else { w };
                    let title = ui::components::text::ellipsise(&mut kit.ui.fonts, &s.title, title_style.ty, w);
                    let sub = ui::components::text::ellipsise(&mut kit.ui.fonts, &s.sub, sub_style.ty, w);
                    changes.push((2 * i, title, ink));
                    changes.push((2 * i + 1, sub, ink2));
                }
                None => {
                    changes.push((2 * i, String::new(), ink));
                    changes.push((2 * i + 1, String::new(), ink2));
                }
            }
        }
        let refs: Vec<(usize, &str, Rgba)> = changes.iter().map(|(i, s, c)| (*i, s.as_str(), *c)).collect();
        self.rail_rows.set_many(kit, &refs);
        let h = home.apps.heading();
        let sub = if kit.text_scale > 1.5 { String::new() } else { Apps::sub_of(&h.id).to_owned() };
        self.heading.set_many(kit, &[(0, &h.title, ink), (1, &sub, ink2)]);
        let rf = home.apps.rail_frame(home.apps.rail_index, rail.get(home.apps.rail_index).is_some_and(|s| s.id == "hidden"));
        self.rail_mark.set(Props::at(rf.x - 6.0, rf.y + 22.0 * kit.text_scale.max(1.0)));
        let on_rail = !home.apps.in_grid && !home.apps.search_focused && home.layer == Layer::Apps;
        self.rail_focus.set(if on_rail { Props::at(rf.x, rf.y) } else { HIDDEN });
        self.update_store_mark(kit, home, &rail);
        let scroll = home.apps.scroll_row as f32 * apps::ROW_PITCH;
        if scroll != self.scroll {
            self.scroll = scroll;
            let _ = engine.flow.scroll_to(apps::CELLS, scroll);
        }
        for c in &self.cells {
            let _ = (&c.name, &c.icon, &c.app);
        }
        self.search.set_hover(kit, home.focus.hovered() == Some(Id(apps::SEARCH_ID)));
        let _ = (&self.scrim, &self.bar, &self.bar_text, &self.rail, &self.page);
        Ok(())
    }

    /// The store row's glyph, at the row's right edge, in the accent; gone while the row is scrolled out of the rail.
    fn update_store_mark(&mut self, kit: &mut Kit, home: &Home, rail: &[apps::Section]) {
        let slot = rail.iter().position(|s| s.id == apps::STORE).filter(|i| home.apps.rail_visible(*i));
        let Some(i) = slot else {
            self.store_mark = None;
            return;
        };
        let f = home.apps.rail_frame(i, false);
        let ink = kit.ui.look.accent();
        let key = (f.x, f.y, ink, kit.text_scale.to_bits());
        if self.store_mark.as_ref().is_some_and(|(_, k)| *k == key) {
            return;
        }
        let side = crate::kit::vector_icon::GRID as f32 * crate::kit::vector_icon::multiple(kit.text_scale) as f32;
        let centre = (f.x + f.w - 24.0 - side / 2.0, f.y + f.h / 2.0);
        self.store_mark = crate::kit::icon::crisp_layer(kit, "store", ink, self.z + 4, centre).ok().flatten().map(|l| (l, key));
    }

    pub fn lint(&self, kit: &mut Kit, lint: &mut crate::kit::lint::Lint) {
        let paint = kit.ui.look.colour(PaletteRole::Sheet);
        let p = lint.panel("apps.rail", apps::RAIL_FRAME, paint, true);
        self.rail_rows.lint(kit, lint, "apps.rail", (0.0, 0.0), Some(p));
        let p = lint.panel("apps.page", apps::PAGE_FRAME, paint, true);
        self.heading.lint(kit, lint, "apps.heading", (0.0, 0.0), Some(p));
    }

    pub fn destroy(self, engine: &mut Engine) {
        for c in self.cells {
            engine.flow.drop_lift(c.id);
        }
        self.search.destroy(engine);
    }
}

/// The side of a library cell's icon, and its inset when the picture does not fill its canvas.
const ICON_SIDE: u32 = 152;
const ICON_INSET: u32 = 20;

/// A launch point's icon for a library cell: the tile rule (edge to edge when the picture fills its canvas, inset otherwise).
fn library_icon(path: &str, radius: f32) -> Option<Picture> {
    let pic = picture::load_icon(path, None)?;
    let mut sum = 0u64;
    let mut n = 0u64;
    for y in 0..pic.height {
        for x in 0..pic.width {
            if x == 0 || y == 0 || x + 1 == pic.width || y + 1 == pic.height {
                sum += pic.rgba[((y * pic.width + x) * 4 + 3) as usize] as u64;
                n += 1;
            }
        }
    }
    let full = n > 0 && sum as f32 / n as f32 / 255.0 >= 0.9;
    let s = if full { ICON_SIDE } else { ICON_SIDE - 2 * ICON_INSET };
    let mut fitted = pic.fitted_sharp(s, s);
    if full {
        fitted.round_corners(radius);
    }
    Some(fitted)
}

enum Icon {
    Making,
    Made(Option<Arc<Picture>>),
}

type Icons = Arc<Mutex<HashMap<String, Icon>>>;

/// The library's icons, made on a background thread as soon as the launch points are known. Made as the library opened, the set's 25
/// icons (72 to 666 px, each decoded, resampled and sharpened) held its first frame for 128 ms.
#[derive(Default)]
pub struct LibraryIcons {
    radius: u32,
    asked: Vec<String>,
    icons: Icons,
}

impl LibraryIcons {
    /// Has the icons of `apps` not made yet made on a background thread; the ones no longer listed are let go.
    pub fn prepare(&mut self, apps: &[apps::App], radius: f32) {
        let same = radius.to_bits() == self.radius && self.asked.len() == apps.len() && self.asked.iter().zip(apps).all(|(p, a)| *p == a.icon);
        if same {
            return;
        }
        if radius.to_bits() != self.radius {
            // a thread still making icons at the old radius fills the map let go here
            self.icons = Icons::default();
            self.radius = radius.to_bits();
        }
        self.asked = apps.iter().map(|a| a.icon.clone()).collect();
        let mut todo = Vec::new();
        {
            let mut icons = self.icons.lock().unwrap_or_else(PoisonError::into_inner);
            icons.retain(|p, _| self.asked.contains(p));
            for p in &self.asked {
                if !icons.contains_key(p) {
                    icons.insert(p.clone(), Icon::Making);
                    todo.push(p.clone());
                }
            }
        }
        if todo.is_empty() {
            return;
        }
        let icons = self.icons.clone();
        let _ = std::thread::Builder::new().name("library-icons".into()).spawn(move || {
            crate::host::priority::background();
            for path in todo {
                let pic = library_icon(&path, radius).map(Arc::new);
                // an icon let go, or made by the library meanwhile, stays as it is
                if let Some(slot @ Icon::Making) = icons.lock().unwrap_or_else(PoisonError::into_inner).get_mut(&path) {
                    *slot = Icon::Made(pic);
                }
            }
        });
    }

    /// The icon of `path` at `radius`, made here when the background thread has not come to it yet.
    fn get(&self, path: &str, radius: f32) -> Option<Arc<Picture>> {
        let ours = radius.to_bits() == self.radius;
        if ours && let Some(Icon::Made(pic)) = self.icons.lock().unwrap_or_else(PoisonError::into_inner).get(path) {
            return pic.clone();
        }
        let pic = library_icon(path, radius).map(Arc::new);
        if ours {
            self.icons.lock().unwrap_or_else(PoisonError::into_inner).insert(path.to_owned(), Icon::Made(pic.clone()));
        }
        pic
    }
}

// ---- search
struct SearchAnswerArt {
    plate: ShapeLayer,
    words: Block,
    title: String,
    sub: String,
    state: Option<bool>,
}

pub struct SearchSurface {
    keyboard: crate::panels::ime_surface::ImeSurface,
    _field: ShapeLayer,
    _field_icon: Option<ImageLayer>,
    _hints: Vec<crate::kit::hint::HintRow>,
    typed: Text,
    caret: ShapeLayer,
    selection: ShapeLayer,
    answers: Vec<SearchAnswerArt>,
    _entry_note: Text,
    revision: Option<u64>,
    caret_x: f32,
    style: ui::components::Style,
    at: Frame,
}

impl SearchSurface {
    pub fn new(kit: &mut Kit, engine: &mut Engine, home: &Home, z: i32) -> std::io::Result<Self> {
        use crate::kit::focus::Scope;
                use crate::panels::life::Phase;
        let mut keyboard = crate::panels::ime_surface::ImeSurface::for_owner(z, Scope(212), Region(2800), 0x2800_0000, Id(0x2800_FF00));
        keyboard.header_height = search::header_height(&kit.tokens, kit.text_scale);
        keyboard.apply(kit, engine, &home.search.view().keyboard, Phase::Open, 0)?;
        let (ink, ink2) = (kit.ui.look.ink(), kit.ui.look.ink2());
        let ff = home.search.field_frame();
        let field = kit.ui.scene.shape(ff.w as u32, ff.h as u32, z + 2, Shape { corner_radius: kit.tokens.radius(Radius::Tile), fill: Fill::Solid(faded(ink, 0.06)), border_width: 1.0, border: kit.ui.look.colour(PaletteRole::Edge) }, Props::at(ff.x, ff.y));
        let icon_size = (32.0 * kit.text_scale).round() as u32;
        let field_icon = crate::kit::icon::layer(kit, if home.search.entry { "keyboard" } else { "search" }, icon_size, ink2, z + 3, Props::at(ff.x + kit.space(5), ff.y + (ff.h - icon_size as f32) / 2.0))?;
        let mut hint_specs = vec![Hint::key(Key::Back, Action::Close)];
        if home.voice_ready && !home.search.entry { hint_specs.push(Hint { keys: vec![(Key::Mic, true)], action: None, label: None }); }
        let hint_width = crate::panels::ui::hints_width(kit, &hint_specs, TypeRole::Label, kit.space(5));
        let mut hints = Vec::new();
        let mut hint_x = ff.x + ff.w - kit.space(5) - hint_width;
        for spec in hint_specs {
            let row = HintRow::new(kit, &spec, TypeRole::Label, RowAt { x: hint_x, y: ff.y, h: ff.h, z: z + 3 }, ink2)?;
            hint_x += row.width() + kit.space(5); hints.push(row);
        }
        let style = role_style(kit, TypeRole::Title, None, ink, Align::Left);
        let at = Frame::new(ff.x + icon_size as f32 + 2.0 * kit.space(5), ff.y + ((ff.h - kit.line(TypeRole::Title)) / 2.0).round(), ff.w - icon_size as f32 - 4.0 * kit.space(5) - hint_width, kit.line(TypeRole::Title));
        let typed = Text::new(kit, at, z + 5, style, "")?;
        let selection = plate::shape(&kit.ui, Frame::new(0.0, 0.0, at.w, at.h), z + 4, plate::solid(faded(kit.ui.look.accent(), 0.24), 0.0));
        selection.set(HIDDEN);
        let caret = kit.ui.scene.shape(3, at.h as u32, z + 6, plate::solid(kit.ui.look.accent(), 1.5), HIDDEN);
        let mut answers = Vec::new();
        for i in 0..4 {
            let af = home.search.answer_frame(i);
            let inset = kit.space(5);
            let top = ((af.h - kit.line(TypeRole::Label) - kit.line(TypeRole::Caption)) / 2.0).round();
            let plate = kit.ui.scene.shape(af.w as u32, af.h as u32, z + 2, Shape { corner_radius: kit.tokens.radius(Radius::Row), fill: Fill::Solid(faded(ink, 0.05)), border_width: 1.0, border: Rgba(0, 0, 0, 0) }, HIDDEN);
            let lines = vec![
                (Frame::new(inset, top, af.w - 2.0 * inset, kit.line(TypeRole::Label)), role_style(kit, TypeRole::Label, Some(Weight::SemiBold), ink, Align::Left), String::new()),
                (Frame::new(inset, top + kit.line(TypeRole::Label), af.w - 2.0 * inset, kit.line(TypeRole::Caption)), role_style(kit, TypeRole::Caption, None, ink2, Align::Left), String::new()),
            ];
            let mut words = Block::new(&mut kit.ui, af, z + 3, lines)?;
            words.set_props(HIDDEN);
            answers.push(SearchAnswerArt { plate, words, title: String::new(), sub: String::new(), state: None });
        }
        let nf = home.search.answer_frame(0);
        let prompt = Text::line_at(kit, nf.x + kit.space(5), nf.y + nf.h / 2.0, ff.w - 2.0 * kit.space(5), z + 3, role_style(kit, TypeRole::Label, Some(Weight::SemiBold), ink, Align::Left), if home.search.entry { home.search.view().prompt } else { "" })?;
        Ok(Self { keyboard, _field: field, _field_icon: field_icon, _hints: hints, typed, caret, selection, answers, _entry_note: prompt, revision: None, caret_x: 0.0, style, at })
    }

    pub fn update(&mut self, kit: &mut Kit, engine: &mut Engine, home: &Home, now: u64) -> std::io::Result<()> {
        let s = &home.search;
        let v = s.view();
        self.keyboard.focus_visible = s.answer_index().is_none();
        self.keyboard.apply(kit, engine, &v.keyboard, crate::panels::life::Phase::Open, now * 1_000_000)?;
        if self.revision != Some(v.revision) {
            let (shown, start, end, caret_x) = crate::panels::entry_surface::excerpt(kit, self.style, v.shown, v.cursor, self.at.w);
            self.typed.set(kit, &shown);
            self.caret_x = caret_x;
            if let Some((lo, hi)) = v.selection.filter(|(lo, hi)| *hi > start && *lo < end) {
                let prefix = if start > 0 { width_of(kit, self.style, "…") } else { 0.0 };
                let left = width_of(kit, self.style, &v.shown[start..lo.max(start).min(end)]) + prefix;
                let right = width_of(kit, self.style, &v.shown[start..hi.min(end).max(start)]) + prefix;
                self.selection.set(Props { clip: Some(compositor_protocol::Rect { x: self.at.x + left, y: self.at.y, w: right - left, h: self.at.h }), ..Props::at(self.at.x + left, self.at.y) });
            } else { self.selection.set(HIDDEN); }
            self.revision = Some(v.revision);
        }
        self.caret.set(if s.caret_on(now) { Props::at(self.at.x + self.caret_x + 2.0, self.at.y) } else { HIDDEN });
        let (ink, ink2) = (kit.ui.look.ink(), kit.ui.look.ink2());
        for (i, art) in self.answers.iter_mut().enumerate() {
            if let Some(a) = s.answers().get(i) {
                let f = s.answer_frame(i);
                let focused = s.answer_index() == Some(i);
                if art.title != a.title || art.sub != a.sub {
                    art.title.clone_from(&a.title); art.sub.clone_from(&a.sub);
                    let room = f.w - 2.0 * kit.space(5);
                    let title_ty = ui::text::Type { weight: Weight::SemiBold, ..kit.ty(TypeRole::Label) };
                    let sub_ty = kit.ty(TypeRole::Caption);
                    let title = ui::components::ellipsise(&mut kit.ui.fonts, &a.title, title_ty, room);
                    let sub = ui::components::ellipsise(&mut kit.ui.fonts, &a.sub, sub_ty, room);
                    art.words.set_many(&mut kit.ui, &[(0, &title, ink), (1, &sub, ink2)]);
                }
                if art.state != Some(focused) {
                    art.plate.set(Props::at(f.x, f.y));
                    art.plate.reshape(Shape { corner_radius: kit.tokens.radius(Radius::Row), fill: Fill::Solid(faded(ink, if focused { 0.12 } else { 0.05 })), border_width: 1.0, border: if focused { kit.ui.look.colour(PaletteRole::EdgeRaised) } else { Rgba(0, 0, 0, 0) } });
                    art.words.set_props(Props::at(f.x, f.y));
                    art.state = Some(focused);
                }
            } else if art.state.take().is_some() {
                art.plate.set(HIDDEN); art.words.set_props(HIDDEN);
            }
        }
        Ok(())
    }

    pub fn destroy(mut self, engine: &mut Engine) { self.keyboard.drop_all(engine); }
}

// ---- the layout editor
/// How far the widgets shake while editing starts and how far a refused step nudges the chosen one, in px.
const WIGGLE_PX: f32 = 3.0;
const BUMP_PX: f32 = 6.0;
/// The spring's natural period of each: a wiggle is quick, a bump springs out and back.
const WIGGLE_RESPONSE_MS: f32 = 70.0;
const BUMP_RESPONSE_MS: f32 = 60.0;
const BUMP_BACK_MS: f32 = 110.0;
/// How long the cue takes to arrive and to leave.
const CUE_FADE_MS: u32 = 220;
/// The longest side a grip has (lit), and how much smaller a grip that is not lit is drawn.
const GRIP_LONG: f32 = 120.0;
const GRIP_THICK: f32 = 14.0;
const GRIP_REST: f32 = 0.7;
/// The round handle of a corner, drawn inside the editor's `HANDLE` box.
const CORNER_DOT: f32 = 34.0;

/// A card the shared track moves: which group, where its box is (the track moves it from there), and along what by how much.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Drive {
    id: Id,
    group: GroupId,
    frame: Frame,
    dir: (f32, f32),
    amp: f32,
}

impl Drive {
    fn rest(&self) -> GroupPose {
        GroupPose { x: self.frame.x, y: self.frame.y, pivot_x: self.frame.w / 2.0, pivot_y: self.frame.h / 2.0, ..GroupPose::IDENTITY }
    }
}

/// The pencil and "Editing Home", on a glass pill that fades in on a key after idle and out again.
struct Cue {
    _group: Group,
    fade: Motion,
    on: bool,
    gone_at: u64,
    _glass: GlassLayer,
    _pencil: Option<ImageLayer>,
    _words: Text,
}

/// How far under the editor's layers the page's own are drawn: a pop-up's scrim (40 above the sheet depth, the editor's 60) covers the "+" tile
/// and the chosen bar's pill with the page, so they step back with it and return when the pop-up goes.
const PAGE_BELOW: i32 = 30;

/// The grid of Home's cells behind the widgets while editing, so a widget can be lined up: one faint layer (ink at a few percent) that fades in as
/// editing begins and out as it ends, then is dropped. Never bright: it is the only thing on Home that stays while the owner decides.
pub struct CellGrid {
    _group: Group,
    fade: Motion,
    art: ImageLayer,
    cells: Vec<Frame>,
    on: bool,
    gone_at: u64,
}

/// The ink a cell is painted in, out of 255.
const CELL_ALPHA: u8 = 16;
const CELL_FADE_MS: u32 = 300;

impl CellGrid {
    pub fn new(kit: &mut Kit, z: i32) -> std::io::Result<Self> {
        let group = kit.ui.scene.group(None, GroupPose { opacity: 0.0, ..GroupPose::IDENTITY }).map_err(other)?;
        let fade = kit.ui.scene.motion(0.0, MotionBounds::range(0.0, 1.0, Units::Progress)).map_err(other)?;
        group.bind(&fade, PoseBinding { values: [0.0, 1.0], from: GroupPose { opacity: 0.0, ..GroupPose::IDENTITY }, to: GroupPose::IDENTITY, properties: PoseProperties::OPACITY }).map_err(other)?;
        let scene = kit.ui.scene.clone();
        let art = scene.adopting(&group, || super::widgets::art(kit, Frame::new(0.0, 0.0, 1920.0, 1080.0), z))?;
        art.set(Props::at(0.0, 0.0));
        Ok(Self { _group: group, fade, art, cells: Vec::new(), on: false, gone_at: 0 })
    }

    /// Fades toward `on` and paints the cells of `home`'s layout when they changed; false once it has faded out and may be dropped.
    pub fn update(&mut self, kit: &Kit, home: &Home, on: bool, now: u64) -> bool {
        if on != self.on {
            self.on = on;
            self.gone_at = if on { 0 } else { now + 2 * u64::from(CELL_FADE_MS) };
            let ms = if kit.ui.look.reduced_motion { 120 } else { CELL_FADE_MS };
            let _ = self.fade.settle(Some(if on { 1.0 } else { 0.0 }), None, Settle::Timed(MotionToken { duration_ms: ms, ease: Ease::Out }));
        }
        if on {
            self.paint(kit, home);
        }
        on || now < self.gone_at
    }

    fn paint(&mut self, kit: &Kit, home: &Home) {
        let (cols, _) = grid::grid(&home.layout);
        let rows = grid::row_count(&home.layout);
        let mut cells = Vec::with_capacity((cols * rows) as usize);
        for row in 0..rows {
            for col in 0..cols {
                let probe = grid::Entry { id: String::new(), kind: String::new(), col, row, span: 1, rows: 1, hidden: false, title: None };
                cells.push(frame_of(home.rect(&probe)));
            }
        }
        if cells == self.cells {
            return;
        }
        let ink = kit.ui.look.ink();
        let radius = kit.tokens.radius(Radius::Control).min(18.0);
        self.art.clear();
        let mut canvas = super::widgets::Canvas { px: self.art.pixels_mut(), w: 1920, h: 1080 };
        for f in &cells {
            canvas.rounded(*f, radius, Rgba(ink.0, ink.1, ink.2, CELL_ALPHA));
        }
        self.art.damage(None);
        self.cells = cells;
    }
}

/// The "+" tile at the first free spot.
struct PlusTile {
    key: (grid::Place, (i32, i32), bool),
    glass: GlassLayer,
    glyph: Option<ImageLayer>,
    label: Option<Text>,
}

/// The four side grips and four corner handles of a widget being resized.
struct Grips {
    sides: [ShapeLayer; 4],
    corners: [ShapeLayer; 4],
    goal: Option<grid::Place>,
    lit: Option<usize>,
    drawn: Option<(Frame, Option<usize>, bool)>,
}

/// The chip of keys that opens while a widget is being moved or resized.
struct Chip {
    state: State,
    _glass: GlassLayer,
    _rows: Vec<HintRow>,
}

/// The layout editor's layer: the cue of editing, the "+" tile, the lifted widget, the grips and the chip of keys. The widgets themselves are
/// Home's (it draws the editor's layout); the editor's state is `editor::Editor`. What moves is one spring track the compositor runs, aimed at the
/// other side every step, so no frame is drawn between steps.
pub struct EditorSurface {
    z: i32,
    track: Motion,
    drives: Vec<Drive>,
    /// What the track is aimed at (what kind of aim, and which step or bump), so one aim is sent once.
    aimed: Option<(u8, u64)>,
    lifted: Option<(Id, GroupId)>,
    dipped: bool,
    cue: Option<Cue>,
    plus: Option<PlusTile>,
    bar: Option<GlassLayer>,
    grips: Option<Grips>,
    chip: Option<Chip>,
}

/// The side whose edge moved from `old` to `new`: 0 top, 1 bottom, 2 left, 3 right.
fn moved_side(old: grid::Place, new: grid::Place) -> Option<usize> {
    if new.col != old.col {
        Some(2)
    } else if new.span != old.span {
        Some(3)
    } else if new.row != old.row {
        Some(0)
    } else if new.rows != old.rows {
        Some(1)
    } else {
        None
    }
}

fn at_once() -> Settle {
    Settle::Timed(MotionToken { duration_ms: 0, ease: Ease::Linear })
}

fn glyph_layer(kit: &mut Kit, name: &'static str, side: u32, ink: Rgba, z: i32, at: Props) -> std::io::Result<Option<ImageLayer>> {
    let Some(pixels) = kit.glyphs.get(name, side, ink).map(<[u8]>::to_vec) else { return Ok(None) };
    let mut layer = kit.ui.scene.image(side, side, z, at)?;
    layer.pixels_mut().copy_from_slice(&pixels);
    layer.damage(None);
    Ok(Some(layer))
}

fn frame_of(r: grid::Rect) -> Frame {
    Frame::new(r.x as f32, r.y as f32, r.w as f32, r.h as f32)
}

impl EditorSurface {
    pub fn new(kit: &mut Kit, _engine: &mut Engine, _home: &Home, z: i32) -> std::io::Result<Self> {
        let track = kit.ui.scene.motion(0.0, MotionBounds::range(-1.0, 1.0, Units::Progress)).map_err(other)?;
        Ok(Self { z, track, drives: Vec::new(), aimed: None, lifted: None, dipped: false, cue: None, plus: None, bar: None, grips: None, chip: None })
    }

    pub fn update(&mut self, kit: &mut Kit, engine: &mut Engine, home: &Home, now: u64) -> std::io::Result<()> {
        let Some(ed) = home.editor.as_ref() else { return Ok(()) };
        let now_ns = ui::scene::monotonic_ns();
        self.cards(kit, engine, home, ed, now, now_ns);
        self.cue(kit, home, ed, now)?;
        self.plus(kit, home, ed)?;
        self.bar(kit, home, ed)?;
        self.grips(kit, home, ed)?;
        self.chip(kit, home, ed)
    }

    fn aim(&mut self, key: (u8, u64), target: f32, response_ms: f32) {
        if self.aimed != Some(key) {
            self.aimed = Some(key);
            let _ = self.track.settle(Some(target), None, Settle::CriticalSpring(SpringToken { response_ms }));
        }
    }

    fn release(engine: &Engine, d: &Drive) {
        if let Some(g) = engine.flow.group(d.id).filter(|g| g.id() == d.group) {
            g.unbind(PoseProperties::TRANSLATION);
            g.set_pose(d.rest());
        }
    }

    /// The widgets: they shake as editing starts, the chosen one nudges where a step was refused, and it stands lifted on Home's own lift
    /// (the glass rises and lights, which is what marks it) except while it is resized and dips when a step is refused.
    fn cards(&mut self, kit: &Kit, engine: &mut Engine, home: &Home, ed: &Editor, now: u64, now_ns: u64) {
        let reduced = kit.ui.look.reduced_motion;
        let resizing = ed.state() == State::Resizing;
        let selected = match ed.target() {
            Target::Widget(id) => Some(id.as_str()),
            Target::StatusBar | Target::Plus => None,
        };
        let bump = ed.bump().filter(|b| now < b.until);
        let wiggle = ed.wiggling() && !reduced;
        let mut want: Vec<Drive> = Vec::new();
        let mut lift = None;
        for (n, e) in grid::entries(ed.layout()).into_iter().filter(|e| !e.hidden).enumerate() {
            let id = if e.is_dock() { Id(DOCK_CARD) } else if let Some(id) = home.widget_id(&e.id) { id } else { continue };
            let Some(group) = engine.flow.group(id).map(Group::id) else { continue };
            let chosen = selected == Some(e.id.as_str());
            if chosen && !wiggle && !resizing {
                lift = Some((id, group));
                continue;
            }
            let (dir, amp) = if wiggle {
                // the dock holds about half of Home's layers: shaking it would put every wiggle frame over the 80-layer budget
                if e.is_dock() {
                    continue;
                }
                let s = if n % 2 == 0 { 1.0 } else { -1.0 };
                ((s, -0.5 * s), WIGGLE_PX)
            } else if chosen && let Some(b) = bump && !reduced {
                ((b.dir.0 as f32, b.dir.1 as f32), BUMP_PX)
            } else {
                continue;
            };
            // a card the lift is still bringing back is not ours until it rests
            if !engine.flow.resting(id, now_ns) {
                continue;
            }
            // the card hangs under a holder at its centre, so its own pose is measured from there
            let r = home.rect(&e);
            want.push(Drive { id, group, frame: Frame::new(-r.w as f32 / 2.0, -r.h as f32 / 2.0, r.w as f32, r.h as f32), dir, amp });
        }
        let nudged = self.drives.iter().any(|d| d.amp == BUMP_PX);
        if nudged && !want.iter().any(|d| d.amp == BUMP_PX) && self.track.value_at(now_ns).abs() > 0.05 {
            // the nudge springs back before the track is rebound: a new binding would put the card at once where the nudge has it
            self.aim((2, 0), 0.0, BUMP_BACK_MS);
        } else {
            if want != self.drives {
                for d in &self.drives {
                    if !want.contains(d) {
                        Self::release(engine, d);
                    }
                }
                if !want.is_empty() {
                    let _ = self.track.settle(Some(0.0), Some(0.0), at_once());
                    self.aimed = None;
                }
                for d in &want {
                    if !self.drives.contains(d)
                        && let Some(g) = engine.flow.group(d.id)
                    {
                        let at = |s: f32| GroupPose { x: d.rest().x + d.dir.0 * d.amp * s, y: d.rest().y + d.dir.1 * d.amp * s, ..d.rest() };
                        let _ = g.bind(&self.track, PoseBinding { values: [-1.0, 1.0], from: at(-1.0), to: at(1.0), properties: PoseProperties::TRANSLATION });
                    }
                }
                self.drives = want;
            }
            if let Some(b) = bump.filter(|_| self.drives.iter().any(|d| d.amp == BUMP_PX)) {
                self.aim((0, b.until), 1.0, BUMP_RESPONSE_MS);
            } else if self.drives.iter().any(|d| d.amp == WIGGLE_PX) {
                let step = now / editor::WIGGLE_STEP_MS;
                self.aim((1, step), if step % 2 == 0 { 1.0 } else { -1.0 }, WIGGLE_RESPONSE_MS);
            }
        }
        match (lift, self.lifted) {
            (Some((id, group)), Some((held, was))) if id == held => {
                if group != was {
                    // the card was drawn again at its new box: its lift starts over, lifted
                    let _ = engine.flow.snap(id, !self.dipped, now_ns);
                    self.lifted = Some((id, group));
                }
            }
            (Some((id, group)), prev) => {
                if let Some((held, _)) = prev {
                    let _ = engine.flow.go(Some(held), None, now_ns);
                }
                let _ = engine.flow.go(None, Some(id), now_ns);
                self.lifted = Some((id, group));
                self.dipped = false;
            }
            (None, Some((held, _))) => {
                let _ = engine.flow.go(Some(held), None, now_ns);
                self.lifted = None;
                self.dipped = false;
            }
            (None, None) => {}
        }
        if let Some((id, _)) = self.lifted {
            let down = bump.is_some();
            if down != self.dipped {
                self.dipped = down;
                let _ = if down { engine.flow.go(Some(id), None, now_ns) } else { engine.flow.go(None, Some(id), now_ns) };
            }
        }
    }

    /// The pencil and "Editing Home": made when a key brings them, kept while they fade out, then dropped (no layers while nothing is cued).
    fn cue(&mut self, kit: &mut Kit, home: &Home, ed: &Editor, now: u64) -> std::io::Result<()> {
        let on = ed.cue();
        if on && self.cue.is_none() {
            let row = home.status_row();
            let ink2 = kit.ui.look.ink2();
            let style = role_style(kit, TypeRole::Label, Some(Weight::SemiBold), ink2, Align::Left);
            let side = crate::kit::hint::glyph_side(kit, TypeRole::Label);
            let pad = kit.space(5);
            let words_w = width_of(kit, style, "Editing Home");
            let w = (pad + side as f32 + kit.space(3) + words_w + pad).round();
            let h = row.h;
            let group = kit.ui.scene.group(None, GroupPose { opacity: 0.0, ..GroupPose::IDENTITY }).map_err(other)?;
            let fade = kit.ui.scene.motion(0.0, MotionBounds::range(0.0, 1.0, Units::Progress)).map_err(other)?;
            group.bind(&fade, PoseBinding { values: [0.0, 1.0], from: GroupPose { opacity: 0.0, ..GroupPose::IDENTITY }, to: GroupPose::IDENTITY, properties: PoseProperties::OPACITY }).map_err(other)?;
            let scene = kit.ui.scene.clone();
            let z = self.z + 2;
            let (glass, pencil, words) = scene.adopting(&group, || -> std::io::Result<_> {
                let glass = kit.ui.scene.glass(w as u32, h as u32, z, glass_of(kit, PaneKind::Pill, h, false, false), Props::at(row.x, row.y));
                let pencil = glyph_layer(kit, "edit", side, ink2, z + 1, Props::at((row.x + pad).round(), (row.y + (h - side as f32) / 2.0).round()))?;
                let words = Text::line_at(kit, (row.x + pad + side as f32 + kit.space(3)).round(), row.y + h / 2.0, words_w, z + 1, style, "Editing Home")?;
                Ok((glass, pencil, words))
            })?;
            self.cue = Some(Cue { _group: group, fade, on: false, gone_at: 0, _glass: glass, _pencil: pencil, _words: words });
        }
        let Some(cue) = &mut self.cue else { return Ok(()) };
        if on != cue.on {
            cue.on = on;
            cue.gone_at = if on { 0 } else { now + 2 * CUE_FADE_MS as u64 };
            let ms = if kit.ui.look.reduced_motion { 120 } else { CUE_FADE_MS };
            let _ = cue.fade.settle(Some(if on { 1.0 } else { 0.0 }), None, Settle::Timed(MotionToken { duration_ms: ms, ease: Ease::Out }));
        } else if !on && now >= cue.gone_at {
            self.cue = None;
        }
        Ok(())
    }

    /// The "+" tile: a quiet glass tile at the first free spot (a big one with its words on an empty Home).
    fn plus(&mut self, kit: &mut Kit, home: &Home, ed: &Editor) -> std::io::Result<()> {
        let Some(place) = ed.plus_place() else {
            self.plus = None;
            return Ok(());
        };
        let probe = grid::Entry { id: String::new(), kind: String::new(), col: place.col, row: place.row, span: place.span, rows: place.rows, hidden: false, title: None };
        let r = frame_of(home.rect(&probe));
        // chosen, it is raised lit glass at full strength, as a chosen control is
        let chosen = *ed.target() == Target::Plus;
        let key = (place, (r.w as i32, r.h as i32), chosen);
        if self.plus.as_ref().is_none_or(|p| p.key != key) {
            let ink2 = kit.ui.look.ink2();
            let big = place.span >= 6;
            let g = glass_of(kit, PaneKind::Card, r.h, chosen, false);
            let glass = kit.ui.scene.glass(r.w as u32, r.h as u32, self.z - PAGE_BELOW + 1, g, Props { opacity: if chosen { 1.0 } else { 0.55 }, ..Props::at(r.x, r.y) });
            let (cx, cy) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
            let style = role_style(kit, TypeRole::Label, Some(Weight::SemiBold), ink2, Align::Centre);
            let line = kit.line(TypeRole::Label);
            let lift = if big { line / 2.0 + kit.space(2) } else { 0.0 };
            let glyph = crate::kit::icon::crisp_layer(kit, "plus", ink2, self.z - PAGE_BELOW + 2, (cx, cy - lift))?;
            let label = if big { Some(Text::line_at(kit, r.x, cy + lift + line / 2.0, r.w, self.z - PAGE_BELOW + 2, style, "Add widget")?) } else { None };
            self.plus = Some(PlusTile { key, glass, glyph, label });
        }
        if let Some(p) = &self.plus {
            p.glass.set(Props { opacity: if chosen { 1.0 } else { 0.55 }, ..Props::at(r.x, r.y) });
            let _ = (&p.glyph, &p.label);
        }
        Ok(())
    }

    /// The status bar chosen: a lit pill over it, as a lifted control is (the bar has no group of its own the surface may move).
    fn bar(&mut self, kit: &mut Kit, home: &Home, ed: &Editor) -> std::io::Result<()> {
        if !matches!(ed.target(), Target::StatusBar) {
            self.bar = None;
            return Ok(());
        }
        let f = home.status_pill();
        if self.bar.is_none() {
            let g = glass_of(kit, PaneKind::Pill, f.h, true, false);
            self.bar = Some(kit.ui.scene.glass(f.w as u32, f.h as u32, self.z - PAGE_BELOW, g, Props { opacity: 0.35, ..Props::at(f.x, f.y) }));
        }
        if let Some(b) = &self.bar {
            b.set(Props { opacity: 0.35, ..Props::at(f.x, f.y) });
        }
        Ok(())
    }

    /// The grips of the sides of the widget being resized (the side that last grew or shrank is lit) and, with a pointer, its corner handles.
    fn grips(&mut self, kit: &mut Kit, home: &Home, ed: &Editor) -> std::io::Result<()> {
        let Some(entry) = ed.entry().filter(|_| ed.state() == State::Resizing) else {
            self.grips = None;
            return Ok(());
        };
        let ink = kit.ui.look.ink();
        let edge = kit.ui.look.colour(PaletteRole::EdgeRaised);
        if self.grips.is_none() {
            let make = |kit: &mut Kit, w: f32, h: f32, radius: f32, z: i32| kit.ui.scene.shape(w as u32, h as u32, z, plate::solid(faded(ink, 0.22), radius), HIDDEN);
            let (zt, zc) = (self.z + 3, self.z + 4);
            let sides = [make(kit, GRIP_LONG, GRIP_THICK, GRIP_THICK / 2.0, zt), make(kit, GRIP_LONG, GRIP_THICK, GRIP_THICK / 2.0, zt), make(kit, GRIP_THICK, GRIP_LONG, GRIP_THICK / 2.0, zt), make(kit, GRIP_THICK, GRIP_LONG, GRIP_THICK / 2.0, zt)];
            let corners = [(); 4].map(|()| make(kit, CORNER_DOT, CORNER_DOT, CORNER_DOT / 2.0, zc));
            self.grips = Some(Grips { sides, corners, goal: ed.goal(), lit: None, drawn: None });
        }
        let Some(g) = &mut self.grips else { return Ok(()) };
        if let (Some(old), Some(new)) = (g.goal, ed.goal())
            && let Some(side) = moved_side(old, new)
        {
            g.lit = Some(side);
        }
        g.goal = ed.goal();
        let r = frame_of(home.rect(&entry));
        let pointer = home.cursor_visible;
        if g.drawn != Some((r, g.lit, pointer)) {
            g.drawn = Some((r, g.lit, pointer));
            let centres = [(r.x + r.w / 2.0, r.y), (r.x + r.w / 2.0, r.y + r.h), (r.x, r.y + r.h / 2.0), (r.x + r.w, r.y + r.h / 2.0)];
            for (i, ((cx, cy), shape)) in centres.into_iter().zip(&g.sides).enumerate() {
                let lit = g.lit == Some(i);
                let (w, h) = if i < 2 { (GRIP_LONG, GRIP_THICK) } else { (GRIP_THICK, GRIP_LONG) };
                let room = if i < 2 { r.w } else { r.h } * 0.6;
                let k = (room / GRIP_LONG).min(1.0) * if lit { 1.0 } else { GRIP_REST };
                let fill = faded(ink, if lit { 0.55 } else { 0.22 });
                shape.reshape(Shape { corner_radius: GRIP_THICK / 2.0, fill: Fill::Solid(fill), border_width: 1.0, border: if lit { edge } else { faded(ink, 0.28) } });
                shape.set(Props { scale: k, ..Props::at(cx - w / 2.0, cy - h / 2.0) });
            }
            for (&(sx, sy), dot) in editor::CORNERS.iter().zip(&g.corners) {
                let (x, y) = (r.x + if sx > 0 { r.w } else { 0.0 }, r.y + if sy > 0 { r.h } else { 0.0 });
                dot.reshape(Shape { corner_radius: CORNER_DOT / 2.0, fill: Fill::Solid(faded(ink, 0.42)), border_width: 1.0, border: edge });
                dot.set(if pointer { Props::at(x - CORNER_DOT / 2.0, y - CORNER_DOT / 2.0) } else { HIDDEN });
            }
        }
        Ok(())
    }

    /// The keys that matter while a widget is held, on a glass pill in the bottom margin: the arrows, OK keeps, Back undoes.
    fn chip(&mut self, kit: &mut Kit, home: &Home, ed: &Editor) -> std::io::Result<()> {
        let state = ed.state();
        if !matches!(state, State::Moving | State::Resizing) {
            self.chip = None;
            return Ok(());
        }
        if self.chip.as_ref().is_some_and(|c| c.state == state) {
            return Ok(());
        }
        let ink2 = kit.ui.look.ink2();
        let role = TypeRole::Caption;
        let arrows = [Key::Up, Key::Down, Key::Left, Key::Right].map(|k| (k, false)).to_vec();
        let move_hint = if state == State::Moving { Hint { keys: arrows, action: Some(Action::Move), label: None } } else { Hint { keys: arrows, action: None, label: Some("Resize".into()) } };
        let hints = [move_hint, Hint::labelled(Key::Ok, "Keep"), Hint::labelled(Key::Back, "Undo")];
        let (gap, pad) = (kit.space(4), kit.space(4));
        let widths: Vec<f32> = hints.iter().map(|h| HintRow::width_of(kit, h, role)).collect();
        let h = (kit.line(role) + 2.0 * kit.space(2)).max(crate::kit::hint::glyph_side(kit, role) as f32 + 2.0 * kit.space(2)).round();
        let w = (widths.iter().sum::<f32>() + gap * (hints.len() as f32 - 1.0) + 2.0 * pad).round();
        let (sx, sy) = home.safe();
        let (x, y) = ((1920.0 - sx - w).round(), (1080.0 - sy / 2.0 - h / 2.0).round());
        let glass = kit.ui.scene.glass(w as u32, h as u32, self.z + 5, glass_of(kit, PaneKind::Pill, h, false, false), Props::at(x, y));
        let mut pen = x + pad;
        let mut rows = Vec::new();
        for (hint, width) in hints.iter().zip(&widths) {
            rows.push(HintRow::new(kit, hint, role, RowAt { x: pen, y, h, z: self.z + 6 }, ink2)?);
            pen += width + gap;
        }
        self.chip = Some(Chip { state, _glass: glass, _rows: rows });
        Ok(())
    }

    pub fn destroy(mut self, engine: &mut Engine) {
        let now_ns = ui::scene::monotonic_ns();
        for d in std::mem::take(&mut self.drives) {
            Self::release(engine, &d);
        }
        if let Some((id, _)) = self.lifted.take() {
            let _ = engine.flow.go(Some(id), None, now_ns);
        }
    }
}

// ---- "Who's watching?"
struct ProfileTile {
    id: Id,
    lift: Lift,
    avatar: ImageLayer,
    name: Text,
    tick: Option<ImageLayer>,
}

pub struct PickerSurface {
    blur: GlassLayer,
    title: Text,
    tiles: Vec<ProfileTile>,
    dots: Vec<ShapeLayer>,
    dashboards: Option<Button>,
    pad_art: ImageLayer,
    pad_caps: Block,
    pad_cursor: Cursor,
    words: Text,
    pin_key: String,
    z: i32,
    /// What the page grows out of (the profile chip, where Home's status bar has it when the page opens) and the group that does the growing.
    origin: [f32; 4],
    root: Option<crate::panels::ui::Root>,
}

impl PickerSurface {
    /// Who's watching grows out of the profile chip and fills the screen.
    pub fn new(kit: &mut Kit, engine: &mut Engine, home: &Home, z: i32) -> std::io::Result<Self> {
        let origin = home.chip_frame();
        let mut root = crate::panels::ui::Root::new(kit, crate::panels::ui::Arrive::Grow { from: origin, to: [0.0, 0.0, 1920.0, 1080.0] }, false)?;
        let scene = kit.ui.scene.clone();
        let mut me = scene.adopting_view(&root.group, || Self::build(kit, engine, home, z))?;
        root.show_with(engine.flow.spec.settle());
        me.origin = origin;
        me.root = Some(root);
        Ok(me)
    }

    /// The rectangle the page grows out of.
    pub fn origin(&self) -> [f32; 4] {
        self.origin
    }

    fn build(kit: &mut Kit, engine: &mut Engine, home: &Home, z: i32) -> std::io::Result<Self> {
        let p = &home.picker;
        let ink = kit.ui.look.ink();
        let ink2 = kit.ui.look.ink2();
        // the page under a blur: a full-screen glass over the wallpaper (the cards step aside)
        let mut g = glass_of(kit, PaneKind::Sheet, 1080.0, false, false);
        g.corner_radius = 0.0;
        g.backdrop = Backdrop::Cached { radius: kit.tokens.blur * 1.5 };
        g.shadows = [None, None];
        let blur = kit.ui.scene.glass(1920, 1080, z, g, Props::at(0.0, 0.0));
        let mut title = Text::new(kit, Frame::new(0.0, 240.0, 1920.0, kit.line(TypeRole::Display)), z + 2, role_style(kit, TypeRole::Display, None, ink, Align::Centre), "Who\u{2019}s watching?")?;
        title.set_props(Props::at(0.0, 240.0));
        let mut tiles = Vec::new();
        for (i, pr) in p.profiles.iter().enumerate() {
            let id = Id(picker::TILE_ID + i as u32);
            let f = p.tile_frame(i);
            let lift = Lift::new(kit, engine, id, f, z + 3, PaneKind::Card, kit.tokens.focus.tile_scale, 0.0, false)?;
            let profile = serde_json::json!({"color": pr.color, "initial": pr.initial, "avatarFile": pr.avatar_file});
            let scene = kit.ui.scene.clone();
            let (avatar, name, tick) = lift
                .adopting(engine, &scene, || -> std::io::Result<_> {
                    let side = (f.w - 24.0) as u32;
                    let mut av = kit.ui.scene.image(side, side, z + 5, Props::at(12.0, 12.0))?;
                    HomeSurface::paint_avatar(kit, &mut av, &profile, side, side as f32 / 5.0);
                    let style = role_style(kit, TypeRole::Label, Some(Weight::SemiBold), if pr.active { ink } else { ink2 }, Align::Centre);
                    let mut name = Text::new(kit, Frame::new(-40.0, f.h + 16.0, f.w + 80.0, kit.line(TypeRole::Label)), z + 5, style, &pr.name)?;
                    name.set_props(Props::at(-40.0, f.h + 16.0));
                    // the current person's tick: an accent disc with the check in the accent's ink, over the tile's corner
                    let tick = if pr.active {
                        let mut disc = kit.ui.scene.image(44, 44, z + 6, Props::at(f.w - 40.0, -4.0))?;
                        {
                            let mut canvas = super::widgets::Canvas { px: disc.pixels_mut(), w: 44, h: 44 };
                            canvas.disc(22.0, 22.0, 22.0, kit.ui.look.accent());
                            if let Some(px) = kit.icons.draw("check", 26, kit.ui.look.accent_ink()) {
                                canvas.picture(&picture::Picture { width: 26, height: 26, rgba: px }, 9, 9, 26, 26);
                            }
                        }
                        disc.damage(None);
                        Some(disc)
                    } else {
                        None
                    };
                    Ok((av, name, tick))
                })
                .ok_or_else(|| std::io::Error::other("the tile's group"))??;
            tiles.push(ProfileTile { id, lift, avatar, name, tick });
        }
        let dashboards = if p.dashboards {
            let mut button = Button::new(kit, engine, Place { id: picker::DASHBOARDS_ID, frame: p.dashboards_frame(), region: picker::TILES, scope: super::model::SCOPE_PICKER, z: z + 4 }, Spec::new("Dashboards", Tone::Plain).with_icon("layout-grid"))?;
            button.show(kit, true);
            Some(button)
        } else { None };
        let mut dots = Vec::new();
        for i in 0..4 {
            let x = 960.0 - 2.0 * 44.0 + i as f32 * 44.0 - 12.0;
            dots.push(kit.ui.scene.shape(24, 24, z + 4, plate::ring(ink2, 12.0, 3.0), Props { ..HIDDEN }).tap(|_| ()));
            let _ = x;
        }
        let pf = Frame::new(p.pad_frame(0).x, p.pad_frame(0).y, 3.0 * picker::PAD_KEY + 2.0 * picker::PAD_GAP, 4.0 * picker::PAD_KEY + 3.0 * picker::PAD_GAP);
        let mut pad_art = kit.ui.scene.image(pf.w as u32, pf.h as u32, z + 3, HIDDEN)?;
        {
            let erase = kit.icons.draw("delete", 32, ink).map(|rgba| picture::Picture { width: 32, height: 32, rgba });
            let (w, h) = (pad_art.width(), pad_art.height());
            let mut canvas = super::widgets::Canvas { px: pad_art.pixels_mut(), w, h };
            let glass = kit.ui.look.colour(PaletteRole::Glass);
            for (i, k) in picker::PAD_KEYS.iter().enumerate() {
                if k.is_empty() {
                    continue;
                }
                let f = p.pad_frame(i);
                canvas.rounded(Frame::new(f.x - pf.x, f.y - pf.y, f.w, f.h), kit.tokens.radius(Radius::Control), glass);
                if *k == "\u{232b}"
                    && let Some(e) = &erase
                {
                    canvas.picture(e, (f.x - pf.x + (f.w - 32.0) / 2.0).round() as i32, (f.y - pf.y + (f.h - 32.0) / 2.0).round() as i32, 32, 32);
                }
            }
        }
        pad_art.damage(None);
        let style = role_style(kit, TypeRole::Title, None, ink, Align::Centre);
        let cap = |k: &str| if k == "\u{232b}" { String::new() } else { k.to_owned() };
        let mut pad_caps = Block::new(&mut kit.ui, pf, z + 6, picker::PAD_KEYS.iter().enumerate().map(|(i, k)| { let f = p.pad_frame(i); (Frame::new(f.x - pf.x, f.y - pf.y, f.w, f.h), style, cap(k)) }).collect())?;
        pad_caps.set_props(HIDDEN);
        let pad_cursor = Cursor::new(kit, engine, PAD_X, PAD_Y, picker::PAD_KEY, picker::PAD_KEY, kit.tokens.radius(Radius::Control), z + 5)?;
        pad_cursor.glass.set(HIDDEN);
        let mut words = Text::new(kit, Frame::new(0.0, 940.0, 1920.0, kit.line(TypeRole::Label)), z + 2, role_style(kit, TypeRole::Label, None, ink2, Align::Centre), "")?;
        words.set_props(HIDDEN);
        Ok(Self { blur, title, tiles, dashboards, dots, pad_art, pad_caps, pad_cursor, words, pin_key: String::new(), z, origin: [0.0; 4], root: None })
    }

    pub fn update(&mut self, kit: &mut Kit, engine: &mut Engine, home: &Home, now: u64) -> std::io::Result<()> {
        let p = &home.picker;
        let asking = p.pin.is_some();
        if let Some(button) = &mut self.dashboards {
            let shown = p.dashboards && !asking;
            if shown && !button.is_shown() { button.show(kit, true); }
            if !shown && button.is_shown() { button.hide(kit, true); }
            button.set_hover(kit, shown && home.focus.hovered() == Some(button.id));
        }
        for t in &self.tiles {
            t.lift.pose(engine, if asking { 0.0 } else { 1.0 }, !asking);
        }
        self.title.set(kit, if asking { "Enter the PIN" } else { "Who\u{2019}s watching?" });
        let pf = p.pad_frame(0);
        let pad_at = Props::at(pf.x, pf.y);
        self.pad_art.set(if asking { pad_at } else { HIDDEN });
        self.pad_caps.set_props(if asking { pad_at } else { HIDDEN });
        let ink2 = kit.ui.look.ink2();
        let accent = kit.ui.look.accent();
        let key = p.pin.as_ref().map(|pin| format!("{}:{}:{}", pin.digits.len(), pin.shake_until > 0, pin.locked_until > now)).unwrap_or_default();
        if key != self.pin_key {
            self.pin_key = key.clone();
            let n = p.pin.as_ref().map_or(0, |pin| pin.digits.len());
            let shake = p.pin.as_ref().is_some_and(|pin| pin.shake_until > now);
            for (i, d) in self.dots.iter_mut().enumerate() {
                let x = 960.0 - 2.0 * 44.0 + i as f32 * 44.0 - 12.0 + if shake { if i % 2 == 0 { 6.0 } else { -6.0 } } else { 0.0 };
                if asking {
                    d.reshape(if i < n { plate::solid(accent, 12.0) } else { plate::ring(ink2, 12.0, 3.0) });
                    d.set(Props::at(x, 400.0));
                } else {
                    d.set(HIDDEN);
                }
            }
        }
        let words = p.pin_words(now);
        self.words.set(kit, &words);
        self.words.set_props(if asking { Props::at(0.0, 940.0) } else { HIDDEN });
        if let Some(pin) = &p.pin {
            self.pad_cursor.glass.set(Props::at(0.0, 0.0));
            self.pad_cursor.go(kit, engine, p.pad_frame(pin.pad_index));
        } else {
            self.pad_cursor.glass.set(HIDDEN);
        }
        let _ = (&self.blur, self.z);
        for t in &self.tiles {
            let _ = (&t.avatar, &t.name, &t.tick, t.id);
        }
        Ok(())
    }

    /// The picker's words for the lint: the title and the names (over the blur, which the lint takes as the sheet).
    pub fn lint(&self, kit: &mut Kit, lint: &mut crate::kit::lint::Lint, home: &Home) {
        let paint = kit.ui.look.colour(PaletteRole::Sheet);
        let p = lint.panel("picker", Frame::new(0.0, 0.0, 1920.0, 1080.0), paint, false);
        let ink = kit.ui.look.ink();
        let tf = self.title.frame();
        lint.word(kit, "picker.title", self.title.text(), tf, role_style(kit, TypeRole::Display, None, ink, Align::Centre), Some(p));
        for (i, t) in self.tiles.iter().enumerate() {
            let f = home.picker.tile_frame(i);
            let nf = t.name.frame();
            let style = role_style(kit, TypeRole::Label, Some(Weight::SemiBold), ink, Align::Centre);
            lint.word(kit, &format!("picker.name.{i}"), t.name.text(), Frame::new(f.x + nf.x, f.y + nf.y, nf.w, nf.h), style, Some(p));
        }
    }

    pub fn destroy(self, engine: &mut Engine) {
        if let Some(button) = self.dashboards { button.destroy(engine); }
        for t in self.tiles {
            engine.flow.drop_lift(t.id);
        }
    }
}

trait Tap: Sized {
    fn tap(self, f: impl FnOnce(&Self)) -> Self {
        f(&self);
        self
    }
}
impl<T> Tap for T {}

// ---- the question after Uninstall
/// The question (`docs/mocks/06-confirm-dialog`, `panels/Confirm.qml`): the page behind is hidden by an opaque scrim and a solid card 760 wide holds
/// the app's icon, "Uninstall <name>?", what happens and the answers, Keep it (the safe one, in focus first) and Uninstall (danger). It is Home's own, so it
/// stands whether or not the shell's confirm kind is on. The model decides which answer is in front; the answers' frames go back to it.
pub struct ConfirmSurface {
    _scrim: ShapeLayer,
    _card: ShapeLayer,
    _icon: Option<ImageLayer>,
    _title: crate::panels::ui::Words,
    _body: crate::panels::ui::Words,
    buttons: Vec<Button>,
    /// The answers' frames on the screen.
    pub frames: Vec<Frame>,
    /// The card, for the tests.
    pub card: Frame,
    pub reported: bool,
}

impl ConfirmSurface {
    pub fn new(kit: &mut Kit, engine: &mut Engine, home: &Home, z: i32) -> std::io::Result<Self> {
        use crate::panels::ui::{WordLine, Words as Lines};
        const CARD_W: f32 = 760.0;
        const ICON: f32 = 56.0;
        let c = home.confirm.as_ref().ok_or_else(|| std::io::Error::other("no question"))?;
        let (s4, s6) = (kit.space(4), kit.space(6));
        let (ink, ink2) = (kit.ui.look.ink(), kit.ui.look.ink2());
        let title_text = format!("Uninstall {}?", c.title);
        let title_style = role_style(kit, TypeRole::Title, Some(Weight::SemiBold), ink, Align::Left);
        let body_style = role_style(kit, TypeRole::Body, None, ink2, Align::Left);
        let inner = CARD_W - 2.0 * s6;
        let title_w = inner - ICON - s4;
        let title = crate::kit::wrap::lines(kit, title_style, &title_text, title_w, 3);
        let head_h = ICON.max(title.len() as f32 * kit.line(TypeRole::Title));
        let body = crate::kit::wrap::lines(kit, body_style, super::model::CONFIRM_BODY, inner, 12);
        let body_h = body.len() as f32 * kit.line(TypeRole::Body);
        let (bh, gap) = (Button::height(kit), s4);
        let widths: Vec<f32> = super::model::CONFIRM_ANSWERS.iter().map(|(label, danger)| Button::width_for(kit, label, *danger)).collect();
        let body_top = head_h + s4;
        let buttons_top = body_top + body_h + s4;
        let h = (s6 + buttons_top + bh + s6).ceil();
        let card = Frame::new(((1920.0 - CARD_W) / 2.0).round(), ((1080.0 - h) / 2.0).round(), CARD_W, h);
        let (cx, cy) = (card.x + s6, card.y + s6);
        let scrim = scrim(kit, z);
        let sheet = kit.ui.look.colour(PaletteRole::Sheet);
        let shape = Shape { corner_radius: kit.tokens.radius(Radius::Sheet), fill: Fill::Solid(sheet), border_width: 1.0, border: crate::kit::widgets::edge(kit) };
        let card_layer = plate::shape(&kit.ui, card, z + 1, shape);
        let icon_at = Props::at(cx, cy + ((head_h - ICON) / 2.0).round());
        let icon = match crate::panels::ui::picture_layer(kit, &c.icon, ICON as u32, ICON as u32, z + 2, icon_at) {
            Ok(Some(l)) => Some(l),
            _ => Some(crate::kit::widgets::tile(kit, ICON as u32, "circle-help", true).layer(kit, z + 2, icon_at)?),
        };
        let title_lines: Vec<WordLine> = title.iter().map(|t| WordLine::new(t, TypeRole::Title, ink).weight(Weight::SemiBold)).collect();
        let title_t = Lines::new(kit, cx + ICON + s4, cy + ((head_h - title.len() as f32 * kit.line(TypeRole::Title)) / 2.0).round(), title_w, z + 2, &title_lines)?;
        let body_lines: Vec<WordLine> = body.iter().map(|t| WordLine::new(t, TypeRole::Body, ink2)).collect();
        let body_t = Lines::new(kit, cx, cy + body_top, inner, z + 2, &body_lines)?;
        let mut buttons = Vec::new();
        let mut frames = Vec::new();
        let mut x = cx;
        for (i, ((label, danger), w)) in super::model::CONFIRM_ANSWERS.iter().zip(&widths).enumerate() {
            let tone = if *danger { Tone::Danger } else { Tone::Plain };
            let frame = Frame::new(x, cy + buttons_top, *w, bh);
            let place = Place { id: Id(super::model::CONFIRM_ID + i as u32), frame, region: super::model::CONFIRM_REGION, scope: super::model::SCOPE_CONFIRM, z: z + 3 };
            let mut b = Button::new(kit, engine, place, Spec::new(label, tone))?;
            b.show(kit, true);
            buttons.push(b);
            frames.push(frame);
            x += w + gap;
        }
        Ok(Self { _scrim: scrim, _card: card_layer, _icon: icon, _title: title_t, _body: body_t, buttons, frames, card, reported: false })
    }

    pub fn update(&mut self, kit: &Kit, home: &Home) {
        for b in &mut self.buttons {
            b.set_hover(kit, home.focus.hovered() == Some(b.id));
        }
    }

    pub fn destroy(self, engine: &mut Engine) {
        for b in self.buttons {
            b.destroy(engine);
        }
    }
}

// ---- the status bar's settings popover
/// The popover drawn (`StatusBar.qml`'s settings popover): a glass panel under the gear with "Wallpaper" at its head, the keys that work it as glyphs
/// (Left and Right change the value, Back closes), and a row for each of the wallpaper's settings with its value at the right ("\u{2039} 4 px \u{203a}"
/// on the row that has the focus). The model says where the panel and its rows are ([`super::popover::Layout`]) and which row is in front; the values
/// change in place as they are changed, the panel is made again when its rows scroll or the look changes.
pub struct PopoverSurface {
    _pane: GlassLayer,
    head: Text,
    _hints: Vec<crate::kit::hint::HintRow>,
    labels: Block,
    values: Block,
    highlight: ShapeLayer,
    layout: super::popover::Layout,
    key: String,
    shown: Vec<(String, bool)>,
}

impl PopoverSurface {
    pub fn new(kit: &mut Kit, home: &Home, z: i32) -> std::io::Result<Self> {
        use super::popover::{self, Kind, PAD};
        let layout = home.popover_lay.clone().ok_or_else(|| std::io::Error::other("no popover layout"))?;
        let (ink, ink2) = (kit.ui.look.ink(), kit.ui.look.ink2());
        let pane = kit.ui.scene.glass(layout.pane.w as u32, layout.pane.h as u32, z, glass_of(kit, PaneKind::Card, layout.pane.h, false, false), Props::at(layout.pane.x, layout.pane.y));
        let head_style = role_style(kit, TypeRole::Label, Some(Weight::SemiBold), ink, Align::Left);
        let head_h = kit.line(TypeRole::Label);
        let head = Text::new(kit, Frame::new(layout.head.x, (layout.head.y + (layout.head.h - head_h) / 2.0).round(), layout.head.w, head_h), z + 2, head_style, "Wallpaper")?;
        // the keys that work the panel, as glyphs at the right of the head, as many as there is room for
        let title_w = width_of(kit, head_style, "Wallpaper");
        let mut hints = vec![
            crate::kit::hint::Hint { keys: vec![(crate::kit::hint::Key::Left, false), (crate::kit::hint::Key::Right, false)], action: Some(crate::kit::hint::Action::Edit), label: None },
            crate::kit::hint::Hint::key(crate::kit::hint::Key::Back, crate::kit::hint::Action::Close),
        ];
        let gap = kit.space(5);
        while !hints.is_empty() && crate::panels::ui::hints_width(kit, &hints, TypeRole::Label, gap) + title_w + gap > layout.head.w {
            hints.remove(0);
        }
        let hints_w = crate::panels::ui::hints_width(kit, &hints, TypeRole::Label, gap);
        let mut x = layout.head.right() - hints_w;
        let mut rows = Vec::new();
        for h in &hints {
            let row = crate::kit::hint::HintRow::new(kit, h, TypeRole::Label, crate::kit::hint::RowAt { x, y: layout.head.y, h: layout.head.h, z: z + 2 }, ink2)?;
            x += row.width() + gap;
            rows.push(row);
        }
        let line = kit.line(TypeRole::Label);
        let wm = home.theme.get("wallpaperMotion").cloned().unwrap_or(Value::Null);
        let label_style = role_style(kit, TypeRole::Label, Some(Weight::SemiBold), ink2, Align::Left);
        let value_style = role_style(kit, TypeRole::Label, None, ink, Align::Right);
        let whole = layout.pane;
        let mut label_lines = Vec::new();
        let mut value_lines = Vec::new();
        for (i, f) in &layout.rows {
            let rel = Frame::new(f.x - whole.x + 14.0, f.y - whole.y + ((f.h - line) / 2.0).round(), f.w - 28.0, line);
            label_lines.push((rel, label_style, popover::ROWS[*i].label.to_owned()));
            let shown = if popover::ROWS[*i].kind == Kind::Action { "\u{203a}".to_owned() } else { popover::text(&popover::ROWS[*i], &wm) };
            value_lines.push((rel, value_style, shown));
        }
        let labels = Block::new(&mut kit.ui, whole, z + 3, label_lines)?;
        let values = Block::new(&mut kit.ui, whole, z + 3, value_lines)?;
        let _ = PAD;
        let row_h = layout.rows.first().map_or(40.0, |(_, f)| f.h);
        let highlight = kit.ui.scene.shape((whole.w - 2.0 * PAD) as u32, row_h as u32, z + 1, plate::solid(faded(ink, kit.tokens.states.focus_wash[0]), kit.tokens.radius(Radius::Row)), HIDDEN);
        Ok(Self { _pane: pane, head, _hints: rows, labels, values, highlight, layout, key: String::new(), shown: Vec::new() })
    }

    /// The row in front lights and shows its arrows, the values that changed are said again.
    pub fn update(&mut self, kit: &mut Kit, home: &Home) -> std::io::Result<()> {
        use super::popover::{self, Kind};
        let Some(p) = &home.popover else { return Ok(()) };
        let (ink, ink2) = (kit.ui.look.ink(), kit.ui.look.ink2());
        let wm = home.theme.get("wallpaperMotion").cloned().unwrap_or(Value::Null);
        let mut label_changes = Vec::new();
        let mut value_changes = Vec::new();
        let mut at = None;
        let mut texts = Vec::new();
        for (k, (i, f)) in self.layout.rows.iter().enumerate() {
            let def = &popover::ROWS[*i];
            let on = *i == p.index;
            if on {
                at = Some(*f);
            }
            let base = if def.kind == Kind::Action { "\u{203a}".to_owned() } else { popover::text(def, &wm) };
            let value = if on && matches!(def.kind, Kind::Slider { .. }) { format!("\u{2039} {base} \u{203a}") } else { base };
            texts.push((value.clone(), on));
            if self.shown.get(k) != texts.last() {
                label_changes.push((k, def.label, if on { ink } else { ink2 }));
                value_changes.push((k, value, if def.kind == Kind::Action { ink2 } else { ink }));
            }
        }
        if !label_changes.is_empty() {
            self.labels.set_many(&mut kit.ui, &label_changes);
            let borrowed: Vec<(usize, &str, Rgba)> = value_changes.iter().map(|(k, s, c)| (*k, s.as_str(), *c)).collect();
            self.values.set_many(&mut kit.ui, &borrowed);
            self.shown = texts;
        }
        let key = format!("{}", p.index);
        if key != self.key {
            self.key = key;
            if let Some(f) = at {
                self.highlight.set(Props::at(f.x, f.y));
            }
        }
        Ok(())
    }

    /// Whether the rows in view are still the ones this was made for.
    pub fn is_for(&self, home: &Home) -> bool {
        home.popover_lay.as_ref() == Some(&self.layout)
    }

    pub fn geometry(&self) -> Value {
        let f = |fr: Frame| serde_json::json!({"x": fr.x, "y": fr.y, "w": fr.w, "h": fr.h});
        serde_json::json!({"pane": f(self.layout.pane), "rows": self.layout.rows.iter().map(|(i, r)| serde_json::json!({"row": super::popover::ROWS[*i].key, "frame": f(*r)})).collect::<Vec<_>>(),
                           "head": self.head.text(), "hints": self._hints.iter().map(|h| h.name().to_string()).collect::<Vec<_>>()})
    }

    pub fn lint(&self, kit: &mut Kit, lint: &mut crate::kit::lint::Lint, paint: Rgba, home: &Home) {
        use super::popover::{self, Kind};
        let panel = lint.panel("popover", self.layout.pane, paint, true);
        let ink = kit.ui.look.ink();
        let head_style = role_style(kit, TypeRole::Label, Some(Weight::SemiBold), ink, Align::Left);
        lint.word(kit, "popover head", self.head.text(), self.head.frame(), head_style, Some(panel));
        let wm = home.theme.get("wallpaperMotion").cloned().unwrap_or(Value::Null);
        let line = kit.line(TypeRole::Label);
        let label_style = role_style(kit, TypeRole::Label, Some(Weight::SemiBold), kit.ui.look.ink2(), Align::Left);
        let value_style = role_style(kit, TypeRole::Label, None, ink, Align::Right);
        for (i, f) in &self.layout.rows {
            let def = &popover::ROWS[*i];
            let row = panel;
            let inner = Frame::new(f.x + 14.0, f.y + ((f.h - line) / 2.0).round(), f.w - 28.0, line);
            lint.word(kit, &format!("popover label {}", def.key), def.label, inner, label_style, Some(row));
            let value = if def.kind == Kind::Action { "\u{203a}".to_owned() } else { popover::text(def, &wm) };
            lint.word(kit, &format!("popover value {}", def.key), &value, inner, value_style, Some(row));
        }
    }
}

#[cfg(test)]
mod library_icon_tests {
    use super::*;

    #[test]
    fn a_library_icon_is_made_once_and_let_go_with_its_app() {
        let dir = std::env::temp_dir().join(format!("library-icons-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("a folder");
        let file = dir.join("icon.png");
        let mut enc = png::Encoder::new(std::fs::File::create(&file).expect("a file"), 96, 96);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.write_header().expect("header").write_image_data(&[200u8, 200, 200, 255].repeat(96 * 96)).expect("pixels");
        let path = file.to_str().expect("utf-8").to_owned();
        let app = apps::App { id: "a".into(), title: "A".into(), icon: path.clone(), params: Value::Null, hidden: false, on_dock: false, plate: String::new(), permanent: false, removable: false };
        let mut icons = LibraryIcons::default();
        icons.prepare(std::slice::from_ref(&app), 24.0);
        let first = icons.get(&path, 24.0).expect("an icon");
        assert_eq!(first.width, ICON_SIDE, "a picture that fills its canvas is drawn edge to edge");
        std::fs::remove_file(&file).expect("removed");
        assert!(icons.get(&path, 24.0).is_some_and(|p| Arc::ptr_eq(&p, &first)), "the library opened again takes the icon made before");
        icons.prepare(&[], 24.0);
        assert!(icons.get(&path, 24.0).is_none(), "an app no longer listed lets its icon go");
        std::fs::remove_dir_all(&dir).ok();
    }
}
