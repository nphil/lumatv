//! The Add widget grid drawn: picture tiles, each a small live picture of the widget it adds (the time, the month and the next event, the weather,
//! the headlines, the cards of the smart home), laid over the scaffold's Preview row ([`super::edit_menus`]). The tile in front zooms and has nothing around it, as a picture
//! tile does everywhere.
//!
//! Each tile is two layers: a picture (the plate and its shapes) and a block of words. They repaint when the live values change (once a minute for
//! the time) and only move when the cursor does.

use super::edit_menus;
use super::grid;
use super::widgets::{Canvas, Words};
use crate::kit::Kit;
use crate::kit::motion::Beat;
use crate::kit::text::{role_style, width_of};
use compositor_protocol::{Ease, Props, Rgba};
use lumatv_tokens::{Radius, TypeRole};
use serde_json::Value;
use ui::components::Align;
use ui::geometry::Frame;
use ui::scene::ImageLayer;
use ui::text::Weight;

/// How much the tile in front grows.
const ZOOM: f32 = 1.05;
/// The headlines a news tile shows, and the cards a smart-home tile shows.
const HEADLINES: usize = 3;
const CARDS: usize = 6;

/// What the pictures show, as Home has it now.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Live {
    pub time: String,
    pub date: String,
    pub month: String,
    pub next: String,
    pub temp: String,
    pub cond: String,
    pub headlines: Vec<String>,
    pub cards: Vec<String>,
}

impl Live {
    /// Home's own readings at `now` (ms since the epoch).
    pub fn of(home: &super::Home, now: u64) -> Self {
        let t = super::clock::civil(now);
        let twelve = home.theme.pointer("/clock/twelveHour").and_then(Value::as_bool) != Some(false);
        let (time, ampm) = t.time_words(twelve);
        let text = |v: &Value, p: &str| v.pointer(p).and_then(Value::as_str).unwrap_or("").to_owned();
        Live {
            time: if ampm.is_empty() { time } else { format!("{time} {ampm}") },
            date: super::bar_date::words(&t),
            month: format!("{} {}", super::calendar_page::month_name(t.month), t.year),
            next: super::calendar_card::next_line(&home.cal, now, twelve),
            temp: text(&home.weather, "/doc/display/temp"),
            cond: text(&home.weather, "/doc/display/cond"),
            headlines: home.news_items().iter().take(HEADLINES).map(|i| text(i, "/title")).collect(),
            cards: home.onhome_tiles().iter().take(CARDS).map(|i| text(i, "/name")).collect(),
        }
    }
}

/// Where a tile puts what it shows, from its frame: the lines of words (the name first), and the shapes.
struct Plan {
    lines: Vec<(Frame, Align, TypeRole, Option<Weight>, bool)>,
    icon: Option<Frame>,
    cards: Vec<Frame>,
}

fn plan(kit: &Kit, kind: &str, f: Frame) -> Plan {
    let (cap, title) = (kit.line(TypeRole::Caption), kit.line(TypeRole::Title));
    let label_h = cap + 12.0;
    let line_h = cap + 4.0;
    let body = Frame::new(12.0, 10.0, f.w - 24.0, f.h - label_h - 10.0);
    let mut lines = vec![(Frame::new(12.0, f.h - label_h, f.w - 24.0, label_h - 6.0), Align::Left, TypeRole::Label, Some(Weight::SemiBold), false)];
    let (mut icon, mut cards) = (None, Vec::new());
    match kind {
        "clock" | "calendar" => {
            let y = body.y + (body.h * 0.18).round().min((body.h - title - line_h - 4.0).max(0.0));
            lines.push((Frame::new(body.x, y, body.w, title), Align::Centre, TypeRole::Title, None, false));
            lines.push((Frame::new(body.x, y + title + 4.0, body.w, line_h), Align::Centre, TypeRole::Caption, None, true));
        }
        "weather" => {
            let side = (body.h * 0.4).clamp(24.0, 56.0).floor();
            icon = Some(Frame::new(body.x, body.y + 2.0, side, side));
            let x = body.x + side + 10.0;
            lines.push((Frame::new(x, body.y, body.w - side - 10.0, title), Align::Left, TypeRole::Title, None, false));
            lines.push((Frame::new(x, body.y + title + 2.0, body.w - side - 10.0, line_h), Align::Left, TypeRole::Caption, None, true));
        }
        "news" => {
            for k in 0..HEADLINES {
                lines.push((Frame::new(body.x, body.y + k as f32 * (line_h + 4.0), body.w, line_h), Align::Left, TypeRole::Caption, None, k > 0));
            }
        }
        _ => {
            // two columns of small cards, as the widget has them
            let (cw, ch) = (((body.w - 8.0) / 2.0).floor(), ((body.h - 8.0) / 3.0).floor());
            for k in 0..CARDS {
                let c = Frame::new(body.x + (k % 2) as f32 * (cw + 8.0), body.y + (k / 2) as f32 * (ch + 4.0), cw, ch);
                cards.push(c);
                lines.push((Frame::new(c.x + 6.0, c.y + ((c.h - line_h) / 2.0).round(), c.w - 12.0, line_h), Align::Left, TypeRole::Caption, None, true));
            }
        }
    }
    // a line that does not fit above the name at a large text size is left out, not drawn over it
    let foot = f.h - label_h;
    let mut seen = 0;
    lines.retain(|(at, ..)| {
        seen += 1;
        seen == 1 || at.bottom() <= foot
    });
    Plan { lines, icon, cards }
}

