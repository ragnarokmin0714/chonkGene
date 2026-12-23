//! Holding on where there is no floor (see `chonkgene_core::hold`): the
//! floor under its feet turned up into a wall (the koala on the side of a
//! window), or over into an edge above it (the tit upside down). It stands,
//! steps and breathes on it as ever; the whole of it turned with the floor
//! comes last.

use chonkgene_core::hold::{Grip, Hold};
use chonkgene_rig::math::{M3, v3};
use chonkgene_rig::{FLOOR, Model};

use super::{Joint, ROOT_PIVOT, Walk, reach, rodrigues};

/// Up on a wall it is side-on to you, a little of its front showing.
pub(super) const WALL_YAW: f32 = 64.0;
/// Straight up along it but for these last few degrees, its back out.
const WALL_UP: f32 = 80.0;
/// Its front paws reach up round it, its hind ones are drawn up under it,
/// this far (degrees), each out to its side as much; its body is that much
/// nearer the wall.
const WALL_FRONT: (f32, f32) = (24.0, 6.0);
const WALL_HIND: (f32, f32) = (34.0, 10.0);
const WALL_IN: f32 = 0.2;
/// Its head is upright, turned toward you from the wall this far, and lies
/// over against it.
const WALL_LOOK: f32 = 38.0;
const WALL_LEAN: f32 = 9.0;
const WALL_BOW: f32 = 8.0;
/// Upside down it shows you its side as well, and its tail hangs down
/// behind it (sat, it would stand up past the edge), turned this far.
pub(crate) const UNDER_YAW: f32 = 46.0;
pub(crate) const TAIL_HANGS: f32 = 40.0;
/// Room under the lowest of it in its picture, world units.
const ROOM: f32 = 0.1;

/// How far behind the spot it turns about the lowest of it up on a wall
/// is, world units.
pub(super) fn behind(model: &Model) -> f32 {
    let back = (model.parts.iter())
        .filter_map(|p| Some(p.at.z - reach(p, 2)?))
        .fold(0.0, f32::min);
    ROOT_PIVOT.z - back + ROOM
}

/// How tall the pet stands: how far up in its picture its feet are with it
/// hanging from them.
pub(crate) fn tall(model: &Model) -> f32 {
    let top = (model.parts.iter())
        .filter_map(|p| Some(p.at.y + reach(p, 1)?))
        .fold(FLOOR, f32::max);
    top - FLOOR + ROOM
}

/// Turns the pet over under an edge, hanging from its feet: `tall` as
/// [`tall`] has it. Returns how far up in its picture that takes them.
pub(crate) fn under(root: &mut Joint, h: &Hold, tall: f32, facing: f32) -> f32 {
    if h.grip != Grip::Under || h.over <= 0.0 {
        return 0.0;
    }
    // Forward over the edge, the way it faces, as round a bar.
    let turn = M3::rot_z((-facing * 180.0 * h.over + h.swing).to_radians());
    root.rot = turn.mul(M3::euler(root.rot)).euler_of();
    root.shift = turn.apply(root.shift);
    let raised = tall * 0.5 * (1.0 - (std::f32::consts::PI * h.over).cos());
    root.shift.y += raised;
    raised
}

impl Walk {
    /// How it holds on where there is no floor (set every frame).
    pub fn hold_on(&mut self, hold: Hold) {
        self.aloft_on = hold;
    }

    /// How far below its feet it reaches on a wall, world units.
    pub(crate) fn grip_room(&self) -> f32 {
        self.behind
    }

    /// Up on a wall before it, `yaw` as it stands.
    pub(super) fn up_the_wall(&mut self, j: &mut [Joint], yaw: f32, facing: f32) {
        let h = self.aloft_on;
        if h.grip != Grip::Wall || h.over <= 0.0 {
            return;
        }
        let e = h.over;
        for (&(leg, _, front), side) in self.legs.iter().zip(self.leg_side) {
            let (up, out) = if front { WALL_FRONT } else { WALL_HIND };
            j[leg].rot.x -= e * up;
            j[leg].rot.z += e * side * out;
        }
        j[0].shift.y -= e * WALL_IN * self.leg_len;
        // The floor turned up before it, about where it stands.
        let across = M3::rot_y(yaw.to_radians()).apply(v3(1.0, 0.0, 0.0));
        let a = (WALL_UP * e + h.swing).to_radians();
        let turn = M3::euler(rodrigues(across, -a.sin(), a.cos()));
        j[0].rot = turn.mul(M3::euler(j[0].rot)).euler_of();
        j[0].shift = turn.apply(j[0].shift);
        self.raised = self.behind * e;
        j[0].shift.y += self.raised;
        // Its head stays upright, looking your way past the wall (and about
        // from there).
        let head = self.bones.head;
        let has = j[head].rot;
        let goal = M3::euler(v3(
            WALL_BOW + has.x.clamp(-15.0, 15.0),
            yaw - facing * WALL_LOOK + self.look.x,
            facing * -WALL_LEAN,
        ));
        let want = self.turn_above(j, head).transpose().mul(goal).euler_of();
        j[head].rot = has + (want - has) * e;
    }
}
