//! The live pictures of a [`Row::Thumbs`] of the editor's menus: each clock face or calendar design drawn by its own card, small, over the frame the
//! scaffold laid for it, so that what is chosen from is what will be on the dashboard (the time, the month and the next event are Home's own).
//!
//! A clock face is three layers and a calendar design two, so eight faces stay well under the frame's budget of layers. Every picture is still: it
//! is redrawn when the minute turns and moves only with the pop-up.
//!
//! The pictures of the Add widget sheet are the widgets themselves: each is the card Home draws, made at the size a new one is likely to get
//! ([`Home::add_box`]) and shown scaled down by a group, so that its words are laid out for the size they are read at and are never cut. A card is
//! glass with its content; the Smart home one has a state of its own ([`super::model::ADD_SMART`]) and its own range of ids and layer orders.

use super::calendar_card::{CalendarCard, Design};
use super::clock::civil;
use super::clock_card::{Clock, Face};
use super::model::ADD_SMART;
use super::popup::{Layout, Row, Spec, THUMB_INSET as INSET};
use super::surface::{Lift, Z_CARDS};
use super::widgets::{Content, PAD_SIDE, PAD_TOP, Pictures};
use crate::kit::pane::PaneKind;
use crate::kit::{Engine, Id, Kit};
use compositor_protocol::{GroupPose, Props};
use serde_json::Value;
use ui::geometry::Frame;
use ui::group::Group;

/// A row of pictures: its index in the spec, its id, the card each is of (if it has one) and the frames.
type Found<'a> = (usize, &'a str, Option<(f32, f32)>, &'a [Frame]);

/// The focus ids of the gallery's lifts, and the ids its Smart home card registers with the flow: ranges no card on Home uses.
const MINI_ID: u32 = 25_000;
const MINI_ITEM_IDS: u32 = 1_000;

/// One widget of the Add sheet: the card at its own size under a holder that scales it into its picture.
struct Mini {
    id: Id,
    _holder: Group,
    lift: Lift,
    content: Content,
    /// How far above Home's cards the card is drawn.
    dz: i32,
}

enum Picture {
    Clock(Box<Clock>),
    Calendar(Box<CalendarCard>),
    Card(Box<Mini>),
}

impl Mini {
    fn new(kit: &mut Kit, engine: &mut Engine, home: &super::Home, k: usize, f: Frame, z: i32) -> std::io::Result<Option<Self>> {
        let kind = super::grid::ADDABLE[k];
        let Some(b) = home.add_box(kind) else { return Ok(None) };
        let (w, h) = ((f.w - 2.0 * INSET).max(8.0), (f.h - 2.0 * INSET).max(8.0));
        let s = (w / b.w).min(h / b.h);
        let other = |e: ui::error::UiError| std::io::Error::other(format!("{e}"));
        let at = GroupPose { x: (f.x + f.w / 2.0).round(), y: (f.y + f.h / 2.0).round(), scale: s, ..GroupPose::IDENTITY };
        let holder = kit.ui.scene.group(None, at).map_err(other)?;
        let id = Id(MINI_ID + k as u32);
        let lift = Lift::in_group(kit, engine, holder.id(), id, Frame::new(-b.w / 2.0, -b.h / 2.0, b.w, b.h), z, PaneKind::Card, 1.0, 0.0, false)?;
        if kind == "onhome" {
            lift.keep(kit, engine)?;
        }
        let (cw, ch) = ((b.w - 2.0 * PAD_SIDE).max(10.0), (b.h - 2.0 * PAD_TOP).max(10.0));
        let scene = kit.ui.scene.clone();
        let made = lift.adopting(engine, &scene, || Content::new(kit, kind, cw, ch, z + 2, &home.theme, &Value::Null));
        let Some(content) = made else { return Ok(None) };
        let mut content = content?;
        content.show(Props::at(PAD_SIDE, PAD_TOP));
        Ok(Some(Self { id, _holder: holder, lift, content, dz: z - Z_CARDS }))
    }

