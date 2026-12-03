//! Things that glide to their new places (Nitin, 2 Dec: a move must feel like Apple's widgets): when a layout changes, every thing
//! whose box changed travels to its new box on the Home spring, from wherever it is and as fast as it is going, so a held key or a
//! drag that changes the layout again mid-flight retargets the glide and nothing jumps.
//!
//! - A thing is a **holder** group the caller makes (its content hangs under it, drawn around the holder's origin, which is the
//!   thing's *centre*) and a box. At rest the holder stands at the box's centre under its own parent.
//! - A glide takes the holder out for the time it travels: the holder hangs under a pooled wrapper bound to an x track, and is itself
//!   bound to a y track (and, for a box that changes size, a scale track). The tracks are the compositor's, as the flowing focus's
//!   ([`super::flow`]): it settles them at every refresh, so a glide costs this process nothing per frame, and a settle called
//!   again mid-flight takes the speed the track has (`Motion::settle` with no velocity).
//! - The pool is bounded by `cap` glides, so the compositor's 64 tracks are never taken: a thing that finds no glide free steals the
//!   one nearest its end, which lands at once. A thing that glides costs no layers; a glide costs one group, two tracks, and a third
//!   while a box changes size.
//! - A box that changes size glides its centre and scales by the geometric mean of its two sides, about the centre: the content is
//!   drawn at the new size and shown at the old one, growing or shrinking into it.
//! - One thing may be **carried** (a pointer holds it): it follows the point exactly, and the others glide around it. Let go, it
//!   settles into its box.
//! - Reduced motion jumps: the holder is posed at the new box and no track is used.

use super::flow::Spec;
use compositor_protocol::{Ease, GroupPose, PoseBinding, PoseProperties};
use ui::error::UiError;
use ui::geometry::Frame;
use ui::group::{Group, GroupId};
use ui::motion::{CancelPolicy, Motion, MotionBounds, MotionToken, Settle, Units};
use ui::scene::Scene;

/// A thing's name: the caller's, stable while the thing lives (a dock tile is its app, not its place).
pub type Key = u32;

/// How far a position track runs either way, in px: far beyond any screen.
const REACH: f32 = 8192.0;

/// A box whose mean side changes by less than this fraction keeps its scale.
const SAME_SIZE: f32 = 0.001;

struct Thing {
    key: Key,
    holder: Group,
    parent: Option<GroupId>,
    /// Where the thing is going, or stands.
    target: Frame,
    glide: Option<usize>,
    /// How opaque the holder is: it is the one group of the thing, so what fades it (a dimmed card) needs no group of its own.
    opacity: f32,
}

/// A wrapper at the thing's parent that carries its x, and the tracks that carry the holder's y and scale.
struct Glide {
    wrapper: Group,
    x: Motion,
    y: Motion,
    /// Made the first time a box changes size.
    scale: Option<Motion>,
    owner: Option<Key>,
}

pub struct Reflow {
    pub spec: Spec,
    scene: Scene,
    things: Vec<Thing>,
    pool: Vec<Glide>,
    cap: usize,
    carried: Option<Key>,
}

fn centre(f: Frame) -> (f32, f32) {
    (f.x + f.w / 2.0, f.y + f.h / 2.0)
}

/// How big a box is, for a scale between two: the geometric mean of its sides.
fn mean_side(f: Frame) -> f32 {
    (f.w * f.h).max(1.0).sqrt()
}

fn at_once() -> Settle {
    Settle::Timed(MotionToken { duration_ms: 0, ease: Ease::Linear })
}

impl Reflow {
    /// A pool of at most `cap` glides on `scene` (each takes two motion tracks, three while a box changes size; the compositor allows
    /// 64 in all, and the screen's focus and scrollers have theirs).
    pub fn new(scene: &Scene, spec: Spec, cap: usize) -> Self {
        Self { spec, scene: scene.clone(), things: Vec::new(), pool: Vec::new(), cap: cap.max(1), carried: None }
    }

    /// The time the screen shows what a request made now asks for.
    fn est(&self) -> u64 {
        self.scene.now_ns().saturating_add(self.scene.present_lead_ns())
    }

    fn thing(&self, key: Key) -> Option<usize> {
        self.things.iter().position(|t| t.key == key)
    }

