//! Draws [`super::clock_ring`]: the ring sheet (a scrim, a glass sheet with the time and two buttons) and the running-timer pill.
//!
//! The pill is a small glass pill at 70 % opacity with the secondary ink: nothing brighter than a toast, and it holds one corner for 4 to
//! 8 s at a time before it leaves for another. The sheet is redrawn at its next drift place every [`DRIFT_STEP_MS`] without a fade.

use super::clock_ring::{PillView, SPOTS, SheetView, big_line};
use super::parts::{Sheet, icon_tile, tile_glyph_at};
use crate::clock_topic::Kind;
use crate::kit::button::{Button, Place, Spec, Tone};
use crate::kit::focus::{Id, Region, Scope};
use crate::kit::pane::{Pane, PaneKind};
use crate::kit::text::{Text, role_style, width_of};
use crate::kit::{Engine, Kit};
use serde_json::{Value, json};
use ui::components::{Align, line_height, plate};
use ui::geometry::Frame;
use ui::lucent::palette::PaletteRole;
use lumatv_tokens::TypeRole;

const ID_BASE: u32 = 0x434c_0000;
const REGION: Region = Region(101);
const SCOPE: Scope = Scope(103);
const SHEET_W: f32 = 760.0;
const TILE: f32 = 56.0;
/// How faint the pill is drawn.
const PILL_OPACITY: f32 = 0.7;

fn id(n: usize) -> Id {
    Id(ID_BASE + n as u32)
}

struct Up {
    sig: String,
    sheet: Sheet,
    buttons: Vec<Button>,
    frames: Vec<Frame>,
}

struct PillUp {
    spot: usize,
    sheet: Sheet,
    text: usize,
    shown: String,
}

pub struct ClockRingSurface {
    z: i32,
    sheet: Option<Up>,
    /// The sheets that are fading out, and when they are dropped (ms).
    leaving: Vec<(Sheet, Vec<Button>, u64)>,
    pill: Option<PillUp>,
    pill_leaving: Vec<(Sheet, u64)>,
    twelve: bool,
}

impl ClockRingSurface {
    pub fn new(z: i32) -> Self {
        Self { z, sheet: None, leaving: Vec::new(), pill: None, pill_leaving: Vec::new(), twelve: true }
    }

    pub fn restyle(&mut self) {
        self.sheet = None;
        self.pill = None;
        self.leaving.clear();
        self.pill_leaving.clear();
    }

    pub fn set_twelve(&mut self, twelve: bool) {
        self.twelve = twelve;
    }

    pub fn is_up(&self) -> bool {
        self.sheet.is_some()
    }

    /// The buttons' frames, for the geometry report.
    pub fn geometry(&self) -> Value {
        match &self.sheet {
            Some(u) => json!({"buttons": u.frames.iter().map(|f| json!([f.x, f.y, f.w, f.h])).collect::<Vec<_>>()}),
            None => json!({}),
        }
    }

    pub fn tick(&mut self, now_ms: u64) -> bool {
        let n = self.leaving.len() + self.pill_leaving.len();
        self.leaving.retain(|(_, _, until)| *until > now_ms);
        self.pill_leaving.retain(|(_, until)| *until > now_ms);
        n != self.leaving.len() + self.pill_leaving.len()
    }

    pub fn due_at(&self) -> Option<u64> {
        self.leaving.iter().map(|l| l.2).chain(self.pill_leaving.iter().map(|l| l.1)).min()
    }

    /// Fits the screen to the views. Returns whether anything of it is on the screen.
    pub fn apply(&mut self, kit: &mut Kit, engine: &mut Engine, sheet: Option<&SheetView>, pill: Option<&PillView>, now_ms: u64, now_ns: u64) -> std::io::Result<bool> {
        let hold = u64::from(kit.beat_ms(crate::kit::motion::Beat::Layer)) + 40;
        let want = sheet.map(|v| format!("{:?}", (v.ring.kind, &v.ring.label, v.ring.hour, v.ring.minute, &v.buttons, v.drift.0 as i32, v.drift.1 as i32, self.twelve)));
        if self.sheet.as_ref().map(|u| &u.sig) != want.as_ref() {
            // the same ring at its next drift place replaces the old sheet at once
            let swap = want.is_some() && self.sheet.is_some();
            if let Some(old) = self.sheet.take() {
                for b in &old.buttons {
                    b.detach(engine);
                }
                engine.focus.close_modal();
                if !swap {
                    let mut old = old;
                    old.sheet.hide(kit, false);
                    for b in &mut old.buttons {
                        b.hide(kit, false);
                    }
                    self.leaving.push((old.sheet, old.buttons, now_ms + hold));
                }
            }
            if let Some(v) = sheet {
                let mut u = self.build_sheet(kit, engine, v, want.unwrap_or_default())?;
                u.sheet.show(kit, swap);
                for b in &mut u.buttons {
                    b.show(kit, swap);
                }
                self.sheet = Some(u);
            }
        }
        if let (Some(u), Some(v)) = (&self.sheet, sheet) {
            let want = id(v.index.min(u.buttons.len().saturating_sub(1)));
            if engine.focus.current() != Some(want) {
                engine.focus(want, now_ns);
            }
        }
        self.apply_pill(kit, pill, now_ms, hold)?;
        Ok(self.sheet.is_some() || self.pill.is_some() || !self.leaving.is_empty() || !self.pill_leaving.is_empty())
    }

