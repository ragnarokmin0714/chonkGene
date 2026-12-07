//! Turning the settings preview's pet round, 360° (PLAN §8, the red panda
//! one-to-one and the settings batch, step 4): dragged sideways it turns
//! with the mouse and, let go, eases back to how it stands; 「轉一圈」
//! turns it once round, slowly. With 「固定視角」 on (Roger's thirty-seventh
//! pass: 「旋轉時，我希望可以有固定視角功能，且可戳它」) it stays turned
//! where it was let go, and once round it stops where it began.

/// Degrees a pixel dragged turns the pet: the preview's width (240 px)
/// about once round.
pub const DEG_PER_PX: f32 = 1.5;

/// Seconds 「轉一圈」 takes.
pub const SPIN_SECS: f32 = 4.0;

/// How quickly it eases back when let go (a critically damped spring,
/// this many times a second): settled in about a second.
const BACK_HZ: f32 = 1.1;

#[derive(Clone, Copy, Debug, Default)]
pub struct Turn {
    /// Degrees turned from how it stands (positive: its front to the
    /// right); any number while dragged or spun.
    deg: f32,
    /// Its speed easing back, degrees a second.
    vel: f32,
    held: bool,
    /// 「轉一圈」 under way: seconds into it, and where it began.
    spin: Option<(f32, f32)>,
    /// 「固定視角」: let go, it stays turned.
    fixed: bool,
}

impl Turn {
    /// Degrees turned now (see [`chonkgene_core::anim::PoseParams::turn`]).
    #[cfg(test)]
    pub fn deg(&self) -> f32 {
        self.deg
    }

    /// 「固定視角」 on: it stays turned where it is now and wherever it is
    /// let go; off, it eases back to how it stands.
    pub fn fix(&mut self, on: bool) {
        self.fixed = on;
        self.vel = 0.0;
        if !self.held && self.spin.is_none() {
            self.deg = wrap(self.deg);
        }
    }

    /// Is 「固定視角」 on?
    pub fn fixed(&self) -> bool {
        self.fixed
    }

    /// Taken hold of (`true`, a 「轉一圈」 under way stops where it is) or
    /// let go (it eases back the shorter way round, or with 「固定視角」
    /// stays).
    pub fn hold(&mut self, on: bool) {
        self.held = on;
        self.vel = 0.0;
        self.spin = None;
        if !on {
            self.deg = wrap(self.deg);
        }
    }

    /// Dragged `px` pixels sideways (right is positive).
    pub fn drag(&mut self, px: f32) {
        self.spin = None;
        self.deg += px * DEG_PER_PX;
    }

    /// 「轉一圈」: once round to the right from where it is, slowly.
    pub fn spin(&mut self) {
        self.held = false;
        self.vel = 0.0;
        self.deg = wrap(self.deg);
        self.spin = Some((0.0, self.deg));
    }

    /// Still turning: dragged, spinning, or not yet back.
    pub fn moving(&self) -> bool {
        self.held || self.spin.is_some() || (!self.fixed && self.deg != 0.0)
    }

    /// `dt` seconds on: the spin goes on, or (let go) it eases back.
    pub fn step(&mut self, dt: f32) -> f32 {
        if let Some((t, from)) = self.spin {
            let t = t + dt;
            let u = (t / SPIN_SECS).min(1.0);
            self.deg = from + 360.0 * u * u * (3.0 - 2.0 * u);
            self.spin = (u < 1.0).then_some((t, from));
            if u >= 1.0 {
                self.deg = wrap(self.deg);
            }
        } else if !self.held && !self.fixed && self.deg != 0.0 {
            // Small steps: the timer may come late.
            let steps = (dt / (1.0 / 120.0)).ceil().max(1.0);
            let h = dt / steps;
            let w = std::f32::consts::TAU * BACK_HZ;
            for _ in 0..steps as usize {
                self.vel += (-w * w * self.deg - 2.0 * w * self.vel) * h;
                self.deg += self.vel * h;
            }
            if self.deg.abs() < 0.05 && self.vel.abs() < 0.5 {
                self.deg = 0.0;
                self.vel = 0.0;
            }
        }
        self.deg
    }
}