    /// Makes `key` a thing: its `holder` hangs under `parent` and stands at the centre of `at`. A key that is a thing already is
    /// given the new holder and stands where `at` is.
    pub fn add(&mut self, key: Key, holder: Group, parent: Option<GroupId>, at: Frame) {
        self.remove(key);
        let (cx, cy) = centre(at);
        holder.set_pose(GroupPose::at(cx, cy));
        self.things.push(Thing { key, holder, parent, target: at, glide: None, opacity: 1.0 });
    }

    /// The holder of `key`, to hang what the thing is made of under it.
    pub fn holder(&self, key: Key) -> Option<&Group> {
        self.things.iter().find(|t| t.key == key).map(|t| &t.holder)
    }

    /// Fades the holder of `key` to `opacity`, wherever it is gliding.
    pub fn set_opacity(&mut self, key: Key, opacity: f32) {
        let Some(i) = self.thing(key) else { return };
        if self.things[i].opacity == opacity {
            return;
        }
        self.things[i].opacity = opacity;
        let (cx, cy) = centre(self.things[i].target);
        let pose = if self.things[i].glide.is_some() { GroupPose::IDENTITY } else { GroupPose::at(cx, cy) };
        self.things[i].holder.set_pose(GroupPose { opacity, ..pose });
    }

    /// Lets `key` go (its holder is the caller's to drop).
    pub fn remove(&mut self, key: Key) {
        let Some(i) = self.thing(key) else { return };
        if let Some(g) = self.things[i].glide {
            self.release(g, false);
        }
        self.things.remove(i);
        if self.carried == Some(key) {
            self.carried = None;
        }
    }

    pub fn has(&self, key: Key) -> bool {
        self.thing(key).is_some()
    }

    /// Where `key` is going, or stands.
    pub fn target(&self, key: Key) -> Option<Frame> {
        self.thing(key).map(|i| self.things[i].target)
    }

    /// The thing a hand holds, if any.
    pub fn carried(&self) -> Option<Key> {
        self.carried
    }

    /// Whether any thing is travelling.
    pub fn gliding(&self) -> bool {
        self.pool.iter().any(|g| g.owner.is_some())
    }

    /// How many things are travelling, for the budget.
    pub fn in_flight(&self) -> usize {
        self.pool.iter().filter(|g| g.owner.is_some()).count()
    }

    /// Whether everything has come to rest by the estimate at `at_ns`: no thing is carried and no track is still settling.
    pub fn settled_at(&self, at_ns: u64) -> bool {
        self.carried.is_none()
            && self.pool.iter().all(|g| g.owner.is_none() || (!g.x.is_settling_at(at_ns) && !g.y.is_settling_at(at_ns) && g.scale.as_ref().is_none_or(|s| !s.is_settling_at(at_ns))))
    }

    /// The box `key` shows at `at_ns`: its target when it stands, else where its tracks are (a scaled box keeps its centre).
    pub fn box_at(&self, key: Key, at_ns: u64) -> Option<Frame> {
        let t = &self.things[self.thing(key)?];
        let Some(g) = t.glide.map(|g| &self.pool[g]) else { return Some(t.target) };
        let scale = g.scale.as_ref().map_or(1.0, |s| s.value_at(at_ns));
        let (w, h) = (t.target.w * scale, t.target.h * scale);
        Some(Frame::new(g.x.value_at(at_ns) - w / 2.0, g.y.value_at(at_ns) - h / 2.0, w, h))
    }

    /// The speed of `key`'s centre by the estimate at `at_ns`, in px per second.
    pub fn velocity_at(&self, key: Key, at_ns: u64) -> (f32, f32) {
        let Some(g) = self.thing(key).and_then(|i| self.things[i].glide).map(|g| &self.pool[g]) else { return (0.0, 0.0) };
        (g.x.velocity_at(at_ns), g.y.velocity_at(at_ns))
    }

    /// Where every thing in `targets` goes: the ones whose box changed glide to it, from where they are. A thing that is carried
    /// only has its box noted; it settles into it when it is put down. Under reduced motion they jump.
    pub fn retarget(&mut self, targets: &[(Key, Frame)]) {
        for &(key, to) in targets {
            let Some(i) = self.thing(key) else { continue };
            if self.things[i].target == to {
                continue;
            }
            if self.carried == Some(key) {
                self.things[i].target = to;
                continue;
            }
            if self.spec.reduced {
                self.things[i].target = to;
                self.land(i);
                continue;
            }
            if self.glide(i, to).is_err() {
                self.things[i].target = to;
                self.land(i);
            }
        }
    }

