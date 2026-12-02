//! The dock's model (`Dock.qml`'s logic without its drawing): the launch points as the person has them (LG's list is what is installed;
//! theme `apps.dockHide` and `apps.dockOrder` are the person's own, and a tile they never placed keeps its place after the ones they did;
//! the All Apps tile is placed like any other but is never hidden or removed, so it is always reachable), the tile size and columns that fit the
//! card, the row that is scrolled to, a tile picked up and moved along the
//! order (`orderChanged` is Home's to keep as `apps.dockOrder`).
//!
//! The layout entry's `tile`, `gap`, `padX` and `padY` are the legacy size and the least it may be: a card with room to spare grows the tiles
//! (the gap keeping the legacy ratio to them) up to `tileMax` (1.5 x `tile` unless the entry says; `tileMax` = `tile` keeps the legacy layout),
//! in the rows and columns that give the largest tile with every app showing. A tile growth past 70 % of the way to the cap is not worth another
//! row, and one within 2 % of the best is not either: the fewest rows within that are kept, so a slightly wider card does not reflow the dock.
//! When the apps cannot all show at `tile`, the legacy columns stay and the grid scrolls by whole rows.

use serde_json::Value;

/// One tile.
#[derive(Clone, Debug, PartialEq)]
pub struct Point {
    pub id: String,
    pub launch_point_id: String,
    pub title: String,
    pub params: Value,
    /// The icon's path on the TV (a file), or empty.
    pub icon: String,
    /// The plate colour under a floating icon (`#rrggbb`), from LG's `iconColor`/`bgColor` or the theme's `tiles.plates`.
    pub plate: String,
    /// The tile can be moved but never hidden from the dock or uninstalled: the All Apps tile, which keeps the library reachable.
    pub permanent: bool,
    /// LG says the app can be removed and it is not a system app nor one LumaTV protects ([`removable_app`]): the tile menu offers Uninstall only then.
    pub removable: bool,
}

/// Whether a launch point may be uninstalled from Home (`kit/Apps.qml`): LG says `removable`, it is no system app, and its id is not LG's own, LumaTV's
/// or the Homebrew Channel's.
pub fn removable_app(p: &Value) -> bool {
    let id = p.get("id").and_then(Value::as_str).unwrap_or("");
    let protected = id.starts_with("com.webos.") || id.starts_with("com.palm.") || id.starts_with("com.lge.") || id.starts_with("org.nphil.luma") || id == "org.webosbrew.hbchannel";
    p.get("removable").and_then(Value::as_bool) == Some(true) && p.get("systemApp").and_then(Value::as_bool) != Some(true) && !protected
}

/// The launch points with one per HDMI port. A port that has a receiver with a device behind it (eARC on HDMI 2 and an Apple TV on the receiver) is
/// listed once per CEC device, every one with the id `com.webos.app.hdmi2` and its own `launchPointId` and `PhysicalAddress`; they open the same
/// input, so the first stays. Other repeated ids (a browser's bookmarks) are different pages and all stay.
fn one_per_port(list: &[Value]) -> Vec<&Value> {
    let mut ports: Vec<&str> = Vec::new();
    list.iter()
        .filter(|p| {
            let id = p.get("id").and_then(Value::as_str).unwrap_or("");
            let port = p.get("lptype").and_then(Value::as_str) == Some("bookmark") && id.strip_prefix("com.webos.app.").is_some_and(|r| r.starts_with("hdmi"));
            !port || {
                let new = !ports.contains(&id);
                ports.push(id);
                new
            }
        })
        .collect()
}

pub const APPS_TILE: &str = "com.webos.app.discovery";

#[derive(Clone, Debug, Default)]
pub struct Dock {
    pub points: Vec<Point>,
    /// LG's launch points as last answered, before the person's arrangement.
    raw: Vec<Value>,
    /// The tile and gap as drawn: the legacy `tile` and `gap` grown to the card ([`Self::fit`]).
    pub tile: i32,
    pub gap: i32,
    base_tile: i32,
    base_gap: i32,
    tile_max: i32,
    pub pad_y: i32,
    pub pad_x_min: i32,
    pub fade: i32,
    pub width: i32,
    pub height: i32,
    cols: usize,
    rows_shown: usize,
    pub index: usize,
    pub scroll_row: usize,
    pub moving: bool,
    move_origin: Option<usize>,
    /// Counts the changes of the tiles' order or of the id list (a tile moved, the list refreshed); the surface remakes its tiles when it moves.
    pub rev: u64,
}

impl Dock {
    /// The geometry from the dock's layout entry (`tile`, `tileMax`, `gap`, `padY`, `padX`, `fade`) and the card's size.
    pub fn configure(&mut self, entry: &Value, width: i32, height: i32) {
        let n = |k: &str, d: i32| entry.get(k).and_then(Value::as_f64).map_or(d, |v| v.round() as i32);
        self.base_tile = n("tile", 120).max(24);
        self.base_gap = n("gap", 16).max(0);
        self.tile_max = n("tileMax", self.base_tile * 3 / 2).max(self.base_tile);
        self.pad_y = n("padY", 40);
        self.pad_x_min = n("padX", 40);
        self.fade = n("fade", 110);
        self.resize(width, height);
    }