    /// Brings the card up to `now`, as Home does its own.
    #[allow(clippy::too_many_arguments)]
    fn update(&mut self, kit: &mut Kit, engine: &mut Engine, pictures: &mut Pictures, home: &super::Home, now: u64, now_ns: u64) {
        let t = civil(now);
        match &mut self.content {
            Content::Clock(c) => c.tick(kit, &t, now, home.clock.next.as_ref().map(|n| n.1)),
            Content::Calendar(c) => c.tick(kit, &home.cal, now),
            Content::Weather(w) => {
                let twelve = home.theme.pointer("/clock/twelveHour").and_then(Value::as_bool) != Some(false);
                let scene = kit.ui.scene.clone();
                let _ = self.lift.adopting(engine, &scene, || {
                    w.set(kit, pictures, &home.weather, &home.weather_more, twelve, home.weather_look(""));
                    w.set_art(kit, &home.weather);
                });
            }
            Content::News(n) => n.set(kit, &home.news, 0, now),
            Content::OnHome(oh) => {
                let Some(smart) = home.smart_of(ADD_SMART) else { return };
                let mut cx = super::onhome::card::Cx { kit, engine, lift: &self.lift, pictures, stills: &home.stills, now_ms: now, now_ns, dz: self.dz, ids: MINI_ITEM_IDS };
                let view = super::onhome::card::View { smart, topic: &home.onhome, entered: false, notice: None, hold_ms: 0 };
                let _ = oh.sync(&mut cx, &view);
            }
            Content::Unknown(_) => {}
        }
    }

    fn release(mut self, engine: &mut Engine) {
        if let Content::OnHome(oh) = &mut self.content {
            oh.release(engine);
        }
        engine.flow.drop_lift(self.id);
    }
}

pub struct ThumbsSurface {
    /// The row of the spec the pictures are over, and the frames they were made for.
    row: usize,
    frames: Vec<Frame>,
    pictures: Vec<Picture>,
}

impl ThumbsSurface {
    /// The row of `spec` that has pictures to show, with their frames.
    fn row_of<'a>(spec: &'a Spec, lay: &'a Layout) -> Option<Found<'a>> {
        let i = spec.rows.iter().position(|r| matches!(r, Row::Thumbs { .. }))?;
        let Row::Thumbs { id, labels, like, .. } = &spec.rows[i] else { return None };
        let at = &lay.rows[i];
        (at.vis == super::popup::Vis::Whole).then(|| (i, id.as_str(), *like, &at.extra[1..=labels.len()]))
    }

    pub fn is_for(&self, spec: &Spec, lay: &Layout) -> bool {
        Self::row_of(spec, lay).is_some_and(|(i, _, _, frames)| i == self.row && frames == self.frames)
    }

    /// The pictures over the pop-up laid out as `lay`, if it has a row of them.
    pub fn new(kit: &mut Kit, engine: &mut Engine, home: &super::Home, spec: &Spec, lay: &Layout, z: i32) -> std::io::Result<Option<Self>> {
        let theme = &home.theme;
        let Some((row, id, like, frames)) = Self::row_of(spec, lay) else { return Ok(None) };
        let mut pictures = Vec::with_capacity(frames.len());
        for (k, f) in frames.iter().enumerate() {
            let (w, h) = ((f.w - 2.0 * INSET).max(8.0), (f.h - 2.0 * INSET).max(8.0));
            let picture = match id {
                "widget" => match Mini::new(kit, engine, home, k, *f, z)? {
                    Some(m) => Picture::Card(Box::new(m)),
                    None => continue,
                },
                // the card the picture is of, in the picture's proportions
                "style" | "design" => {
                    let like = like.map_or((w, h), |(cw, _)| (cw, cw * h / w));
                    if id == "style" {
                        Picture::Clock(Box::new(Clock::preview(kit, w, h, z, theme, Face::ALL[k], like)?))
                    } else {
                        Picture::Calendar(Box::new(CalendarCard::preview(kit, w, h, z, theme, Design::ALL[k], like)?))
                    }
                }
                _ => unreachable!("no other row of pictures has a card of its own"),
            };
            pictures.push(picture);
        }
        let mut s = Self { row, frames: frames.to_vec(), pictures };
        for (p, f) in s.pictures.iter_mut().zip(frames) {
            let at = Props::at(f.x + INSET, f.y + INSET);
            match p {
                Picture::Clock(c) => c.show(at),
                Picture::Calendar(c) => c.show(at),
                Picture::Card(_) => {}
            }
        }
        Ok(Some(s))
    }

    /// Brings the pictures up to `now` (ms since the epoch).
    pub fn update(&mut self, kit: &mut Kit, engine: &mut Engine, pictures: &mut Pictures, home: &super::Home, now: u64, now_ns: u64) {
        let t = civil(now);
        for p in &mut self.pictures {
            match p {
                Picture::Card(m) => m.update(kit, engine, pictures, home, now, now_ns),
                Picture::Clock(c) => c.tick(kit, &t, now, home.clock.next.as_ref().map(|n| n.1)),
                Picture::Calendar(c) => c.tick(kit, &home.cal, now),
            }
        }
    }
}

impl ThumbsSurface {
    /// The pictures are put away: the lifts the cards of the Add sheet made leave the flow.
    pub fn release(self, engine: &mut Engine) {
        for p in self.pictures {
            if let Picture::Card(m) = p {
                m.release(engine);
            }
        }
    }
}