/// `deg` as the same direction within −180 … 180.
fn wrap(deg: f32) -> f32 {
    let d = deg.rem_euclid(360.0);
    if d > 180.0 { d - 360.0 } else { d }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(t: &mut Turn, secs: f32) -> Vec<f32> {
        (0..(secs * 60.0) as usize)
            .map(|_| t.step(1.0 / 60.0))
            .collect()
    }

    /// Dragged, it turns with the mouse and holds there; let go, it eases
    /// back to how it stands without swinging past.
    #[test]
    fn dragged_it_turns_and_let_go_it_eases_back() {
        let mut t = Turn::default();
        assert!(!t.moving());
        t.hold(true);
        t.drag(40.0);
        assert_eq!(t.deg(), 60.0);
        run(&mut t, 1.0);
        assert_eq!(t.deg(), 60.0, "held, it stays");
        t.hold(false);
        let path = run(&mut t, 2.0);
        assert!(path.iter().all(|d| (0.0..=60.0).contains(d)), "{path:?}");
        assert!(path.windows(2).all(|w| w[1] <= w[0]));
        assert!(
            path[30] < 30.0,
            "half way within half a second: {}",
            path[30]
        );
        assert_eq!(t.deg(), 0.0);
        assert!(!t.moving());
    }

    /// Turned most of the way round, it goes on round the shorter way.
    #[test]
    fn let_go_past_half_way_it_carries_on_round() {
        let mut t = Turn::default();
        t.hold(true);
        t.drag(200.0); // 300°
        t.hold(false);
        assert_eq!(t.deg(), -60.0);
        let path = run(&mut t, 2.0);
        assert!(path.windows(2).all(|w| w[1] >= w[0]), "back the short way");
        assert_eq!(t.deg(), 0.0);
    }

    /// 「轉一圈」 goes once round, slowly and smoothly, and ends where it
    /// began; taking hold stops it there.
    #[test]
    fn spun_it_goes_once_round_and_a_hand_stops_it() {
        let mut t = Turn::default();
        t.spin();
        let path = run(&mut t, SPIN_SECS + 0.5);
        let most = path.iter().copied().fold(0.0_f32, f32::max);
        assert!(most > 350.0, "round: {most}");
        assert!(
            path.windows(2)
                .all(|w| (w[1] - w[0]).abs() < 3.0 || w[1] == 0.0)
        );
        assert_eq!(t.deg(), 0.0);
        assert!(!t.moving());
        t.spin();
        run(&mut t, 1.0);
        t.hold(true);
        let at = t.deg();
        run(&mut t, 1.0);
        assert_eq!(t.deg(), at, "held where it was");
    }

    /// With 「固定視角」 on, let go it stays turned (to be poked there), once
    /// round it stops where it began; turned off, it eases back.
    #[test]
    fn with_the_view_fixed_it_stays_turned() {
        let mut t = Turn::default();
        t.fix(true);
        t.hold(true);
        t.drag(60.0); // 90°
        t.hold(false);
        run(&mut t, 2.0);
        assert_eq!(t.deg(), 90.0, "let go, it stays");
        assert!(!t.moving());
        t.spin();
        assert!(t.moving());
        let path = run(&mut t, SPIN_SECS + 0.5);
        assert!(
            path.iter().copied().fold(0.0_f32, f32::max) > 400.0,
            "round"
        );
        assert!(
            (t.deg() - 90.0).abs() < 1e-3,
            "back where it began: {}",
            t.deg()
        );
        assert!(!t.moving());
        t.fix(false);
        assert!(t.moving(), "easing back");
        run(&mut t, 3.0);
        assert_eq!(t.deg(), 0.0);
        // Fixed while it eases back: it stops there.
        t.hold(true);
        t.drag(40.0);
        t.hold(false);
        run(&mut t, 0.2);
        t.fix(true);
        let at = t.deg();
        assert!(at > 0.0 && at < 60.0, "{at}");
        run(&mut t, 2.0);
        assert_eq!(t.deg(), at);
    }

    #[test]
    fn angles_wrap_to_the_nearer_side() {
        assert_eq!(wrap(300.0), -60.0);
        assert_eq!(wrap(-200.0), 160.0);
        assert_eq!(wrap(720.0 + 10.0), 10.0);
    }
}
