//! Poses a skinned model from code. A joint's turn is given in the model's own
//! axes, as if every joint rested unturned; the rig converts it to the joint's
//! frame and writes the model's `Pose` rows.
#![allow(dead_code)]
use exact_game::*;

/// The part of an arm's swing that its collar takes.
const COLLAR: f32 = 0.2;

/// A model's nodes at rest.
pub struct Rig {
    names: Vec<String>,
    parents: Vec<Option<usize>>,
    rest: Vec<f32>,
    turned: Vec<Quat>,
    /// How each node's rest is turned from the pose the code thinks in.
    frame: Vec<Quat>,
    bounds: [f32; 6],
}
/// One pose in the making: the local rows of every node.
pub struct Posing<'a> {
    rig: &'a Rig,
    local: Vec<f32>,
}

fn row(rows: &[f32], i: usize) -> Transform {
    let p = &rows[i * 10..i * 10 + 10];
    Transform {
        position: Vec3::new(p[0], p[1], p[2]),
        rotation: Quat::from_xyzw(p[3], p[4], p[5], p[6]),
        scale: Vec3::new(p[7], p[8], p[9]),
    }
}
fn matrix(t: Transform) -> Mat4 {
    Mat4::from_scale_rotation_translation(t.scale, t.rotation, t.position)
}

impl Rig {
    /// The rig of a declared model, or none before it is delivered. `frames`
    /// names joints that rest turned: the code poses a joint and all below it as
    /// if the turn had been applied (an arm modelled raised, posed as hanging).
    pub fn of(w: &World, model: &str, frames: &[(&str, Quat)]) -> Option<Rig> {
        let m = w.model(model)?;
        let rest = asset::pose::bind_pose(m);
        let names: Vec<String> = m.nodes.iter().map(|n| n.name.clone()).collect();
        let parents: Vec<Option<usize>> = m.nodes.iter().map(|n| n.parent.map(|p| p as usize)).collect();
        let mut rig = Rig { names, parents, rest, turned: Vec::new(), frame: Vec::new(), bounds: m.bounds };
        let turned = (0..rig.names.len())
            .map(|i| rig.global(&rig.rest, i).to_scale_rotation_translation().1.normalize())
            .collect();
        rig.turned = turned;
        let frame = (0..rig.names.len())
            .map(|i| {
                let mut at = Some(i);
                while let Some(n) = at {
                    if let Some((_, q)) = frames.iter().find(|(name, _)| *name == rig.names[n]) {
                        return *q;
                    }
                    at = rig.parents[n];
                }
                Quat::IDENTITY
            })
            .collect();
        rig.frame = frame;
        Some(rig)
    }
    fn index(&self, name: &str) -> usize {
        match self.names.iter().position(|n| n == name) {
            Some(i) => i,
            None => panic!("rig: no node `{name}`"),
        }
    }
    fn global(&self, rows: &[f32], i: usize) -> Mat4 {
        let mut m = matrix(row(rows, i));
        let mut at = self.parents[i];
        while let Some(p) = at {
            m = matrix(row(rows, p)) * m;
            at = self.parents[p];
        }
        m
    }
    /// A pose that starts at rest.
    pub fn posing(&self) -> Posing<'_> {
        let mut p = Posing { rig: self, local: self.rest.clone() };
        for i in 0..self.names.len() {
            p.set(i, Quat::IDENTITY);
        }
        p
    }
}

impl Posing<'_> {
    /// Turns a joint from its rest by `turn`, in the model's axes.
    pub fn turn(&mut self, name: &str, turn: Quat) {
        self.set(self.rig.index(name), turn);
    }
    fn set(&mut self, i: usize, turn: Quat) {
        let above = self.rig.parents[i].map_or(Quat::IDENTITY, |p| self.rig.frame[p]);
        let turn = above.inverse() * turn * self.rig.frame[i];
        let rest = row(&self.rig.rest, i).rotation;
        let g = self.rig.turned[i];
        let q = (rest * (g.inverse() * turn * g)).normalize();
        self.local[i * 10 + 3..i * 10 + 7].copy_from_slice(&q.to_array());
    }
    /// Turns an arm from hanging by `turn`. The collar takes a part of the swing,
    /// so the shoulder rises and comes round with the arm; the arm points the same way.
    pub fn arm(&mut self, side: &str, turn: Quat) {
        let collar = Quat::IDENTITY.slerp(Quat::from_rotation_arc(-Vec3::Y, turn * -Vec3::Y), COLLAR);
        self.turn(&format!("col-{side}"), collar);
        self.turn(&format!("sh-{side}"), collar.inverse() * turn);
    }
    /// Scales a joint and what hangs from it.
    pub fn scale(&mut self, name: &str, scale: Vec3) {
        let i = self.rig.index(name);
        let rest = row(&self.rig.rest, i).scale;
        self.local[i * 10 + 7..i * 10 + 10].copy_from_slice(&(rest * scale).to_array());
    }
    /// Where a joint is in this pose, in the model's space.
    pub fn place(&self, name: &str) -> Vec3 {
        let i = self.rig.index(name);
        self.rig.global(&self.local, i).transform_point3(Vec3::ZERO)
    }
    /// Writes the pose to the entity; on a cut nothing blends from the last.
    pub fn write(self, w: &mut World, entity: &str, cut: bool) {
        let e = w.named(entity).unwrap();
        if !w.has::<Pose>(e) {
            let mut p = Pose::default();
            p.previous = self.local.clone();
            p.local = self.local;
            p.bounds = self.rig.bounds;
            w.insert(e, p);
            return;
        }
        let mut p = w.get_mut::<Pose>(e).unwrap();
        p.previous = if cut { self.local.clone() } else { std::mem::take(&mut p.local) };
        p.local = self.local;
    }
}

/// Bends a two-bone arm that hangs from `shoulder` so its hand reaches toward
/// `target`: the shoulder's turn, the elbow's turn, and where the hand ends up.
pub fn reach(shoulder: Vec3, target: Vec3, upper: f32, fore: f32) -> (Quat, Quat, Vec3) {
    let d = target - shoulder;
    let far = d.length().clamp(0.08, upper + fore - 0.004);
    let dir = d.normalize_or(-Vec3::Y);
    let inner = ((upper * upper + fore * fore - far * far) / (2.0 * upper * fore)).clamp(-1.0, 1.0);
    let bend = std::f32::consts::PI - math::acos(inner);
    let open = math::acos(((upper * upper + far * far - fore * fore) / (2.0 * upper * far)).clamp(-1.0, 1.0));
    let aim = Quat::from_rotation_arc(-Vec3::Y, dir);
    (aim * Quat::from_rotation_x(-open), Quat::from_rotation_x(bend), shoulder + dir * far)
}
