//! The clock page drawn ([`super::clock_page`]): a title, the three tabs on the glass slider and the tab's page under them. The page is made
//! again when its shape changes (the tab, an alarm added, a timer paused); the words that change as time passes (the countdowns, the stopwatch,
//! the "next alarm" line) are set in place. The items are focusables of the layer: the surface reports their frames and the focus engine, with
//! the flowing lift, moves between them.

use super::clock_page::{self, Item, LAPS_SHOWN, PRESETS, TABS, Tab};
use super::model::{CLOCK_REGION, Home, SCOPE_CLOCK};
use super::surface::Lift;
use crate::clock_topic::{days_words, time_words};
use crate::kit::button::{Button, Place, Spec, Tone};
use crate::kit::pane::{PaneKind, glass_of};
use crate::kit::segmented::{self, Label, Segmented};
use crate::kit::text::{Text, role_style, width_of};
use crate::kit::{Engine, Id, Kit};
use compositor_protocol::{Props, Rgba};
use lumatv_tokens::TypeRole;
use ui::components::{Align, plate};
use ui::geometry::Frame;
use ui::scene::{GlassLayer, ShapeLayer};
use ui::text::Weight;

const COLUMN_W: f32 = 1180.0;
const COLUMN_X: f32 = (1920.0 - COLUMN_W) / 2.0;

/// A word that changes as time passes.
enum Live {
    Next,
    Left(usize),
    Watch,
}

struct Parts {
    key: String,
    lifts: Vec<Lift>,
    buttons: Vec<Button>,
    panes: Vec<GlassLayer>,
    texts: Vec<Text>,
    live: Vec<(Live, Text)>,
    frames: Vec<Frame>,
}

pub struct ClockSurface {
    _scrim: ShapeLayer,
    _title: Text,
    tabs: Segmented,
    parts: Option<Parts>,
    /// Whether the items' frames went to the model since the page was made.
    reported: Option<Vec<Frame>>,
}

#[allow(clippy::too_many_arguments)]
fn text(kit: &mut Kit, x: f32, y: f32, w: f32, z: i32, role: TypeRole, weight: Option<Weight>, ink: Rgba, align: Align, s: &str) -> std::io::Result<Text> {
    let style = role_style(kit, role, weight, ink, align);
    Text::new(kit, Frame::new(x, y, w, kit.line(role)), z, style, s)
}

impl ClockSurface {
    pub fn new(kit: &mut Kit, home: &Home, z: i32) -> std::io::Result<Self> {
        let c = kit.tokens.extra(kit.mode).scrim_hide;
        let scrim = kit.ui.scene.shape(1920, 1080, z, plate::solid(c, 0.0), Props::at(0.0, 0.0));
        let ink = kit.ui.look.ink();
        let title = text(kit, COLUMN_X, 64.0, 600.0, z + 2, TypeRole::Title, Some(Weight::SemiBold), ink, Align::Left, "Clock")?;
        let labels = TABS.iter().map(|t| Label::Word((*t).into())).collect();
        let tab_y = 64.0 + kit.line(TypeRole::Title) + kit.space(4);
        let spec = segmented::Spec { labels, ask: segmented::Ask::Equal(560.0), role: TypeRole::Label, dimmed: false };
        let mut tabs = Segmented::new(kit, None, (COLUMN_X, tab_y), z + 2, spec)?;
        tabs.set(kit, segmented::State { chosen: Some(home.cpage.tab.index()), cursor: None, hover: None }, true)?;
        Ok(Self { _scrim: scrim, _title: title, tabs, parts: None, reported: None })
    }

    pub fn update(&mut self, kit: &mut Kit, engine: &mut Engine, home: &mut Home, z: i32) -> std::io::Result<()> {
        let page = &home.cpage;
        self.tabs.set(kit, segmented::State { chosen: Some(page.tab.index()), cursor: page.on_tabs.then_some(page.tab.index()), hover: None }, false)?;
        let items = home.clock_items();
        let twelve = home.twelve_hour();
        let key = shape_key(home, &items, twelve);
        if self.parts.as_ref().is_none_or(|p| p.key != key) {
            if let Some(p) = self.parts.take() {
                p.destroy(engine);
            }
            let top = self.tabs.frame().bottom() + kit.space(6);
            let parts = Parts::new(kit, engine, home, &items, twelve, top, z + 4, key)?;
            home.set_clock_frames(&parts.frames);
            self.reported = Some(parts.frames.clone());
            self.parts = Some(parts);
        }
        if let Some(p) = &mut self.parts {
            p.tick(kit, home, twelve);
            for b in &mut p.buttons {
                b.set_hover(kit, home.focus.hovered() == Some(b.id));
            }
        }
        Ok(())
    }