/// What each line of the plan says.
fn says(kind: &str, live: &Live) -> Vec<String> {
    let mut out = vec![grid::type_of(kind).map_or(String::new(), |t| t.title.to_owned())];
    match kind {
        "clock" => out.extend([live.time.clone(), live.date.clone()]),
        "calendar" => out.extend([live.month.clone(), live.next.clone()]),
        "weather" => out.extend([live.temp.clone(), live.cond.clone()]),
        "news" => out.extend((0..HEADLINES).map(|k| live.headlines.get(k).cloned().unwrap_or_default())),
        _ => out.extend((0..CARDS).map(|k| live.cards.get(k).cloned().unwrap_or_default())),
    }
    out
}

struct Tile {
    frame: Frame,
    kind: &'static str,
    plan: Plan,
    art: ImageLayer,
    words: Words,
}

#[derive(Clone, Debug, PartialEq)]
struct Drawn {
    live: Live,
    cursor: usize,
}

pub struct AddTiles {
    tiles: Vec<Tile>,
    area: Frame,
    drawn: Option<Drawn>,
}

impl AddTiles {
    pub fn new(kit: &mut Kit, area: Frame, z: i32) -> std::io::Result<Self> {
        let mut tiles = Vec::new();
        let ink = kit.ui.look.ink();
        for (frame, &kind) in edit_menus::tiles(area).into_iter().zip(grid::ADDABLE) {
            let (w, h) = (frame.w as u32, frame.h as u32);
            let art = kit.ui.scene.image(w, h, z + 8, Props::at(frame.x, frame.y))?;
            let plan = plan(kit, kind, frame);
            let lines = plan.lines.iter().map(|(at, align, role, weight, _)| (*at, role_style(kit, *role, *weight, ink, *align), String::new())).collect();
            let mut words = Words::new(kit, Frame::new(0.0, 0.0, frame.w, frame.h), z + 31, lines)?;
            words.set_props(Props::at(frame.x, frame.y));
            tiles.push(Tile { frame, kind, plan, art, words });
        }
        Ok(Self { tiles, area, drawn: None })
    }

    /// Whether these tiles are of a grid at `area`.
    pub fn is_for(&self, area: Frame) -> bool {
        self.area == area
    }

    /// Shows `live` with the cursor on `cursor`.
    pub fn update(&mut self, kit: &mut Kit, live: &Live, cursor: usize) {
        let now = Drawn { live: live.clone(), cursor };
        let was = self.drawn.take();
        if was.as_ref() != Some(&now) {
            let all = was.as_ref().is_none_or(|d| d.live != *live);
            for i in 0..self.tiles.len() {
                // only the cursor moved: the plates of the tile it left and the one it came to
                if all || was.as_ref().is_some_and(|d| d.cursor == i) || cursor == i {
                    self.paint(kit, i, live, cursor == i);
                }
            }
            for (i, t) in self.tiles.iter_mut().enumerate() {
                let at = Props { scale: if i == cursor { ZOOM } else { 1.0 }, ..Props::at(t.frame.x, t.frame.y) };
                if was.is_none() || kit.ui.look.reduced_motion {
                    t.art.set(at);
                    t.words.set_props(at);
                } else {
                    let ms = kit.beat_ms(Beat::Label);
                    t.art.animate(at, ms, Ease::Out);
                    t.words.animate_props(at, ms, Ease::Out);
                }
            }
        }
        self.drawn = Some(now);
    }

    fn paint(&mut self, kit: &mut Kit, i: usize, live: &Live, front: bool) {
        let (ink, quiet) = (kit.ui.look.ink(), kit.ui.look.ink2());
        let radius = kit.tokens.radius(Radius::Row);
        let wash = |a: f32| Rgba(ink.0, ink.1, ink.2, (255.0 * a).round() as u8);
        let tile = &mut self.tiles[i];
        let (w, h) = (tile.art.width(), tile.art.height());
        tile.art.clear();
        let icon = tile.plan.icon.and_then(|at| kit.icons.draw("sun", at.w as u32, ink).map(|px| (at, px)));
        {
            let mut canvas = Canvas { px: tile.art.pixels_mut(), w, h };
            canvas.rounded(Frame::new(0.0, 0.0, tile.frame.w, tile.frame.h), radius, wash(if front { 0.16 } else { 0.09 }));
            for c in &tile.plan.cards {
                canvas.rounded(*c, radius / 2.0, wash(0.10));
            }
            if let Some((at, px)) = &icon {
                let side = at.w as u32;
                canvas.picture(&crate::kit::picture::Picture { width: side, height: side, rgba: px.clone() }, at.x as i32, at.y as i32, side, side);
            }
        }
        tile.art.damage(None);
        // each line is cut to the room it has: a headline too long ends in an ellipsis, never in a clip
        let texts = says(tile.kind, live);
        let mut changes: Vec<(usize, String, Rgba)> = Vec::new();
        for (k, ((at, align, role, weight, soft), text)) in tile.plan.lines.iter().zip(texts).enumerate() {
            let colour = if *soft { quiet } else { ink };
            let style = role_style(kit, *role, *weight, colour, *align);
            changes.push((k, fit(kit, style, &text, at.w), colour));
        }
        let borrowed: Vec<(usize, &str, Rgba)> = changes.iter().map(|(k, t, c)| (*k, t.as_str(), *c)).collect();
        tile.words.set_many(kit, &borrowed);
    }
}

/// `text` as long as fits in `w` at `style`, with an ellipsis where it was cut.
fn fit(kit: &mut Kit, style: ui::components::Style, text: &str, w: f32) -> String {
    if text.is_empty() || width_of(kit, style, text) <= w {
        return text.to_owned();
    }
    let mut cut: Vec<char> = text.chars().collect();
    while cut.len() > 1 {
        cut.pop();
        let s = cut.iter().collect::<String>().trim_end().to_owned() + "\u{2026}";
        if width_of(kit, style, &s) <= w {
            return s;
        }
    }
    String::new()
}