    /// The card's size changed.
    pub fn resize(&mut self, width: i32, height: i32) {
        self.width = width;
        self.height = height;
        self.fit();
        self.clamp();
    }

    pub fn cols(&self) -> usize {
        self.cols.max(1)
    }

    /// The tile's size against the legacy one, for what is drawn in it (an icon's inset).
    pub fn scale(&self) -> f32 {
        self.tile as f32 / self.base_tile.max(1) as f32
    }

    /// The gap that keeps the legacy gap's ratio to a tile of `tile` px.
    fn gap_for(&self, tile: i32) -> i32 {
        if tile == self.base_tile { self.base_gap } else { (self.base_gap as f32 * tile as f32 / self.base_tile as f32).round() as i32 }
    }

    /// The largest tile for `cols` x `rows` on the card with the legacy side margin and a `top` margin above the grid kept, even once above the
    /// legacy tile (its centre is then a whole pixel); 0 when not even the legacy tile fits.
    fn room(&self, cols: usize, rows: usize, top: i32) -> i32 {
        let (c, r) = (cols as f32, rows as f32);
        let ratio = self.base_gap as f32 / self.base_tile as f32;
        let by_width = (self.width - 2 * self.pad_x_min) as f32 / (c + (c - 1.0) * ratio);
        let by_height = (self.height - top) as f32 / (r + (r - 1.0) * ratio);
        let mut tile = ((by_width.min(by_height) + 1e-3).floor() as i32).min(self.tile_max);
        if tile < self.base_tile {
            return 0;
        }
        if tile > self.base_tile {
            tile = (tile & !1).max(self.base_tile);
        }
        // the gap is a whole number of pixels: rounding it up can take the last pixels
        while tile > self.base_tile {
            let gap = self.gap_for(tile);
            if cols as i32 * tile + (cols as i32 - 1) * gap + 2 * self.pad_x_min <= self.width && rows as i32 * tile + (rows as i32 - 1) * gap + top <= self.height {
                break;
            }
            tile -= 2;
        }
        tile
    }

    /// The tile and columns that show all `n` apps largest, in balanced rows (13 apps: 5 + 5 + 3, not 6 + 6 + 1); none when they cannot all show at
    /// the legacy tile.
    fn balanced(&self, n: usize) -> Option<(i32, usize)> {
        // no more rows than fit at the legacy tile
        let most = (((self.height - self.pad_y + self.base_gap) / (self.base_tile + self.base_gap)).max(1) as usize).min(n);
        let option = |rows: usize| {
            let cols = n.div_ceil(rows);
            // more rows than the columns need would leave the last ones empty: the same grid as fewer rows
            (n.div_ceil(cols) == rows).then(|| (self.room(cols, rows, self.pad_y), cols)).filter(|(t, _)| *t > 0)
        };
        let comfort = self.base_tile + (self.tile_max - self.base_tile) * 7 / 10;
        let worth = |t: i32| t.min(comfort);
        let best = (1..=most).filter_map(option).map(|(t, _)| worth(t)).max()?;
        (1..=most).filter_map(option).find(|(t, _)| worth(*t) * 102 >= best * 100)
    }

    /// The tile, gap and columns for the card and the apps now listed.
    fn fit(&mut self) {
        let (t0, g0) = (self.base_tile, self.base_gap);
        if t0 == 0 {
            return;
        }
        let n = self.points.len();
        let legacy_cols = ((self.width - 2 * self.pad_x_min + g0) / (t0 + g0)).max(1) as usize;
        let legacy_rows = ((self.height - self.pad_y + g0) / (t0 + g0)).max(1) as usize;
        let (tile, cols) = if n == 0 || self.tile_max <= t0 {
            (t0, legacy_cols)
        } else {
            // scrolling: the grid starts at 64 at the least, so the rows it shows are those that fit under that
            self.balanced(n).unwrap_or_else(|| (self.room(legacy_cols, legacy_rows, self.pad_y.max(64)).max(t0), legacy_cols))
        };
        self.tile = tile;
        self.gap = self.gap_for(tile);
        self.cols = cols;
        let rows_under = |top: i32| ((self.height - top + self.gap) / (self.tile + self.gap)).max(1) as usize;
        let shown = rows_under(self.pad_y);
        self.rows_shown = if n.div_ceil(cols) > shown { rows_under(self.pad_y.max(64)) } else { shown };
    }

    /// The grid is centred: whatever width is left over splits evenly.
    pub fn pad_x(&self) -> i32 {
        let cols = self.cols() as i32;
        ((self.width - (cols * self.tile + (cols - 1) * self.gap)) as f32 / 2.0).round() as i32
    }