    /// When the words next change: the next second (or tenth of one, on the stopwatch), or minute on the alarms.
    pub fn due_at(&self, home: &Home, now: u64) -> Option<u64> {
        let tick = |ms: u64| now - now % ms + ms;
        match home.cpage.tab {
            Tab::Stopwatch => home.cpage.sw.since.map(|_| tick(100)),
            Tab::Timers => home.clock.timers.iter().any(|t| matches!(t.state, crate::schedule::TimerState::Running { .. })).then(|| tick(1000)),
            Tab::Alarms => home.clock.next.as_ref().map(|_| tick(60_000)),
        }
    }

    pub fn destroy(mut self, engine: &mut Engine) {
        if let Some(p) = self.parts.take() {
            p.destroy(engine);
        }
    }
}

fn shape_key(home: &Home, items: &[Item], twelve: bool) -> String {
    let d = &home.clock;
    let page = &home.cpage;
    let alarms: Vec<String> = d.alarms.iter().map(|a| format!("{}{}{}{}{}{}", a.id, a.hour, a.minute, a.days, a.on, a.label)).collect();
    let timers: Vec<String> = d.timers.iter().map(|t| format!("{}{}{}", t.id, t.label, matches!(t.state, crate::schedule::TimerState::Paused { .. }))).collect();
    format!("{:?}|{items:?}|{twelve}|{alarms:?}|{timers:?}|{}|{}", page.tab, page.sw.since.is_some(), page.sw.laps.len())
}

impl Parts {
    #[allow(clippy::too_many_arguments)]
    fn new(kit: &mut Kit, engine: &mut Engine, home: &Home, items: &[Item], twelve: bool, top: f32, z: i32, key: String) -> std::io::Result<Self> {
        let mut p = Parts { key, lifts: Vec::new(), buttons: Vec::new(), panes: Vec::new(), texts: Vec::new(), live: Vec::new(), frames: Vec::new() };
        match home.cpage.tab {
            Tab::Alarms => p.alarms(kit, engine, home, items, twelve, top, z)?,
            Tab::Timers => p.timers(kit, engine, home, items, top, z)?,
            Tab::Stopwatch => p.watch(kit, engine, home, top, z)?,
        }
        Ok(p)
    }

    #[allow(clippy::too_many_arguments)]
    fn button(&mut self, kit: &mut Kit, engine: &mut Engine, at: (f32, f32), w: Option<f32>, label: &str, selected: bool, z: i32) -> std::io::Result<Frame> {
        let (bw, bh) = (w.unwrap_or_else(|| Button::width_for(kit, label, false)), Button::height(kit));
        let frame = Frame::new(at.0, at.1, bw, bh);
        let id = Id(clock_page::ID + self.frames.len() as u32);
        let mut b = Button::new(kit, engine, Place { id, frame, region: CLOCK_REGION, scope: SCOPE_CLOCK, z }, Spec::new(label, Tone::Plain).selected(selected))?;
        b.show(kit, true);
        self.buttons.push(b);
        self.frames.push(frame);
        Ok(frame)
    }

