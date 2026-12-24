//! What pets stand on (PLAN §1.3): the bottom of each monitor's work area,
//! and the top edges of windows where no other window covers them. Pets walk
//! along these ledges, fall off their ends, land on the highest one below
//! and ride along when a window moves.
//!
//! Pure: the platform layer lists monitors and windows; everything here is
//! in physical pixels, y down.

use crate::motion::Area;

/// A window as the platform sees it, in front-to-back order.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Win {
    pub id: u64,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// What a ledge belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Support {
    /// The bottom of monitor `n`'s work area.
    Floor(usize),
    /// The top edge of a window.
    Window(u64),
    /// Something put on the desktop to stand on: the owl's branch.
    Perch(u32),
    /// The bottom edge of a window, held on to from below (see
    /// [`crate::hold`]).
    Under(u64),
    /// The side of a window, held on to as a tree trunk: its right one, or
    /// its left.
    Side(u64, bool),
}

impl Support {
    /// The window it belongs to, if it does.
    pub fn window(self) -> Option<u64> {
        match self {
            Support::Window(id) | Support::Under(id) | Support::Side(id, _) => Some(id),
            Support::Floor(_) | Support::Perch(_) => None,
        }
    }
}

/// A stretch of a window's edge to hold on to, from `a` to `b` along it
/// (x along its bottom, y down its side), at `at` (that bottom's y, that
/// side's x).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Edge {
    pub on: Support,
    pub at: f32,
    pub a: f32,
    pub b: f32,
}

/// A stretch of edge a pet can stand on: feet at `y`, from `x0` to `x1`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ledge {
    pub y: f32,
    pub x0: f32,
    pub x1: f32,
    pub on: Support,
}

impl Ledge {
    pub fn holds(&self, x: f32) -> bool {
        x >= self.x0 && x <= self.x1
    }
}

/// Ledges narrower than this are not worth standing on.
const MIN_LEDGE: f32 = 24.0;
/// Two ledges this close in height are one walkable surface.
const SAME_HEIGHT: f32 = 2.0;
/// Holding on, the feet may be this far off the edge, pixels.
const GRIP_NEAR: f32 = 6.0;

#[derive(Clone, Debug, Default)]
pub struct Terrain {
    floors: Vec<Area>,
    windows: Vec<Win>,
    ledges: Vec<Ledge>,
}

impl Terrain {
    /// Just the floor of one work area (no windows).
    pub fn flat(area: Area) -> Self {
        Self::new(vec![area], &[], 0.0)
    }

    /// `floors`: each monitor's work area. `windows`: front to back, the
    /// pets' own excluded. A window's top edge counts where nothing in front
    /// covers it and there is `headroom` above it inside a work area (a
    /// maximised window's top is not a ledge).
    pub fn new(floors: Vec<Area>, windows: &[Win], headroom: f32) -> Self {
        let mut ledges: Vec<Ledge> = floors
            .iter()
            .enumerate()
            .map(|(i, a)| Ledge {
                y: a.y + a.h,
                x0: a.x,
                x1: a.x + a.w,
                on: Support::Floor(i),
            })
            .collect();
        for (i, w) in windows.iter().enumerate() {
            let y = w.y;
            // Where the edge is inside a work area, with room above it.
            let mut spans: Vec<(f32, f32)> = floors
                .iter()
                .filter(|a| y - headroom >= a.y && y < a.y + a.h)
                .map(|a| (w.x.max(a.x), (w.x + w.w).min(a.x + a.w)))
                .filter(|(a, b)| b > a)
                .collect();
            // Minus what windows in front cover at that height.
            for front in &windows[..i] {
                if front.y <= y && front.y + front.h > y {
                    spans = cut(&spans, front.x, front.x + front.w);
                }
            }
            ledges.extend(
                spans
                    .into_iter()
                    .filter(|(a, b)| b - a >= MIN_LEDGE)
                    .map(|(x0, x1)| Ledge {
                        y,
                        x0,
                        x1,
                        on: Support::Window(w.id),
                    }),
            );
        }
        Self {
            floors,
            windows: windows.to_vec(),
            ledges,
        }
    }