    /// Puts the thing at index `i` at its box at once, out of any glide.
    fn land(&mut self, i: usize) {
        if let Some(g) = self.things[i].glide {
            self.release(g, true);
        } else {
            let (cx, cy) = centre(self.things[i].target);
            let o = self.things[i].opacity;
            self.things[i].holder.set_pose(GroupPose { opacity: o, ..GroupPose::at(cx, cy) });
        }
    }

    /// Starts or retargets the glide of the thing at index `i` toward `to`.
    fn glide(&mut self, i: usize, to: Frame) -> Result<(), UiError> {
        let g = self.take_glide(i)?;
        let settle = self.spec.settle();
        let was = self.things[i].target;
        self.things[i].target = to;
        let (cx, cy) = centre(to);
        let grow = (mean_side(was) / mean_side(to) - 1.0).abs() > SAME_SIZE;
        if grow {
            self.make_scale(g)?;
            self.bind_scale(g, i)?;
            let est = self.est();
            let glide = &self.pool[g];
            let s = glide.scale.as_ref().expect("made above");
            // what is drawn at the old target's size is shown at the new one's: the scale from here is relative to the new content
            let now = s.value_at(est) * mean_side(was) / mean_side(to);
            s.settle(Some(now), Some(0.0), at_once())?;
        }
        let glide = &self.pool[g];
        glide.x.settle(Some(cx), None, settle)?;
        glide.y.settle(Some(cy), None, settle)?;
        if let Some(s) = &glide.scale {
            s.settle(Some(1.0), None, settle)?;
        }
        Ok(())
    }

    /// The glide of the thing at index `i`, taking a free one for it (its tracks put at the thing's centre) when it has none.
    fn take_glide(&mut self, i: usize) -> Result<usize, UiError> {
        if let Some(g) = self.things[i].glide {
            return Ok(g);
        }
        let g = match self.pool.iter().position(|g| g.owner.is_none()) {
            Some(g) => g,
            None if self.pool.len() < self.cap => self.make_glide()?,
            None => self.steal(),
        };
        let (cx, cy) = centre(self.things[i].target);
        self.begin(g, i, cx, cy)?;
        Ok(g)
    }

    /// The glide nearest its end, let go where it stands, for the thing that has none.
    fn steal(&mut self) -> usize {
        let est = self.est();
        let mut best = (0, f32::MAX);
        for (n, g) in self.pool.iter().enumerate() {
            let Some(t) = g.owner.and_then(|k| self.thing(k)).map(|t| &self.things[t]) else { continue };
            let (cx, cy) = centre(t.target);
            let left = (g.x.value_at(est) - cx).abs() + (g.y.value_at(est) - cy).abs();
            if left < best.1 {
                best = (n, left);
            }
        }
        self.release(best.0, true);
        best.0
    }

    fn make_glide(&mut self) -> Result<usize, UiError> {
        let tracks = MotionBounds::range(-REACH, REACH, Units::Pixels);
        let x = self.scene.motion(0.0, tracks)?;
        let y = self.scene.motion(0.0, tracks)?;
        let wrapper = self.scene.group(None, GroupPose::IDENTITY)?;
        wrapper.bind(&x, PoseBinding { values: [0.0, 1.0], from: GroupPose::IDENTITY, to: GroupPose::at(1.0, 0.0), properties: PoseProperties::TRANSLATION })?;
        self.pool.push(Glide { wrapper, x, y, scale: None, owner: None });
        Ok(self.pool.len() - 1)
    }

    fn make_scale(&mut self, g: usize) -> Result<(), UiError> {
        if self.pool[g].scale.is_none() {
            self.pool[g].scale = Some(self.scene.motion(1.0, MotionBounds::range(0.0, 8.0, Units::Progress))?);
        }
        Ok(())
    }