    #[allow(clippy::too_many_arguments)]
    fn alarms(&mut self, kit: &mut Kit, engine: &mut Engine, home: &Home, items: &[Item], twelve: bool, top: f32, z: i32) -> std::io::Result<()> {
        let (ink, ink2) = (kit.ui.look.ink(), kit.ui.look.ink2());
        let (s3, s4, s5) = (kit.space(3), kit.space(4), kit.space(5));
        let next = text(kit, COLUMN_X, top, COLUMN_W, z, TypeRole::Body, None, ink2, Align::Left, &clock_page::next_line(&home.clock, home.now, twelve))?;
        self.live.push((Live::Next, next));
        let mut y = top + kit.line(TypeRole::Body) + s4;
        let row_h = (kit.line(TypeRole::Display) + 2.0 * s3).ceil();
        let switch_w = Button::width_for(kit, "Off", false).max(Button::width_for(kit, "On", false)) + s4;
        // a focused row grows about its centre: the gap holds what it grows into so it never covers its switch
        let main_w = (COLUMN_W - switch_w - s4) / kit.tokens.focus.tile_scale - s4;
        for item in items {
            match *item {
                Item::Alarm(i) => {
                    let a = &home.clock.alarms[i];
                    let frame = Frame::new(COLUMN_X, y, main_w, row_h);
                    let id = Id(clock_page::ID + self.frames.len() as u32);
                    let lift = Lift::new(kit, engine, id, frame, z, PaneKind::Card, kit.tokens.focus.tile_scale, 0.0, false)?;
                    lift.keep(kit, engine)?;
                    let scene = kit.ui.scene.clone();
                    let (time, ampm) = time_words(a.hour, a.minute, twelve);
                    let tink = if a.on { ink } else { ink2 };
                    let made = lift
                        .adopting(engine, &scene, || -> std::io::Result<Vec<Text>> {
                            let tw = width_of(kit, role_style(kit, TypeRole::Display, Some(Weight::SemiBold), tink, Align::Left), &time);
                            let mut v = vec![text(kit, s5, (row_h - kit.line(TypeRole::Display)) / 2.0, tw, z + 2, TypeRole::Display, Some(Weight::SemiBold), tink, Align::Left, &time)?];
                            let mut right = s5 + tw;
                            if !ampm.is_empty() {
                                let w = width_of(kit, role_style(kit, TypeRole::Body, None, ink2, Align::Left), ampm);
                                v.push(text(kit, right + s3, (row_h - kit.line(TypeRole::Body)) / 2.0 + kit.line(TypeRole::Body) * 0.2, w, z + 2, TypeRole::Body, None, ink2, Align::Left, ampm)?);
                                right += s3 + w;
                            }
                            let x = right + s5 * 2.0;
                            let w = (frame.w - x - s5).max(40.0);
                            let pair = kit.line(TypeRole::Body) + kit.line(TypeRole::Label);
                            let y0 = (row_h - pair) / 2.0;
                            v.push(text(kit, x, y0, w, z + 2, TypeRole::Body, None, tink, Align::Left, &a.label)?);
                            v.push(text(kit, x, y0 + kit.line(TypeRole::Body), w, z + 2, TypeRole::Label, None, ink2, Align::Left, &days_words(a.days))?);
                            Ok(v)
                        })
                        .ok_or_else(|| std::io::Error::other("the alarm row's group"))??;
                    self.texts.extend(made);
                    self.lifts.push(lift);
                    self.frames.push(frame);
                }
                Item::Switch(i) => {
                    let on = home.clock.alarms[i].on;
                    let bh = Button::height(kit);
                    self.button(kit, engine, (COLUMN_X + COLUMN_W - switch_w, y + (row_h - bh) / 2.0), Some(switch_w), if on { "On" } else { "Off" }, on, z + 2)?;
                    y += row_h + s3;
                }
                Item::NewAlarm => {
                    if home.clock.alarms.is_empty() {
                        let t = text(kit, COLUMN_X, y, COLUMN_W, z, TypeRole::Body, None, ink2, Align::Left, "No alarms yet")?;
                        self.texts.push(t);
                        y += kit.line(TypeRole::Body) + s4;
                    }
                    self.button(kit, engine, (COLUMN_X, y + s3), None, "New alarm", false, z + 2)?;
                }
                _ => {}
            }
        }
        Ok(())
    }