    /// The same desktop with a perch on it too (the owl's branch), from
    /// `x0` to `x1` at height `y`.
    pub fn with_perch(mut self, id: u32, y: f32, x0: f32, x1: f32) -> Self {
        self.ledges.push(Ledge {
            y,
            x0,
            x1,
            on: Support::Perch(id),
        });
        self
    }

    pub fn ledges(&self) -> &[Ledge] {
        &self.ledges
    }

    pub fn window(&self, id: u64) -> Option<Win> {
        self.windows.iter().find(|w| w.id == id).copied()
    }

    /// Left and right of everything walkable.
    pub fn bounds(&self) -> (f32, f32) {
        let l = self.floors.iter().map(|a| a.x).fold(f32::MAX, f32::min);
        let r = self
            .floors
            .iter()
            .map(|a| a.x + a.w)
            .fold(f32::MIN, f32::max);
        if l <= r { (l, r) } else { (0.0, 0.0) }
    }

    /// Is `x` over some monitor?
    pub fn over_screen(&self, x: f32) -> bool {
        self.floors.iter().any(|a| x >= a.x && x <= a.x + a.w)
    }

    /// The stretch of monitors side by side with no gap between them that
    /// `x` is over, left to right: as far as anything can walk from there.
    pub fn span_at(&self, x: f32) -> Option<(f32, f32)> {
        let mut spans: Vec<(f32, f32)> = self.floors.iter().map(|a| (a.x, a.x + a.w)).collect();
        spans.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut merged: Vec<(f32, f32)> = Vec::new();
        for (a, b) in spans {
            match merged.last_mut() {
                Some(last) if a <= last.1 + 1.0 => last.1 = last.1.max(b),
                _ => merged.push((a, b)),
            }
        }
        merged.into_iter().find(|&(a, b)| x >= a && x <= b)
    }

    /// The ledge belonging to `on` that holds `x`, if any.
    pub fn ledge_on(&self, on: Support, x: f32) -> Option<Ledge> {
        self.ledges
            .iter()
            .find(|l| l.on == on && l.holds(x))
            .copied()
    }

    /// Any ledge at height `y` (give or take a couple of pixels) holding
    /// `x`: walking from one window onto the next at the same height, or
    /// across monitors.
    pub fn ledge_level(&self, x: f32, y: f32) -> Option<Ledge> {
        self.ledges
            .iter()
            .filter(|l| l.holds(x) && (l.y - y).abs() <= SAME_HEIGHT)
            .min_by(|a, b| (a.y - y).abs().total_cmp(&(b.y - y).abs()))
            .copied()
    }

    /// The first ledge feet at `x` cross falling from `y0` down to `y1`.
    pub fn landing(&self, x: f32, y0: f32, y1: f32) -> Option<Ledge> {
        self.ledges
            .iter()
            .filter(|l| l.holds(x) && l.y >= y0 && l.y <= y1)
            .min_by(|a, b| a.y.total_cmp(&b.y))
            .copied()
    }

    /// The floor under `x`, or the nearest one: where a pet ends up if it
    /// somehow falls past everything.
    pub fn floor_under(&self, x: f32) -> Option<Ledge> {
        self.ledges
            .iter()
            .filter(|l| matches!(l.on, Support::Floor(_)))
            .min_by(|a, b| {
                let d = |l: &Ledge| (l.x0 - x).max(x - l.x1).max(0.0);
                d(a).total_cmp(&d(b))
            })
            .copied()
    }