    fn build_sheet(&mut self, kit: &mut Kit, engine: &mut Engine, v: &SheetView, sig: String) -> std::io::Result<Up> {
        let z = self.z;
        let (pad, gap) = (kit.space(6), kit.space(4));
        let (ink, ink2) = (kit.ui.look.ink(), kit.ui.look.ink2());
        let title_style = role_style(kit, TypeRole::Title, None, ink2, Align::Left);
        let big_style = role_style(kit, TypeRole::Display, None, ink, Align::Left);
        let title = if v.ring.label.is_empty() { if v.ring.kind == Kind::Alarm { "Alarm" } else { "Timer" } } else { v.ring.label.as_str() };
        let title = crate::kit::wrap::elide(kit, title_style, title, SHEET_W - 2.0 * pad - TILE - gap);
        let big = big_line(&v.ring, self.twelve);
        let (title_h, big_h) = (line_height(title_style.ty), line_height(big_style.ty));
        let bh = Button::height(kit);
        // the sheet grows with larger text so the time never clips
        let widths: f32 = v.buttons.iter().map(|b| Button::width_for(kit, b, false)).sum::<f32>() + gap * v.buttons.len() as f32;
        let sheet_w = SHEET_W.max(width_of(kit, big_style, &big) + 2.0 * pad + kit.space(2)).max(widths + 2.0 * pad);
        let h = 2.0 * pad + TILE.max(title_h) + gap + big_h + gap + bh;
        let sx = ((1920.0 - sheet_w) / 2.0 + v.drift.0).round();
        let sy = ((1080.0 - h) / 2.0 + v.drift.1).round();
        let frame = Frame::new(sx, sy, sheet_w, h);
        let mut sheet = Sheet::new();
        let scrim = plate::shape(&kit.ui, Frame::new(0.0, 0.0, 1920.0, 1080.0), z, plate::solid(kit.ui.look.colour(PaletteRole::Scrim), 0.0));
        sheet.shape(scrim, (0.0, 0.0));
        sheet.pane(Pane::new(kit, frame, z + 1, PaneKind::Sheet, false));
        let (tile, glyph) = icon_tile(kit, TILE, z + 2, if v.ring.kind == Kind::Alarm { "alarm-clock" } else { "timer" }, true)?;
        sheet.shape(tile, (sx + pad, sy + pad));
        if let Some(g) = glyph {
            sheet.image(g, tile_glyph_at((sx + pad, sy + pad), TILE));
        }
        let tf = Frame::new(sx + pad + TILE + gap, sy + pad + ((TILE.max(title_h) - title_h) / 2.0).round(), sheet_w - 2.0 * pad - TILE - gap, title_h);
        sheet.text(Text::new(kit, tf, z + 3, title_style, &title)?);
        let bf = Frame::new(sx + pad, sy + pad + TILE.max(title_h) + gap, sheet_w - pad, big_h);
        sheet.text(Text::new(kit, bf, z + 3, big_style, &big)?);
        engine.focus.open_modal(SCOPE);
        let (mut buttons, mut frames) = (Vec::new(), Vec::new());
        let mut x = sx + pad;
        let y = sy + h - pad - bh;
        for (i, label) in v.buttons.iter().enumerate() {
            let w = Button::width_for(kit, label, false);
            let f = Frame::new(x, y, w, bh);
            buttons.push(Button::new(kit, engine, Place { id: id(i), frame: f, region: REGION, scope: SCOPE, z: z + 4 }, Spec::new(label, Tone::Plain))?);
            frames.push(f);
            x += w + gap;
        }
        engine.focus.focus(id(v.index.min(buttons.len().saturating_sub(1))));
        if kit.ui.scene.take_overflow() {
            return Err(std::io::Error::other("the scene is full: the ring sheet could not be drawn whole"));
        }
        Ok(Up { sig, sheet, buttons, frames })
    }

    fn apply_pill(&mut self, kit: &mut Kit, view: Option<&PillView>, now_ms: u64, hold: u64) -> std::io::Result<()> {
        let Some(v) = view else {
            if let Some(mut p) = self.pill.take() {
                p.sheet.hide(kit, false);
                self.pill_leaving.push((p.sheet, now_ms + hold));
            }
            return Ok(());
        };
        if self.pill.as_ref().is_some_and(|p| p.spot != v.spot) {
            if let Some(mut p) = self.pill.take() {
                p.sheet.hide(kit, false);
                self.pill_leaving.push((p.sheet, now_ms + hold));
            }
        }
        match &mut self.pill {
            Some(p) => {
                if p.shown != v.text {
                    if let Some(t) = p.sheet.text_mut(p.text) {
                        t.set(kit, &v.text);
                    }
                    p.shown = v.text.clone();
                }
            }
            None => {
                let z = self.z + 10;
                let (px, py) = SPOTS[v.spot];
                let style = role_style(kit, TypeRole::Label, None, kit.ui.look.ink2(), Align::Centre);
                let pad = kit.space(4);
                let widest = width_of(kit, style, "0:00:00");
                let (w, h) = (widest + 2.0 * pad, line_height(style.ty) + kit.space(2));
                let mut sheet = Sheet::new();
                sheet.pane(Pane::new(kit, Frame::new(px, py, w, h), z, PaneKind::Pill, true));
                let text = sheet.text(Text::new(kit, Frame::new(px, py + kit.space(1), w, line_height(style.ty)), z + 1, style, &v.text)?);
                sheet.set_alpha(PILL_OPACITY);
                sheet.show(kit, false);
                self.pill = Some(PillUp { spot: v.spot, sheet, text, shown: v.text.clone() });
            }
        }
        Ok(())
    }
}