    fn timers(&mut self, kit: &mut Kit, engine: &mut Engine, home: &Home, items: &[Item], top: f32, z: i32) -> std::io::Result<()> {
        let (ink, ink2) = (kit.ui.look.ink(), kit.ui.look.ink2());
        let (s3, s4) = (kit.space(3), kit.space(4));
        let head = text(kit, COLUMN_X, top, COLUMN_W, z, TypeRole::Label, Some(Weight::SemiBold), ink2, Align::Left, "Start a timer")?;
        self.texts.push(head);
        let (mut x, mut y) = (COLUMN_X, top + kit.line(TypeRole::Label) + s3);
        let bh = Button::height(kit);
        for item in items {
            let label = match *item {
                Item::Preset(i) => PRESETS[i].0,
                Item::Custom => "Custom",
                _ => continue,
            };
            let w = Button::width_for(kit, label, false);
            if x + w > COLUMN_X + COLUMN_W {
                (x, y) = (COLUMN_X, y + bh + s3);
            }
            self.button(kit, engine, (x, y), Some(w), label, false, z + 2)?;
            x += w + s3;
        }
        y += bh + s4 * 2.0;
        let row_h = (kit.line(TypeRole::Title) + 2.0 * s3).max(bh + 2.0 * s3).ceil();
        let (pause_w, plus_w, cancel_w) = (Button::width_for(kit, "Pause", false).max(Button::width_for(kit, "Resume", false)), Button::width_for(kit, "+1 min", false), Button::width_for(kit, "Cancel", false));
        if home.clock.timers.is_empty() {
            let t = text(kit, COLUMN_X, y, COLUMN_W, z, TypeRole::Body, None, ink2, Align::Left, "No timers running")?;
            self.texts.push(t);
        }
        for item in items {
            let Item::Pause(i) = *item else { continue };
            let t = &home.clock.timers[i];
            let frame = Frame::new(COLUMN_X, y, COLUMN_W, row_h);
            self.panes.push(kit.ui.scene.glass(frame.w as u32, frame.h as u32, z, glass_of(kit, PaneKind::Card, frame.h, false, false), Props::at(frame.x, frame.y)));
            let (label, left) = clock_page::timer_words(t, home.now);
            let paused = matches!(t.state, crate::schedule::TimerState::Paused { .. });
            let lw = (frame.w - (pause_w + plus_w + cancel_w + 3.0 * s3 + 360.0)).max(80.0);
            let cd = text(kit, frame.x + s4, y + (row_h - kit.line(TypeRole::Title)) / 2.0, 240.0, z + 2, TypeRole::Title, Some(Weight::SemiBold), if paused { ink2 } else { ink }, Align::Left, &left)?;
            self.live.push((Live::Left(i), cd));
            let name = text(kit, frame.x + s4 + 260.0, y + (row_h - kit.line(TypeRole::Body)) / 2.0, lw, z + 2, TypeRole::Body, None, ink2, Align::Left, &label)?;
            self.texts.push(name);
            let by = y + (row_h - bh) / 2.0;
            let mut bx = frame.x + frame.w - s4 - cancel_w - plus_w - pause_w - 2.0 * s3;
            self.button(kit, engine, (bx, by), Some(pause_w), if paused { "Resume" } else { "Pause" }, false, z + 3)?;
            bx += pause_w + s3;
            self.button(kit, engine, (bx, by), Some(plus_w), "+1 min", false, z + 3)?;
            bx += plus_w + s3;
            self.button(kit, engine, (bx, by), Some(cancel_w), "Cancel", false, z + 3)?;
            y += row_h + s3;
        }
        Ok(())
    }

    fn watch(&mut self, kit: &mut Kit, engine: &mut Engine, home: &Home, top: f32, z: i32) -> std::io::Result<()> {
        let (ink, ink2) = (kit.ui.look.ink(), kit.ui.look.ink2());
        let (s3, s4) = (kit.space(3), kit.space(4));
        let big = text(kit, COLUMN_X, top + s4, COLUMN_W, z, TypeRole::Display, Some(Weight::SemiBold), ink, Align::Centre, &clock_page::watch_words(home.cpage.sw.elapsed(home.now)))?;
        self.live.push((Live::Watch, big));
        let y = top + s4 + kit.line(TypeRole::Display) + s4;
        let running = home.cpage.sw.since.is_some();
        let labels = [if running { "Stop" } else { "Start" }, "Lap", "Reset"];
        let widths: Vec<f32> = labels.iter().map(|l| Button::width_for(kit, l, false) + s4 * 2.0).collect();
        let total: f32 = widths.iter().sum::<f32>() + s3 * 2.0;
        let mut x = COLUMN_X + (COLUMN_W - total) / 2.0;
        for (l, w) in labels.iter().zip(&widths) {
            self.button(kit, engine, (x, y), Some(*w), l, false, z + 2)?;
            x += w + s3;
        }
        let laps = &home.cpage.sw.laps;
        let mut ly = y + Button::height(kit) + s4 * 2.0;
        for (n, at) in laps.iter().enumerate().rev().take(LAPS_SHOWN) {
            let prev = if n == 0 { 0 } else { laps[n - 1] };
            let line = format!("Lap {}   {}   +{}", n + 1, clock_page::watch_words(*at), clock_page::watch_words(at - prev));
            let t = text(kit, COLUMN_X, ly, COLUMN_W, z, TypeRole::Body, None, ink2, Align::Centre, &line)?;
            self.texts.push(t);
            ly += kit.line(TypeRole::Body) + s3;
        }
        Ok(())
    }

    /// Sets the words that follow the clock.
    fn tick(&mut self, kit: &mut Kit, home: &Home, twelve: bool) {
        for (what, t) in &mut self.live {
            let s = match what {
                Live::Next => clock_page::next_line(&home.clock, home.now, twelve),
                Live::Left(i) => home.clock.timers.get(*i).map(|t| clock_page::timer_words(t, home.now).1).unwrap_or_default(),
                Live::Watch => clock_page::watch_words(home.cpage.sw.elapsed(home.now)),
            };
            if t.text() != s {
                t.set(kit, &s);
            }
        }
    }

    fn destroy(self, engine: &mut Engine) {
        for b in self.buttons {
            b.destroy(engine);
        }
        for l in &self.lifts {
            engine.flow.drop_lift(l.id);
        }
    }
}