    pub fn visible_rows(&self) -> usize {
        self.rows_shown.max(1)
    }

    pub fn total_rows(&self) -> usize {
        self.points.len().div_ceil(self.cols())
    }

    pub fn scrollable(&self) -> bool {
        self.total_rows() > self.visible_rows()
    }

    /// All rows fit: they are centred; otherwise the mock's top inset with the fade over the overflow.
    pub fn grid_top(&self) -> i32 {
        if self.scrollable() {
            self.pad_y.max(64)
        } else {
            let rows = self.total_rows() as i32;
            ((self.height - (rows * self.tile + (rows - 1) * self.gap)) as f32 / 2.0).round() as i32
        }
    }

    pub fn pitch(&self) -> i32 {
        self.tile + self.gap
    }

    /// Where tile `i` sits in the card, with the grid at its rest (unscrolled) place.
    pub fn slot(&self, i: usize) -> (i32, i32) {
        let cols = self.cols();
        (self.pad_x() + (i % cols) as i32 * self.pitch(), self.grid_top() + (i / cols) as i32 * self.pitch())
    }

    pub fn row_of(&self, i: usize) -> usize {
        i / self.cols()
    }

    /// The scroll in pixels for the current row.
    pub fn scroll_px(&self) -> f32 {
        (self.scroll_row as i32 * self.pitch()) as f32
    }

    /// The ids of the dock's tiles in order for LG's list and the theme: what a number key stands for, without a dock to lay out.
    pub fn tile_ids(list: &[Value], theme: &Value) -> Vec<String> {
        Self::arranged(list, theme).iter().map(|p| p.get("id").and_then(Value::as_str).unwrap_or("").to_owned()).collect()
    }

    /// The person's arrangement of LG's list.
    fn arranged(list: &[Value], theme: &Value) -> Vec<Value> {
        let apps = theme.get("apps");
        let hide: Vec<&str> = apps.and_then(|a| a.get("dockHide")).and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
        let order: Vec<&str> = apps.and_then(|a| a.get("dockOrder")).and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
        let mut list: Vec<(usize, &Value)> = one_per_port(list)
            .into_iter()
            .filter(|p| p.get("hidden").and_then(Value::as_bool) != Some(true))
            .filter(|p| {
                let id = p.get("id").and_then(Value::as_str).unwrap_or("");
                id == APPS_TILE || !hide.contains(&id)
            })
            .enumerate()
            .collect();
        if !order.is_empty() {
            // All Apps, when an older order never placed it, stays first as it was pinned before
            let id = |p: &Value| p.get("id").and_then(Value::as_str).unwrap_or("").to_owned();
            list.sort_by_key(|(i, p)| match order.iter().position(|o| *o == id(p)) {
                Some(r) => r + 1,
                None if id(p) == APPS_TILE => 0,
                None => order.len() + 1 + *i,
            });
        }
        list.into_iter().map(|(_, p)| p.clone()).collect()
    }

    /// The largest icon the launch point has: a field the TV leaves as "" is not one (`Dock.iconFor`).
    fn icon_of(p: &Value) -> String {
        crate::host::apps::icon_of(p)
    }

    /// LG's launch points (the `listLaunchPoints` answer's list) as the person's dock, with the theme's names, icons and plates.
    pub fn set_points(&mut self, list: &[Value], theme: &Value) {
        self.raw = list.to_vec();
        self.refresh(theme);
    }

    pub fn refresh(&mut self, theme: &Value) {
        let mut list = Self::arranged(&self.raw, theme);
        // the tiles are focus ids `DOCK_ID..DOCK_ID + DOCK_MAX`; the next id is the dock card's lift, so a longer list cannot be shown
        list.truncate(super::model::DOCK_MAX as usize);
        let points = Self::points_of(&list, theme);
        // the focus stays on its app wherever the list moved it; an app that is gone leaves it on the tile that took its place (the last one at the end)
        let on = self.points.get(self.index).map(|p| p.id.clone());
        // a title or an icon that changed is carried by the tile's own redraw, not by making the tiles again
        if points.len() != self.points.len() || points.iter().zip(&self.points).any(|(a, b)| a.id != b.id) {
            self.rev += 1;
        }
        self.points = points;
        self.fit();
        if let Some(on) = on
            && self.points.get(self.index).map(|p| &p.id) != Some(&on)
            && let Some(i) = self.points.iter().position(|p| p.id == on)
        {
            self.index = i;
        }
        self.index = self.index.min(self.points.len().saturating_sub(1));
        self.clamp();
    }

    /// Every launch point LG lists (the library's list), with the theme's names, icons and plates, before the person's dock hiding.
    pub fn all_points(&self, theme: &Value) -> Vec<Point> {
        let list: Vec<Value> = one_per_port(&self.raw).into_iter().filter(|p| p.get("hidden").and_then(Value::as_bool) != Some(true)).cloned().collect();
        Self::points_of(&list, theme)
    }