    /// Takes glide `g` for the thing at index `i`, standing at (`cx`, `cy`): the tracks are put there before anything hangs from them,
    /// and the holder moves under the wrapper in the same commit as its bindings.
    fn begin(&mut self, g: usize, i: usize, cx: f32, cy: f32) -> Result<(), UiError> {
        let glide = &self.pool[g];
        glide.x.settle(Some(cx), Some(0.0), at_once())?;
        glide.y.settle(Some(cy), Some(0.0), at_once())?;
        if let Some(s) = &glide.scale {
            s.settle(Some(1.0), Some(0.0), at_once())?;
        }
        let t = &self.things[i];
        glide.wrapper.set_parent(t.parent, false)?;
        t.holder.set_parent(Some(glide.wrapper.id()), false)?;
        t.holder.set_pose(GroupPose { opacity: t.opacity, ..GroupPose::IDENTITY });
        t.holder.bind(&glide.y, PoseBinding { values: [0.0, 1.0], from: GroupPose::IDENTITY, to: GroupPose::at(0.0, 1.0), properties: PoseProperties::TRANSLATION })?;
        self.bind_scale(g, i)?;
        self.pool[g].owner = Some(self.things[i].key);
        self.things[i].glide = Some(g);
        Ok(())
    }

    /// Binds the holder's scale to the glide's scale track, once the glide has one.
    fn bind_scale(&self, g: usize, i: usize) -> Result<(), UiError> {
        let Some(s) = &self.pool[g].scale else { return Ok(()) };
        let one = GroupPose { scale: 1.0, ..GroupPose::IDENTITY };
        self.things[i].holder.bind(s, PoseBinding { values: [0.5, 1.5], from: GroupPose { scale: 0.5, ..one }, to: GroupPose { scale: 1.5, ..one }, properties: PoseProperties::SCALE })
    }

    /// Ends glide `g`: the holder goes back under its parent, standing at its box (`land`) or wherever its tracks were left at the end.
    fn release(&mut self, g: usize, stop: bool) {
        let Some(key) = self.pool[g].owner.take() else { return };
        let glide = &self.pool[g];
        if stop {
            for m in [Some(&glide.x), Some(&glide.y), glide.scale.as_ref()].into_iter().flatten() {
                let _ = m.cancel(CancelPolicy::Hold);
            }
        }
        if let Some(i) = self.thing(key) {
            let t = &mut self.things[i];
            t.glide = None;
            let (cx, cy) = centre(t.target);
            t.holder.unbind(PoseProperties::TRANSLATION.union(PoseProperties::SCALE));
            t.holder.set_pose(GroupPose { opacity: t.opacity, ..GroupPose::at(cx, cy) });
            let _ = t.holder.set_parent(t.parent, false);
        }
        let _ = glide.wrapper.set_parent(None, false);
    }

    /// Hands back the glides that have landed. Call after a frame.
    pub fn tidy(&mut self) {
        let est = self.est();
        for g in 0..self.pool.len() {
            let Some(key) = self.pool[g].owner else { continue };
            if self.carried == Some(key) {
                continue;
            }
            let glide = &self.pool[g];
            if !(glide.x.is_settling_at(est) || glide.y.is_settling_at(est) || glide.scale.as_ref().is_some_and(|m| m.is_settling_at(est))) {
                self.release(g, false);
            }
        }
    }

    /// A hand takes `key`: it is at `at` (the centre of its box under the pointer) and follows it with every call, and no glide moves
    /// it until [`Self::put_down`]. One thing is carried at a time; another taken puts the first down.
    pub fn carry(&mut self, key: Key, at: (f32, f32)) -> Result<(), UiError> {
        let Some(i) = self.thing(key) else { return Ok(()) };
        if let Some(other) = self.carried.filter(|k| *k != key) {
            self.put_down(other);
        }
        let i = self.thing(key).unwrap_or(i);
        self.take_glide(i).and_then(|g| {
            self.carried = Some(key);
            let glide = &self.pool[g];
            glide.x.settle(Some(at.0), Some(0.0), at_once())?;
            glide.y.settle(Some(at.1), Some(0.0), at_once())
        })
    }