    /// The bottom edges of windows with nothing in front of them and `room`
    /// pixels free under them inside the work area.
    pub fn undersides(&self, room: f32) -> Vec<Edge> {
        let mut edges = Vec::new();
        for (i, w) in self.windows.iter().enumerate() {
            let y = w.y + w.h;
            let mut spans: Vec<(f32, f32)> = (self.floors.iter())
                .filter(|a| y > a.y && y + room <= a.y + a.h)
                .map(|a| (w.x.max(a.x), (w.x + w.w).min(a.x + a.w)))
                .filter(|(a, b)| b > a)
                .collect();
            for front in &self.windows[..i] {
                if front.y < y && front.y + front.h > y {
                    spans = cut(&spans, front.x, front.x + front.w);
                }
            }
            let on = Support::Under(w.id);
            edges.extend(spans.into_iter().map(|(a, b)| Edge { on, at: y, a, b }));
        }
        edges
    }

    /// The sides of windows with nothing in front of them and `room`
    /// pixels free beside them inside the work area.
    pub fn sides(&self, room: f32) -> Vec<Edge> {
        let mut edges = Vec::new();
        for (i, w) in self.windows.iter().enumerate() {
            for right in [false, true] {
                let x = if right { w.x + w.w } else { w.x };
                let mut spans: Vec<(f32, f32)> = (self.floors.iter())
                    .filter(|a| {
                        let out = if right { x + room } else { x - room };
                        x >= a.x && x <= a.x + a.w && out >= a.x && out <= a.x + a.w
                    })
                    .map(|a| (w.y.max(a.y), (w.y + w.h).min(a.y + a.h)))
                    .filter(|(a, b)| b > a)
                    .collect();
                // (One lying up against it is in the way too.)
                for front in &self.windows[..i] {
                    if front.x <= x && front.x + front.w >= x {
                        spans = cut(&spans, front.y, front.y + front.h);
                    }
                }
                let on = Support::Side(w.id, right);
                edges.extend(spans.into_iter().map(|(a, b)| Edge { on, at: x, a, b }));
            }
        }
        edges
    }

    /// Feet at (`x`, `y`) still have hold of `on` (whatever has come in
    /// front of it since).
    pub fn grips(&self, on: Support, (x, y): (f32, f32)) -> bool {
        let near = |d: f32| d.abs() <= GRIP_NEAR;
        match on {
            Support::Under(id) => {
                (self.window(id)).is_some_and(|w| near(y - w.y - w.h) && x >= w.x && x <= w.x + w.w)
            }
            Support::Side(id, right) => self.window(id).is_some_and(|w| {
                let side = if right { w.x + w.w } else { w.x };
                near(x - side) && y >= w.y && y <= w.y + w.h
            }),
            _ => (self.ledge_on(on, x)).is_some_and(|l| near(y - l.y)),
        }
    }

    /// The top of a window to line up on: the nearest stretch at least
    /// `wide`, level with feet at (`x`, `y`) or up to `high` pixels above
    /// them, no more than `aside` to one side. And the x on it nearest `x`
    /// with half of `wide` to either side.
    pub fn top_for_a_row(
        &self,
        (x, y): (f32, f32),
        wide: f32,
        high: f32,
        aside: f32,
    ) -> Option<(Ledge, f32)> {
        self.ledges
            .iter()
            .filter(|l| matches!(l.on, Support::Window(_)) && l.x1 - l.x0 >= wide)
            .filter(|l| y - l.y >= -SAME_HEIGHT && y - l.y <= high)
            .map(|l| (*l, x.clamp(l.x0 + 0.5 * wide, l.x1 - 0.5 * wide)))
            .filter(|(_, at)| (at - x).abs() <= aside)
            .min_by(|a, b| {
                let far = |(l, at): &(Ledge, f32)| (at - x).hypot(l.y - y);
                far(a).total_cmp(&far(b))
            })
    }