    fn points_of(list: &[Value], theme: &Value) -> Vec<Point> {
        let overrides = theme.pointer("/tiles/icons").cloned().unwrap_or(Value::Null);
        let plates = theme.pointer("/tiles/plates").cloned().unwrap_or(Value::Null);
        let renamed = theme.pointer("/apps/names").cloned().unwrap_or(Value::Null);
        list.iter()
            .map(|p| {
                let id = p.get("id").and_then(Value::as_str).unwrap_or("").to_owned();
                // none named: the tile takes the theme's sheet
                let raw = p.get("iconColor").or_else(|| p.get("bgColor")).and_then(Value::as_str).unwrap_or("").to_ascii_lowercase();
                let forced = plates.get(&id).and_then(Value::as_str).map(str::to_ascii_lowercase).unwrap_or_default();
                let icon = overrides.get(&id).and_then(Value::as_str).map(str::to_owned).unwrap_or_else(|| Self::icon_of(p));
                let title = renamed.get(&id).and_then(Value::as_str).filter(|s| !s.is_empty()).map(str::to_owned);
                Point {
                    launch_point_id: p.get("launchPointId").and_then(Value::as_str).unwrap_or("").to_owned(),
                    title: title.or_else(|| p.get("title").and_then(Value::as_str).map(str::to_owned)).unwrap_or_else(|| id.clone()),
                    params: p.get("params").cloned().unwrap_or_else(|| Value::Object(Default::default())),
                    icon,
                    plate: if forced.is_empty() { raw } else { forced },
                    permanent: id == APPS_TILE,
                    removable: removable_app(p),
                    id,
                }
            })
            .collect()
    }

    fn clamp(&mut self) {
        if self.index >= self.points.len() {
            self.index = 0;
            self.scroll_row = 0;
        }
        self.ensure_visible();
    }

    pub fn focused(&self) -> Option<&Point> {
        self.points.get(self.index)
    }

    pub fn ids(&self) -> Vec<String> {
        self.points.iter().map(|p| p.id.clone()).collect()
    }

    // ---- navigation
    pub fn ensure_visible(&mut self) {
        let row = self.row_of(self.index);
        let vis = self.visible_rows();
        if row < self.scroll_row {
            self.scroll_row = row;
        } else if row + 1 > self.scroll_row + vis {
            self.scroll_row = row + 1 - vis;
        }
        self.scroll_row = self.scroll_row.min(self.total_rows().saturating_sub(vis));
    }

    pub fn focus(&mut self, i: usize) -> bool {
        if i >= self.points.len() {
            return false;
        }
        self.index = i;
        self.ensure_visible();
        true
    }

    /// The tile Left (`dx` -1) or Right (1) rolls over to: past a row's last tile the next row's first, before its first the row above's
    /// last, so the arrows read the dock like text. `None` away from a row's edge and at the two ends of the dock, where the focus holds.
    pub fn rolled(&self, dx: i32) -> Option<usize> {
        let cols = self.cols();
        match dx {
            1 if self.index % cols == cols - 1 && self.index + 1 < self.points.len() => Some(self.index + 1),
            -1 if self.index % cols == 0 && self.index > 0 => Some(self.index - 1),
            _ => None,
        }
    }

    /// The tile Down moves to: the one directly below, or when the row beneath is shorter, that row's last tile (the nearest to the left).
    /// `None` on the last row, where the focus holds.
    pub fn below(&self) -> Option<usize> {
        let cols = self.cols();
        (self.row_of(self.index) + 1 < self.total_rows()).then(|| (self.index + cols).min(self.points.len() - 1))
    }

    /// The tile nearest an x on the dock's top visible row (entering from a card above): the column under `x`.
    pub fn nearest_in_row(&self, x_in_card: f32) -> usize {
        let cols = self.cols();
        let col = (((x_in_card - self.pad_x() as f32 - self.tile as f32 / 2.0) / self.pitch() as f32).round().max(0.0) as usize).min(cols.saturating_sub(1));
        let row = self.scroll_row;
        (row * cols + col).min(self.points.len().saturating_sub(1))
    }

    /// The x of the focused tile's centre in the card.
    pub fn focus_centre_x(&self) -> f32 {
        self.slot(self.index).0 as f32 + self.tile as f32 / 2.0
    }

    // ---- rearranging
    pub fn begin_move(&mut self) -> bool {
        if self.index >= self.points.len() {
            return false;
        }
        self.moving = true;
        self.move_origin = Some(self.index);
        true
    }

    /// Puts the tile down; the new order when it changed.
    pub fn end_move(&mut self) -> Option<Vec<String>> {
        if !self.moving {
            return None;
        }
        self.moving = false;
        let origin = self.move_origin.take();
        if origin != Some(self.index) { Some(self.ids()) } else { None }
    }