    /// Lets go of the thing that is carried: it settles into its box from where the hand left it.
    pub fn put_down(&mut self, key: Key) {
        if self.carried != Some(key) {
            return;
        }
        self.carried = None;
        let Some(i) = self.thing(key) else { return };
        let to = self.things[i].target;
        let (cx, cy) = centre(to);
        if let Some(g) = self.things[i].glide {
            let settle = self.spec.settle();
            let glide = &self.pool[g];
            let _ = glide.x.settle(Some(cx), Some(0.0), settle);
            let _ = glide.y.settle(Some(cy), Some(0.0), settle);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::rc::Rc;

    const MS: u64 = 1_000_000;
    const FRAME_NS: u64 = 8_333_333;
    const LEAD: u64 = 8 * MS;

    struct Lab {
        _h: ui::testing::Harness,
        clock: Rc<Cell<u64>>,
        parent: Group,
        reflow: Reflow,
    }

    /// `n` things of 100 px in a row 120 px apart, each with a holder under a parent posed at (30, 40), on a clock the test moves.
    fn lab(spec: Spec, cap: usize, n: u32) -> Lab {
        let h = ui::testing::harness();
        let clock = Rc::new(Cell::new(1_000_000_000u64));
        let c = Rc::clone(&clock);
        h.ui.scene.set_clock(move || c.get(), LEAD);
        let parent = h.ui.scene.group(None, GroupPose::at(30.0, 40.0)).expect("a parent");
        let mut reflow = Reflow::new(&h.ui.scene, spec, cap);
        for k in 0..n {
            let holder = h.ui.scene.group(Some(parent.id()), GroupPose::IDENTITY).expect("a holder");
            reflow.add(k, holder, Some(parent.id()), slot(k));
        }
        Lab { _h: h, clock, parent, reflow }
    }

    fn slot(k: u32) -> Frame {
        Frame::new(120.0 * k as f32, 0.0, 100.0, 100.0)
    }

    impl Lab {
        fn advance(&self, ms: u64) {
            self.clock.set(self.clock.get() + ms * MS);
        }

        /// One refresh later: the shown time moves on and the glides that have landed are handed back.
        fn frame(&mut self) {
            self.advance(0);
            self.clock.set(self.clock.get() + FRAME_NS);
            self.reflow.tidy();
        }

        fn shown(&self) -> u64 {
            self.clock.get() + LEAD
        }

        /// Where `k`'s holder is drawn: its origin in the screen's space.
        fn drawn(&self, k: Key) -> (f32, f32) {
            let w = self.reflow.things[self.reflow.thing(k).expect("a thing")].holder.world_at(self.shown());
            w.transform.apply(0.0, 0.0)
        }
    }

    /// Gliding things are in the same place the box says at every frame: a thing moved from slot 0 to slot 2 is drawn between them, in
    /// order, and at its box once settled, with the glide handed back and the holder at rest under its parent.
    #[test]
    fn a_thing_glides_from_its_place_to_its_new_one_and_is_handed_back_at_rest() {
        let mut lab = lab(Spec::default(), 4, 3);
        let from = lab.drawn(0);
        assert_eq!(from, (30.0 + 50.0, 40.0 + 50.0));
        lab.reflow.retarget(&[(0, slot(2))]);
        assert_eq!(lab.reflow.in_flight(), 1);
        let mut last = from.0;
        let mut frames = 0;
        for f in 0..90 {
            lab.frame();
            let x = lab.drawn(0).0;
            assert!(x >= last - 0.01, "frame {f}: x never turns back");
            last = x;
            if lab.reflow.settled_at(lab.shown()) {
                break;
            }
            frames = f;
        }
        assert!(frames > 20 && frames < 60, "settles in well under half a second at 120 Hz: {frames} frames");
        lab.frame();
        assert_eq!(lab.drawn(0), (30.0 + 240.0 + 50.0, 40.0 + 50.0));
        assert_eq!(lab.reflow.in_flight(), 0, "the glide is handed back");
    }

    /// A retarget mid-flight takes the speed the thing has: its x goes on the way it went rather than stopping and starting.
    #[test]
    fn a_retarget_mid_flight_keeps_the_speed_the_thing_has() {
        let mut lab = lab(Spec::default(), 4, 3);
        lab.reflow.retarget(&[(0, slot(2))]);
        for _ in 0..12 {
            lab.frame();
        }
        let at = lab.shown();
        let before = lab.reflow.velocity_at(0, at);
        assert!(before.0 > 300.0, "it is travelling: {before:?}");
        let x = lab.reflow.box_at(0, at).expect("a box").x;
        lab.reflow.retarget(&[(0, slot(1))]);
        let after = lab.reflow.velocity_at(0, at);
        assert!((after.0 - before.0).abs() < before.0 * 0.02, "speed {before:?} -> {after:?}");
        assert!((lab.reflow.box_at(0, at).expect("a box").x - x).abs() < 0.01, "and it has not moved");
        for _ in 0..60 {
            lab.frame();
        }
        assert_eq!(lab.reflow.box_at(0, lab.shown()).expect("a box").x, 120.0);
    }

    /// A box that changes size scales about its centre between the old size and the new, and ends at the new one, while its centre
    /// goes where the new box's centre is.
    #[test]
    fn a_box_that_changes_size_scales_about_its_centre_and_lands_at_the_new_size() {
        let mut lab = lab(Spec::default(), 4, 2);
        let big = Frame::new(0.0, 0.0, 200.0, 200.0);
        lab.reflow.retarget(&[(0, big)]);
        let start = lab.reflow.box_at(0, lab.shown()).expect("a box");
        assert!((start.w - 100.0).abs() < 0.5 && (start.h - 100.0).abs() < 0.5, "it starts as big as it was: {start:?}");
        for _ in 0..12 {
            lab.frame();
        }
        let mid = lab.reflow.box_at(0, lab.shown()).expect("a box");
        assert!(mid.w > 105.0 && mid.w < 195.0, "mid-flight it is between the sizes: {mid:?}");
        let c = (mid.x + mid.w / 2.0, mid.y + mid.h / 2.0);
        assert!(c.0 > 50.0 && c.0 < 100.0 && (c.0 - c.1).abs() < 0.01, "the centre goes from (50, 50) to (100, 100) on the way: {c:?}");
        for _ in 0..70 {
            lab.frame();
        }
        lab.frame();
        assert_eq!(lab.reflow.box_at(0, lab.shown()), Some(big));
        assert_eq!(lab.reflow.in_flight(), 0);
    }

    /// The thing a hand carries follows the point at once, whatever the others do, and settles into its box when put down.
    #[test]
    fn the_carried_thing_follows_the_point_and_the_others_glide_around_it() {
        let mut lab = lab(Spec::default(), 4, 3);
        lab.reflow.carry(1, (500.0, 300.0)).expect("carried");
        assert_eq!(lab.reflow.carried(), Some(1));
        lab.frame();
        assert_eq!(lab.drawn(1), (530.0, 340.0), "under the point, in the parent's space");
        lab.reflow.retarget(&[(1, slot(2)), (2, slot(1))]);
        for _ in 0..60 {
            lab.frame();
        }
        assert_eq!(lab.drawn(1), (530.0, 340.0), "its own box changed and it stays under the hand");
        assert_eq!(lab.drawn(2), (30.0 + 120.0 + 50.0, 40.0 + 50.0), "the other took its place");
        assert!(!lab.reflow.settled_at(lab.shown()), "a thing in a hand is not at rest");
        lab.reflow.put_down(1);
        for _ in 0..80 {
            lab.frame();
        }
        lab.frame();
        assert_eq!(lab.drawn(1), (30.0 + 240.0 + 50.0, 40.0 + 50.0));
        assert!(lab.reflow.settled_at(lab.shown()));
    }

    /// Under reduced motion a changed layout is there at once, and no glide is taken.
    #[test]
    fn reduced_motion_jumps() {
        let mut lab = lab(Spec { reduced: true, ..Spec::default() }, 4, 3);
        lab.reflow.retarget(&[(0, slot(2)), (2, slot(0))]);
        assert_eq!(lab.reflow.in_flight(), 0);
        assert_eq!(lab.drawn(0), (30.0 + 240.0 + 50.0, 40.0 + 50.0));
        assert_eq!(lab.drawn(2), (30.0 + 50.0, 40.0 + 50.0));
        assert!(lab.reflow.settled_at(lab.shown()));
    }

    /// With more things moving than the pool holds, the one nearest its end lands at once and every thing still ends in its box.
    #[test]
    fn a_pool_that_is_full_lands_the_thing_nearest_its_end_and_every_thing_arrives() {
        let mut lab = lab(Spec::default(), 2, 4);
        lab.reflow.retarget(&[(0, slot(3))]);
        for _ in 0..10 {
            lab.frame();
        }
        lab.reflow.retarget(&[(1, slot(0)), (2, slot(1))]);
        assert!(lab.reflow.in_flight() <= 2);
        for _ in 0..90 {
            lab.frame();
        }
        lab.frame();
        for (k, to) in [(0, 3), (1, 0), (2, 1)] {
            assert_eq!(lab.drawn(k), (30.0 + 120.0 * to as f32 + 50.0, 40.0 + 50.0), "thing {k}");
        }
        assert_eq!(lab.reflow.in_flight(), 0);
        let _ = &lab.parent;
    }
}
