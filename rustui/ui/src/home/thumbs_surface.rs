//! The live pictures of a [`Row::Thumbs`] of the editor's menus: each clock face or calendar design drawn by its own card, small, over the frame the
//! scaffold laid for it, so that what is chosen from is what will be on the dashboard (the time, the month and the next event are Home's own).
//!
//! A clock face is three layers and a calendar design two, so eight faces stay well under the frame's budget of layers. Every picture is still: it
//! is redrawn when the minute turns and moves only with the pop-up.

use super::calendar_card::{CalendarCard, Design};
use super::clock::civil;
use super::clock_card::{Clock, Face};
use super::popup::{Layout, Row, Spec};
use crate::kit::Kit;
use compositor_protocol::Props;
use serde_json::Value;
use ui::geometry::Frame;

/// The room between a picture's edge and the card drawn in it, as a card's own content has from its glass.
const INSET: f32 = 8.0;

enum Picture {
    Clock(Box<Clock>),
    Calendar(Box<CalendarCard>),
}

pub struct ThumbsSurface {
    /// The row of the spec the pictures are over, and the frames they were made for.
    row: usize,
    frames: Vec<Frame>,
    pictures: Vec<Picture>,
}

impl ThumbsSurface {
    /// The row of `spec` that has pictures to show, with their frames.
    fn row_of<'a>(spec: &'a Spec, lay: &'a Layout) -> Option<(usize, &'a str, &'a [Frame])> {
        let i = spec.rows.iter().position(|r| matches!(r, Row::Thumbs { .. }))?;
        let Row::Thumbs { id, labels, .. } = &spec.rows[i] else { return None };
        let at = &lay.rows[i];
        (at.vis == super::popup::Vis::Whole).then(|| (i, id.as_str(), &at.extra[1..=labels.len()]))
    }

    pub fn is_for(&self, spec: &Spec, lay: &Layout) -> bool {
        Self::row_of(spec, lay).is_some_and(|(i, _, frames)| i == self.row && frames == self.frames)
    }

    /// The pictures over the pop-up laid out as `lay`, if it has a row of them.
    pub fn new(kit: &mut Kit, theme: &Value, spec: &Spec, lay: &Layout, z: i32) -> std::io::Result<Option<Self>> {
        let Some((row, id, frames)) = Self::row_of(spec, lay) else { return Ok(None) };
        let mut pictures = Vec::with_capacity(frames.len());
        for (k, f) in frames.iter().enumerate() {
            let (w, h) = ((f.w - 2.0 * INSET).max(8.0), (f.h - 2.0 * INSET).max(8.0));
            let picture = match id {
                "style" => Picture::Clock(Box::new(Clock::preview(kit, w, h, z, theme, Face::ALL[k])?)),
                _ => Picture::Calendar(Box::new(CalendarCard::preview(kit, w, h, z, theme, Design::ALL[k])?)),
            };
            pictures.push(picture);
        }
        let mut s = Self { row, frames: frames.to_vec(), pictures };
        for (p, f) in s.pictures.iter_mut().zip(frames) {
            let at = Props::at(f.x + INSET, f.y + INSET);
            match p {
                Picture::Clock(c) => c.show(at),
                Picture::Calendar(c) => c.show(at),
            }
        }
        Ok(Some(s))
    }

    /// Brings the pictures up to `now` (ms since the epoch).
    pub fn update(&mut self, kit: &mut Kit, home: &super::Home, now: u64) {
        let t = civil(now);
        for p in &mut self.pictures {
            match p {
                Picture::Clock(c) => c.tick(kit, &t, now, home.clock.next.as_ref().map(|n| n.1)),
                Picture::Calendar(c) => c.tick(kit, &home.cal, now),
            }
        }
    }
}