    pub fn cancel_move(&mut self) {
        if !self.moving {
            return;
        }
        self.moving = false;
        if let Some(o) = self.move_origin.take()
            && o != self.index
            && o < self.points.len()
        {
            let p = self.points.remove(self.index);
            self.points.insert(o, p);
            self.rev += 1;
            self.index = o;
            self.ensure_visible();
        }
    }

    /// The picked-up tile to slot `j`: the neighbours slide across.
    pub fn swap_to(&mut self, j: usize) -> bool {
        if j >= self.points.len() || j == self.index {
            return false;
        }
        let p = self.points.remove(self.index);
        self.points.insert(j, p);
        self.rev += 1;
        self.index = j;
        self.ensure_visible();
        true
    }

    /// A direction while a tile is picked up: it swaps with the neighbour that way.
    pub fn move_held(&mut self, dx: i32, dy: i32) -> bool {
        let cols = self.cols() as i32;
        let j = self.index as i32 + dx + dy * cols;
        if j < 0 {
            return false;
        }
        self.swap_to((j as usize).min(self.points.len().saturating_sub(1)))
    }

    /// The tile at the pointer's (`x`, `y`) in the card, with the grid scrolled as it is.
    pub fn hit(&self, x: f32, y: f32) -> Option<usize> {
        let y = y + self.scroll_px();
        for i in 0..self.points.len() {
            let (sx, sy) = self.slot(i);
            if x >= sx as f32 && x < (sx + self.tile) as f32 && y >= sy as f32 && y < (sy + self.tile) as f32 {
                return Some(i);
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn lp(id: &str, title: &str) -> Value {
        json!({"id": id, "launchPointId": format!("{id}_default"), "title": title, "icon": format!("/usr/palm/{id}/icon.png"), "iconColor": "#101010"})
    }

    fn dock(theme: Value) -> Dock {
        let mut d = Dock::default();
        d.configure(&json!({"tile": 120, "gap": 16, "padY": 40, "fade": 110}), 1792, 392);
        let apps = lp(APPS_TILE, "Apps");
        d.set_points(&[apps, lp("netflix", "Netflix"), lp("youtube", "YouTube"), lp("plex", "Plex"), lp("hidden", "Hidden")], &theme);
        d
    }

    /// The shipped entry, and the same with the tile held at its legacy size.
    fn shipped() -> Value {
        json!({"tile": 120, "gap": 16, "padY": 40, "fade": 110})
    }

    fn pinned() -> Value {
        json!({"tile": 120, "tileMax": 120, "gap": 16, "padY": 40, "fade": 110})
    }

    fn dock_of(entry: &Value, width: i32, height: i32, apps: usize) -> Dock {
        let mut d = Dock::default();
        d.configure(entry, width, height);
        d.set_points(&(0..apps).map(|i| lp(&format!("app{i}"), "App")).collect::<Vec<_>>(), &json!({}));
        d
    }

    #[test]
    fn a_pinned_tile_keeps_the_legacy_columns_and_the_grid_is_centred() {
        let d = dock_of(&pinned(), 1792, 392, 5);
        assert_eq!((d.tile, d.gap, d.cols(), d.visible_rows()), (120, 16, 12, 2));
        assert_eq!(d.pad_x(), 88);
        assert!(!d.scrollable());
        assert_eq!(d.grid_top(), 136);
        assert_eq!(d.slot(1), (88 + 136, 136));
    }

    /// The owner's side dock: 7 of 12 grid columns and 9 of 16 rows on 1920 x 1080, 1037 x 493 px, with 13 apps.
    #[test]
    fn an_enlarged_card_grows_the_tiles_into_three_balanced_rows_that_fill_it() {
        let d = dock_of(&shipped(), 1037, 493, 13);
        assert_eq!((d.tile, d.gap, d.cols(), d.total_rows(), d.visible_rows()), (138, 18, 5, 3, 3));
        assert!(!d.scrollable());
        assert_eq!((d.pad_x(), d.grid_top()), (138, 22));
        assert_eq!(d.slot(4), (138 + 4 * 156, 22), "the top-right tile");
        assert_eq!(d.nearest_in_row(10_000.0), 4, "entering from the right lands on it");
        assert_eq!(d.scale(), 1.15, "what is drawn in the tile grows with it");
        // the pointer, the slots and the order use one set of metrics: every tile is hit at its centre, an empty slot is not a tile
        for i in 0..13 {
            let (x, y) = d.slot(i);
            assert_eq!(d.hit(x as f32 + 69.0, y as f32 + 69.0), Some(i));
        }
        let (x, y) = d.slot(12);
        assert_eq!(d.hit((x + d.pitch()) as f32 + 69.0, y as f32 + 69.0), None);
        // the legacy tile left the card bare above and below its two rows
        let old = dock_of(&pinned(), 1037, 493, 13);
        assert_eq!((old.tile, old.cols(), old.total_rows(), old.grid_top()), (120, 7, 2, 119));
    }

    #[test]
    fn the_dock_follows_the_card_and_does_not_reflow_for_a_few_pixels() {
        for width in [980, 1037, 1100] {
            let d = dock_of(&shipped(), width, 493, 13);
            assert_eq!((d.tile, d.cols(), d.total_rows()), (138, 5, 3), "{width} wide");
        }
        // wider: two rows of seven become the larger tiles
        let wide = dock_of(&shipped(), 1300, 493, 13);
        assert_eq!((wide.tile, wide.cols(), wide.total_rows()), (156, 7, 2));
        // shorter: three rows would not fit at the legacy tile, two do
        let short = dock_of(&shipped(), 1037, 379, 13);
        assert_eq!((short.tile, short.gap, short.cols(), short.total_rows()), (122, 16, 7, 2));
        // too small for every app: the legacy columns scroll by whole rows, all inside the card
        let small = dock_of(&shipped(), 600, 493, 13);
        assert_eq!((small.tile, small.cols(), small.visible_rows(), small.total_rows()), (130, 3, 3, 5));
        assert!(small.scrollable() && small.grid_top() + 3 * small.tile + 2 * small.gap <= 493);
    }

    #[test]
    fn a_scrolling_dock_enters_on_the_top_right_tile_even_when_its_last_row_is_ragged() {
        let mut d = dock_of(&shipped(), 1037, 493, 33);
        assert_eq!((d.tile, d.cols(), d.total_rows(), d.visible_rows()), (122, 7, 5, 3));
        d.focus(32);
        assert_eq!(d.scroll_row, 2, "the last row is the bottom of three shown");
        assert_eq!(d.nearest_in_row(10_000.0), 20, "the top shown row's last tile");
        d.focus(0);
        assert_eq!((d.scroll_row, d.nearest_in_row(10_000.0)), (0, 6));
    }

    #[test]
    fn a_sparse_dock_stops_growing_at_the_cap() {
        let one = dock_of(&shipped(), 1037, 493, 1);
        assert_eq!((one.tile, one.cols(), one.total_rows()), (180, 1, 1));
        // five in a row at 172 are as good as 3 + 2 at the cap: no second row for 4 % more
        let five = dock_of(&shipped(), 1037, 493, 5);
        assert_eq!((five.tile, five.gap, five.cols(), five.total_rows()), (172, 23, 5, 1));
        let capped = dock_of(&json!({"tile": 120, "tileMax": 150, "gap": 16, "padY": 40}), 1037, 493, 1);
        assert_eq!(capped.tile, 150);
    }

    /// The TV's own answer (`listLaunchPoints`, 33 points): most developer apps give an `extraLargeIcon` of "", which is not an icon.
    #[test]
    fn every_launch_point_that_has_any_icon_gets_the_largest_one_it_has() {
        let all: Value = serde_json::from_str(include_str!("../../../../docs/research/cardapp/tv-20261025-1939/launchpoints.json")).expect("the TV's list");
        let list = all["launchPoints"].as_array().expect("a list").clone();
        let mut d = Dock::default();
        d.configure(&json!({"tile": 120, "gap": 16, "padY": 40, "fade": 110}), 1792, 392);
        d.set_points(&list, &json!({}));
        let icon = |id: &str| d.points.iter().find(|p| p.id == id).map(|p| p.icon.clone()).expect(id);
        assert_eq!(icon("com.beb.plxnative"), "/media/developer/apps/usr/palm/applications/com.beb.plxnative/largeIcon.png");
        assert_eq!(icon("com.webos.app.discovery"), "/mnt/otncabi/usr/palm/applications/com.webos.app.discovery/asset/hd1080/lgstore_130x130.png");
        assert_eq!(icon("netflix"), "/media/cryptofs/apps/usr/palm/applications/netflix/125627457772030877_21790820472215287large_app_icon_192x192.png");
        assert_eq!(icon("org.webosbrew.bridge-64to32"), "/media/developer/apps/usr/palm/applications/org.webosbrew.bridge-64to32/icon.png", "only `icon` is set");
        let blank: Vec<&str> = d.points.iter().filter(|p| p.icon.is_empty()).map(|p| p.id.as_str()).collect();
        assert!(blank.is_empty(), "drawn with no picture: {blank:?}");
    }

    #[test]
    fn the_dock_is_the_persons_own() {
        let d = dock(json!({"apps": {"dockHide": ["hidden"], "dockOrder": ["plex", "netflix"], "names": {"plex": "Films"}}}));
        assert_eq!(d.ids(), vec![APPS_TILE, "plex", "netflix", "youtube"]);
        assert_eq!(d.points[1].title, "Films");
        assert_eq!(d.points[2].plate, "#101010");
    }

    #[test]
    fn an_hdmi_port_listed_once_per_cec_device_is_one_tile_and_repeated_bookmarks_of_other_apps_stay() {
        let port = |lp: &str, title: &str| json!({"id": "com.webos.app.hdmi2", "launchPointId": lp, "title": title, "lptype": "bookmark"});
        let page = |lp: &str| json!({"id": "com.webos.app.browser", "launchPointId": lp, "title": "Page", "lptype": "bookmark"});
        let mut d = Dock::default();
        d.configure(&json!({"tile": 120, "gap": 16, "padY": 40, "fade": 110}), 1792, 392);
        d.set_points(&[lp("netflix", "Netflix"), port("824972", "AVR-S760H"), port("547811", "Apple TV"), page("1"), page("2")], &json!({}));
        let shown: Vec<(&str, &str)> = d.points.iter().map(|p| (p.id.as_str(), p.launch_point_id.as_str())).collect();
        assert_eq!(shown, vec![("netflix", "netflix_default"), ("com.webos.app.hdmi2", "824972"), ("com.webos.app.browser", "1"), ("com.webos.app.browser", "2")]);
        assert_eq!(d.all_points(&json!({})).len(), 4);
    }

    #[test]
    fn a_list_longer_than_the_focus_ids_is_cut_to_them() {
        let mut d = Dock::default();
        d.configure(&json!({"tile": 120, "gap": 16, "padY": 40, "fade": 110}), 1792, 392);
        let list: Vec<Value> = (0..super::super::model::DOCK_MAX + 5).map(|i| lp(&format!("app{i}"), "App")).collect();
        d.set_points(&list, &json!({}));
        assert_eq!(d.points.len(), super::super::model::DOCK_MAX as usize);
        assert_eq!(d.points.last().map(|p| p.id.as_str()), Some("app59"));
    }

    #[test]
    fn a_picked_up_tile_moves_along_the_order_and_back_puts_it_back() {
        let mut d = dock(json!({}));
        d.focus(2);
        assert!(d.begin_move());
        assert!(d.move_held(1, 0));
        assert_eq!(d.ids()[2..4], ["plex".to_owned(), "youtube".to_owned()]);
        assert!(!d.move_held(-10, 0));
        assert_eq!(d.end_move().unwrap()[3], "youtube");
        d.focus(3);
        d.begin_move();
        d.move_held(-1, 0);
        d.cancel_move();
        assert_eq!(d.ids()[3], "youtube");
        assert_eq!(d.index, 3);
    }

    /// Whatever the card's size and the rows it gives the dock, after every step of a move each tile has its own place and no two tiles'
    /// boxes overlap: the places the tiles glide to.
    #[test]
    fn after_each_step_of_a_move_every_tile_has_its_own_place_and_none_overlap() {
        for (w, h, apps) in [(1792, 392, 13), (1792, 700, 25), (600, 900, 14), (1100, 520, 9), (400, 300, 5)] {
            let mut d = dock_of(&shipped(), w, h, apps);
            d.focus(apps / 2);
            assert!(d.begin_move());
            let before = d.ids();
            for (n, (dx, dy)) in [(1, 0), (1, 0), (0, 1), (-1, 0), (0, -1), (0, 1), (0, 1), (-1, 0), (0, -1)].into_iter().enumerate() {
                d.move_held(dx, dy);
                let boxes: Vec<_> = (0..apps).map(|i| d.slot(i)).collect();
                for i in 0..apps {
                    for j in i + 1..apps {
                        let apart = boxes[i].0 + d.tile <= boxes[j].0 || boxes[j].0 + d.tile <= boxes[i].0 || boxes[i].1 + d.tile <= boxes[j].1 || boxes[j].1 + d.tile <= boxes[i].1;
                        assert!(apart, "{w}x{h} step {n}: tiles {i} and {j} overlap at {:?} and {:?}", boxes[i], boxes[j]);
                    }
                }
                let mut sorted = d.ids();
                sorted.sort();
                let mut was = before.clone();
                was.sort();
                assert_eq!(sorted, was, "{w}x{h} step {n}: the same apps, each once");
            }
            d.cancel_move();
            assert_eq!(d.ids(), before, "{w}x{h}: Back puts every tile back where it was");
        }
    }

    #[test]
    fn all_apps_moves_like_any_tile_and_the_order_keeps_it_where_it_was_put_but_it_is_never_hidden() {
        let mut d = dock(json!({}));
        d.focus(0);
        assert!(d.begin_move());
        for _ in 0..4 {
            assert!(d.move_held(1, 0));
        }
        let order = d.end_move().expect("it moved");
        assert_eq!(order, ["netflix", "youtube", "plex", "hidden", APPS_TILE]);
        // saved as the person's order it comes back at the end; hiding it is ignored
        let theme = json!({"apps": {"dockOrder": order, "dockHide": [APPS_TILE, "plex"]}});
        d.refresh(&theme);
        assert_eq!(d.ids(), ["netflix", "youtube", "hidden", APPS_TILE]);
        assert!(d.points.iter().all(|p| p.permanent == (p.id == APPS_TILE)));
        // an order that never placed it leaves it first
        d.refresh(&json!({"apps": {"dockOrder": ["plex", "netflix"]}}));
        assert_eq!(d.ids()[..3], [APPS_TILE, "plex", "netflix"]);
    }

    #[test]
    fn left_and_right_roll_over_between_rows_and_hold_at_the_two_ends_of_the_dock() {
        let mut d = Dock::default();
        d.configure(&pinned(), 1792, 392);
        let list: Vec<Value> = (0..30).map(|i| lp(&format!("app{i}"), "App")).collect();
        d.set_points(&list, &json!({}));
        assert_eq!((d.cols(), d.visible_rows(), d.total_rows()), (12, 2, 3));
        for (at, dx, to) in [(11, 1, Some(12)), (12, -1, Some(11)), (23, 1, Some(24)), (24, -1, Some(23)), (5, 1, None), (5, -1, None), (29, 1, None), (0, -1, None)] {
            d.focus(at);
            assert_eq!(d.rolled(dx), to, "{dx} from {at}");
        }
        // a row that ends the list has nothing to roll to
        d.set_points(&list[..12], &json!({}));
        d.focus(11);
        assert_eq!(d.rolled(1), None);
        // the target is in view once the focus lands on it: the dock's top row follows the focus up and down
        d.set_points(&list, &json!({}));
        d.focus(23);
        d.focus(d.rolled(1).unwrap());
        assert_eq!((d.row_of(d.index), d.scroll_row), (2, 1));
        d.focus(12);
        d.focus(d.rolled(-1).unwrap());
        assert_eq!((d.row_of(d.index), d.scroll_row), (0, 0));
    }

    #[test]
    fn down_lands_below_or_on_the_last_tile_of_a_shorter_row() {
        let mut d = Dock::default();
        d.configure(&pinned(), 1792, 392);
        d.set_points(&(0..16).map(|i| lp(&format!("app{i}"), "App")).collect::<Vec<_>>(), &json!({}));
        assert_eq!(d.cols(), 12);
        for (at, to) in [(1, Some(13)), (2, Some(14)), (3, Some(15)), (4, Some(15)), (7, Some(15)), (11, Some(15)), (12, None), (15, None)] {
            d.focus(at);
            assert_eq!(d.below(), to, "Down from {at}");
        }
        // three rows, the last short: the middle row is full, so Down from it goes straight down or to the last tile
        d.set_points(&(0..30).map(|i| lp(&format!("app{i}"), "App")).collect::<Vec<_>>(), &json!({}));
        for (at, to) in [(3, Some(15)), (14, Some(26)), (20, Some(29)), (29, None)] {
            d.focus(at);
            assert_eq!(d.below(), to, "Down from {at}");
        }
    }

    #[test]
    fn the_revision_moves_when_the_tiles_do_and_not_for_a_new_title() {
        let mut d = dock(json!({}));
        let rev = d.rev;
        d.refresh(&json!({}));
        d.refresh(&json!({"apps": {"names": {"netflix": "Films"}}}));
        assert_eq!(d.rev, rev, "the same tiles in the same order");
        d.index = 1;
        assert!(d.swap_to(2));
        assert_eq!(d.rev, rev + 1);
        d.refresh(&json!({"apps": {"dockHide": ["plex"]}}));
        assert_eq!(d.rev, rev + 2);
    }
    #[test]
    fn a_tile_hidden_by_the_theme_or_gone_from_lgs_list_leaves_no_gap_and_the_focus_stays_on_its_app_or_its_neighbour() {
        let mut d = dock(json!({}));
        let ids = |d: &Dock| d.ids();
        assert_eq!(ids(&d), [APPS_TILE, "netflix", "youtube", "plex", "hidden"]);
        d.focus(3);
        d.refresh(&json!({"apps": {"dockHide": ["netflix"]}}));
        assert_eq!(ids(&d), [APPS_TILE, "youtube", "plex", "hidden"]);
        assert_eq!((0..4).map(|i| d.slot(i).0).collect::<Vec<_>>(), (0..4).map(|i| d.pad_x() + i * d.pitch()).collect::<Vec<_>>(), "the slots are the first four");
        assert_eq!(d.focused().map(|p| p.id.as_str()), Some("plex"), "the focused app keeps the focus");
        // the focused app itself hidden: the tile that took its place
        d.refresh(&json!({"apps": {"dockHide": ["netflix", "plex"]}}));
        assert_eq!((ids(&d), d.index), (vec![APPS_TILE.to_owned(), "youtube".into(), "hidden".into()], 2));
        // the last tile gone from LG's list while focused: the new last one
        d.focus(2);
        let kept: Vec<Value> = vec![lp(APPS_TILE, "Apps"), lp("youtube", "YouTube")];
        d.set_points(&kept, &json!({}));
        assert_eq!((ids(&d), d.index), (vec![APPS_TILE.to_owned(), "youtube".into()], 1));
    }
}