    /// The nearest ledge above feet at (`x`, `y`) that a pet could hop up
    /// onto: between `low` and `high` pixels higher, within `reach` sideways.
    /// Returns the ledge and the x to land at.
    pub fn ledge_above(
        &self,
        x: f32,
        y: f32,
        low: f32,
        high: f32,
        reach: f32,
    ) -> Option<(Ledge, f32)> {
        self.ledges
            .iter()
            .filter(|l| matches!(l.on, Support::Window(_)))
            .filter(|l| y - l.y >= low && y - l.y <= high)
            .filter_map(|l| {
                // Land a little way in from the near end.
                let margin = ((l.x1 - l.x0) / 2.0).min(40.0);
                let at = x.clamp(l.x0 + margin, l.x1 - margin);
                ((at - x).abs() <= reach).then_some((*l, at))
            })
            .min_by(|a, b| (a.1 - x).abs().total_cmp(&(b.1 - x).abs()))
    }
}

/// `spans` minus the interval `[a, b]`.
fn cut(spans: &[(f32, f32)], a: f32, b: f32) -> Vec<(f32, f32)> {
    let mut out = Vec::new();
    for &(x0, x1) in spans {
        if b <= x0 || a >= x1 {
            out.push((x0, x1));
            continue;
        }
        if a > x0 {
            out.push((x0, a));
        }
        if b < x1 {
            out.push((b, x1));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Area = Area {
        x: 0.0,
        y: 0.0,
        w: 1920.0,
        h: 1032.0,
    };

    fn win(id: u64, x: f32, y: f32, w: f32, h: f32) -> Win {
        Win { id, x, y, w, h }
    }

    #[test]
    fn a_window_top_is_a_ledge_where_nothing_covers_it() {
        // Window 2 behind window 1, which covers its middle.
        let t = Terrain::new(
            vec![SCREEN],
            &[
                win(1, 600.0, 300.0, 400.0, 500.0),
                win(2, 400.0, 400.0, 800.0, 300.0),
            ],
            200.0,
        );
        let on2: Vec<(f32, f32)> = t
            .ledges()
            .iter()
            .filter(|l| l.on == Support::Window(2))
            .map(|l| (l.x0, l.x1))
            .collect();
        assert_eq!(on2, vec![(400.0, 600.0), (1000.0, 1200.0)]);
        assert!(t.ledge_on(Support::Window(1), 800.0).is_some());
        assert!(t.ledge_on(Support::Floor(0), 10.0).is_some());
    }

    #[test]
    fn a_row_lines_up_on_the_nearest_top_that_is_wide_enough() {
        let win = |id, x, y, w| Win {
            id,
            x,
            y,
            w,
            h: 200.0,
        };
        let floor = Area {
            x: 0.0,
            y: 0.0,
            w: 1920.0,
            h: 1040.0,
        };
        // One near but narrow, one wide, one too high up.
        let t = Terrain::new(
            vec![floor],
            &[
                win(1, 300.0, 800.0, 120.0),
                win(2, 600.0, 700.0, 500.0),
                win(3, 200.0, 200.0, 300.0),
            ],
            100.0,
        );
        let top = |x, wide| t.top_for_a_row((x, 1040.0), wide, 600.0, 500.0);
        let (l, at) = top(350.0, 250.0).expect("the wide one");
        assert_eq!((l.on, at), (Support::Window(2), 725.0));
        assert_eq!(top(350.0, 100.0).map(|t| t.0.on), Some(Support::Window(1)));
        assert_eq!(top(350.0, 501.0), None, "none wide enough");
        assert_eq!(top(50.0, 250.0), None, "too far to one side");
        // Up there already, it stays on that one.
        let up = t.top_for_a_row((900.0, 700.0), 250.0, 600.0, 500.0);
        assert_eq!(
            up.map(|(l, at)| (l.on, at)),
            Some((Support::Window(2), 900.0))
        );
    }

    #[test]
    fn a_maximised_window_top_is_no_ledge() {
        let t = Terrain::new(vec![SCREEN], &[win(1, 0.0, 0.0, 1920.0, 1032.0)], 200.0);
        assert!(t.ledge_on(Support::Window(1), 900.0).is_none());
    }

    #[test]
    fn falling_lands_on_the_first_ledge_below() {
        let t = Terrain::new(
            vec![SCREEN],
            &[
                win(1, 100.0, 500.0, 400.0, 300.0),
                win(2, 100.0, 700.0, 400.0, 200.0),
            ],
            200.0,
        );
        let l = t.landing(300.0, 200.0, 2000.0).unwrap();
        assert_eq!(l.on, Support::Window(1));
        // Already below window 1: window 2 is covered there, so the floor.
        let l = t.landing(300.0, 600.0, 2000.0).unwrap();
        assert_eq!(l.on, Support::Floor(0));
    }

    #[test]
    fn a_window_has_edges_to_hold_on_to_where_nothing_is_in_front() {
        // Window 1 in front, over window 2's bottom right corner.
        let t = Terrain::new(
            vec![SCREEN],
            &[
                win(1, 900.0, 500.0, 400.0, 300.0),
                win(2, 400.0, 200.0, 700.0, 400.0),
            ],
            200.0,
        );
        let under: Vec<Edge> = (t.undersides(200.0).into_iter())
            .filter(|e| e.on == Support::Under(2))
            .collect();
        assert_eq!(under.len(), 1);
        assert_eq!((under[0].at, under[0].a, under[0].b), (600.0, 400.0, 900.0));
        let side = |right: bool| {
            let sides = t.sides(150.0);
            let e = sides.iter().find(|e| e.on == Support::Side(2, right));
            e.map(|e| (e.at, e.a, e.b))
        };
        assert_eq!(side(false), Some((400.0, 200.0, 600.0)));
        assert_eq!(side(true), Some((1100.0, 200.0, 500.0)));
        // No room below, or beside it.
        assert!(t.undersides(450.0).is_empty());
        assert!((t.sides(450.0).iter()).all(|e| e.on != Support::Side(2, false)));
        assert!(t.grips(Support::Under(2), (500.0, 603.0)));
        assert!(!t.grips(Support::Under(2), (500.0, 620.0)));
        assert!(t.grips(Support::Side(2, false), (399.0, 300.0)));
        assert!(!t.grips(Support::Side(2, false), (399.0, 700.0)));
        assert!(!t.grips(Support::Side(3, false), (399.0, 300.0)));
        assert!(t.grips(Support::Floor(0), (399.0, 1032.0)));
    }

    #[test]
    fn a_maximised_window_has_no_edge_to_hold_on_to() {
        let t = Terrain::new(vec![SCREEN], &[win(1, 0.0, 0.0, 1920.0, 1032.0)], 200.0);
        assert!(t.undersides(100.0).is_empty() && t.sides(100.0).is_empty());
    }

    #[test]
    fn two_monitors_side_by_side_are_one_walk() {
        let right = Area {
            x: 1920.0,
            ..SCREEN
        };
        let t = Terrain::new(vec![SCREEN, right], &[], 0.0);
        assert_eq!(t.bounds(), (0.0, 3840.0));
        let l = t.ledge_level(2500.0, 1032.0).unwrap();
        assert_eq!(l.on, Support::Floor(1));
    }

    #[test]
    fn hopping_up_finds_a_low_window_nearby() {
        let t = Terrain::new(vec![SCREEN], &[win(1, 700.0, 880.0, 500.0, 200.0)], 200.0);
        let (l, x) = t.ledge_above(650.0, 1032.0, 40.0, 260.0, 200.0).unwrap();
        assert_eq!(l.on, Support::Window(1));
        assert!(x > 700.0 && x < 800.0, "{x}");
        assert!(t.ledge_above(100.0, 1032.0, 40.0, 260.0, 200.0).is_none());
    }
}
