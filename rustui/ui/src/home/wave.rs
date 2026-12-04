//! The wave that crosses Home as editing begins and ends: each widget (the dock as one piece) rises on Home's lift spring when the wave reaches it
//! and is let go a moment later, so a widget is one hump on one spring and the spring's retargeting keeps position and speed whatever interrupts it.
//! Entering, the wave travels outward from the held widget; leaving, it travels back in to the widget the focus lands on. This holds only the
//! schedule: the surface raises and lets go through the shared lift track.

use crate::kit::Id;

/// How long the wave takes to reach the farthest widget, and how long a widget stays raised before it is let go. A widget's own hump (the lift
/// spring settles in about 270 ms) is let go at 240 ms, once it is at its top, so the neighbour that the wave reaches a little later starts
/// rising before this one has gone down; the last widget is back at rest about 1.2 s after the first rose.
pub const SPREAD_MS: u64 = 680;
pub const HOLD_MS: u64 = 240;

/// How far a widget lifts in the wave: more than Home's focus does (3 % and 4 px), as the wave is to be seen from across the room without
/// the held widget's highlight beside it. The lit glass (rim, sheen, the deeper shadow) comes up with the same spring.
pub const CREST_SCALE: f32 = 1.045;
pub const CREST_RISE: f32 = 8.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// From the held widget out to the farthest (editing begins).
    Out,
    /// From the farthest in to the focused widget (editing ends).
    In,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Move {
    Up(Id),
    Down(Id),
}

#[derive(Clone, Copy)]
struct Crest {
    id: Id,
    rise: u64,
    fall: u64,
    /// 0 waiting, 1 raised, 2 let go.
    phase: u8,
}

pub struct Wave {
    start: u64,
    crests: Vec<Crest>,
}

impl Wave {
    /// A wave from `from` over `cards` (each with its centre) beginning at `now`.
    pub fn new(now: u64, way: Way, from: (f32, f32), cards: &[(Id, (f32, f32))]) -> Self {
        let far = |c: (f32, f32)| (c.0 - from.0).hypot(c.1 - from.1);
        // the nearest widget begins at once and the farthest SPREAD_MS later
        let nearest = cards.iter().map(|c| far(c.1)).fold(f32::MAX, f32::min);
        let farthest = cards.iter().map(|c| far(c.1)).fold(0.0, f32::max);
        let span = (farthest - nearest).max(1.0);
        let crests = cards
            .iter()
            .map(|&(id, c)| {
                let frac = (far(c) - nearest) / span;
                let rise = (SPREAD_MS as f32 * if way == Way::Out { frac } else { 1.0 - frac }).round() as u64;
                Crest { id, rise, fall: rise + HOLD_MS, phase: 0 }
            })
            .collect();
        Self { start: now, crests }
    }

    /// What the wave does at `now`: the widgets to raise and to let go, in the order the wave meets them.
    pub fn step(&mut self, now: u64) -> Vec<Move> {
        let age = now.saturating_sub(self.start);
        let mut moves = Vec::new();
        for c in &mut self.crests {
            if c.phase == 0 && age >= c.rise {
                // a step that comes after the whole hump has passed (a stalled frame) has nothing to show for it
                if age >= c.fall {
                    c.phase = 2;
                    continue;
                }
                c.phase = 1;
                moves.push(Move::Up(c.id));
            }
            if c.phase == 1 && age >= c.fall {
                c.phase = 2;
                moves.push(Move::Down(c.id));
            }
        }
        moves
    }

    /// The next time the wave has something to do, or `None` when every widget has been let go.
    pub fn due_at(&self) -> Option<u64> {
        self.crests.iter().filter_map(|c| [c.rise, c.fall].get(c.phase as usize).map(|t| self.start + t)).min()
    }

    /// Whether the wave still has `id` to raise or let go.
    pub fn pending(&self, id: Id) -> bool {
        self.crests.iter().any(|c| c.id == id && c.phase < 2)
    }

    /// The wave is over: another one (or nothing) takes its place. The widgets it holds raised, to be let go.
    pub fn cancel(self) -> Vec<Id> {
        self.crests.into_iter().filter(|c| c.phase == 1).map(|c| c.id).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row() -> Vec<(Id, (f32, f32))> {
        vec![(Id(1), (100.0, 0.0)), (Id(2), (400.0, 0.0)), (Id(3), (1000.0, 0.0))]
    }

    fn run(w: &mut Wave) -> Vec<(u64, Move)> {
        let mut out = Vec::new();
        let mut t = 0;
        while let Some(at) = w.due_at() {
            t = t.max(at);
            out.extend(w.step(t).into_iter().map(|m| (t, m)));
        }
        out
    }

    #[test]
    fn the_wave_travels_out_from_the_held_widget_and_in_towards_the_focused_one() {
        let ups = |way| run(&mut Wave::new(0, way, (0.0, 0.0), &row())).into_iter().filter_map(|(t, m)| if let Move::Up(id) = m { Some((id.0, t)) } else { None }).collect::<Vec<_>>();
        assert_eq!(ups(Way::Out), [(1, 0), (2, 227), (3, 680)]);
        assert_eq!(ups(Way::In), [(3, 0), (2, 453), (1, 680)]);
    }

    #[test]
    fn every_widget_is_raised_once_and_let_go_once_and_the_wave_ends_with_none_held() {
        let mut w = Wave::new(100, Way::Out, (0.0, 0.0), &row());
        let moves = run(&mut w);
        for id in [1, 2, 3] {
            let mine: Vec<_> = moves.iter().filter(|(_, m)| matches!(m, Move::Up(i) | Move::Down(i) if i.0 == id)).collect();
            assert!(matches!(mine.as_slice(), [(up, Move::Up(_)), (down, Move::Down(_))] if down - up == HOLD_MS));
        }
        assert_eq!(w.due_at(), None);
        assert!(w.cancel().is_empty(), "nothing is left raised");
    }

    #[test]
    fn a_wave_cut_short_lets_go_of_what_it_raised_and_nothing_else() {
        let mut w = Wave::new(0, Way::Out, (0.0, 0.0), &row());
        w.step(100);
        assert_eq!(w.cancel(), [Id(1)], "the first is raised, the others have not been reached");
        let mut w = Wave::new(0, Way::Out, (0.0, 0.0), &row());
        w.step(HOLD_MS);
        assert_eq!(w.cancel(), [Id(2)], "the first is let go and is not let go again, the second has been reached");
    }

    #[test]
    fn a_wave_over_one_widget_starts_at_once_and_a_stalled_step_raises_nothing_that_would_not_be_let_go_in_the_same_instant() {
        let mut w = Wave::new(0, Way::Out, (50.0, 0.0), &[(Id(7), (50.0, 0.0))]);
        assert_eq!(w.step(0), [Move::Up(Id(7))]);
        assert_eq!(w.step(5_000), [Move::Down(Id(7))]);
        let mut late = Wave::new(0, Way::Out, (0.0, 0.0), &row());
        assert!(late.step(5_000).is_empty() && late.due_at().is_none(), "a step that comes after every hump has passed raises nothing");
    }
}
