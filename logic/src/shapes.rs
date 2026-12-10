//! Lathed meshes: the rounded, tapered parts the figures are built from.
//!
//! A shape is a stack of rings along Y. Each ring has a height, a half-width
//! (X), a half-depth (Z) and a forward offset, so one function makes limbs,
//! heads, robes and shells. Normals are smooth across the whole surface.
use exact_game::*;

/// One ring: height, half-width (X), half-depth (Z), offset along Z.
pub type Ring = (f32, f32, f32, f32);

/// A closed mesh from `rows` rings of `sides` points each (`point(row, side)`),
/// bottom ring first, with a pole at each end. `flip` turns the faces round,
/// for a `point` that mirrors the shape.
fn surface(rows: usize, sides: usize, flat: bool, lows: Vec3, tops: Vec3, point: impl Fn(usize, usize) -> Vec3) -> asset::MeshData {
    let mut at: Vec<Vec3> = Vec::new();
    for r in 0..rows {
        for s in 0..sides {
            at.push(point(r, s));
        }
    }
    let n = rows;
    let low = at.len() as u32;
    at.push(lows);
    at.push(tops);
    let sides = sides as u32;
    let mut indices = Vec::new();
    for r in 0..n as u32 - 1 {
        for s in 0..sides {
            let a = r * sides + s;
            let b = r * sides + (s + 1) % sides;
            indices.extend([a, a + sides, b, b, a + sides, b + sides]);
        }
    }
    let top = (n as u32 - 1) * sides;
    for s in 0..sides {
        let next = (s + 1) % sides;
        indices.extend([low, s, next, low + 1, top + next, top + s]);
    }
    if flat {
        // Flat faces: every triangle gets its own three points.
        at = indices.iter().map(|&i| at[i as usize]).collect();
        indices = (0..at.len() as u32).collect();
    }
    let mut normal = vec![Vec3::ZERO; at.len()];
    for t in indices.as_chunks::<3>().0 {
        let (a, b, c) = (at[t[0] as usize], at[t[1] as usize], at[t[2] as usize]);
        let face = (b - a).cross(c - a);
        for &i in t {
            normal[i as usize] += face;
        }
    }
    let mut lo = Vec3::splat(f32::MAX);
    let mut hi = Vec3::splat(f32::MIN);
    let mut mesh = asset::MeshData::default();
    for (p, n) in at.iter().zip(&normal) {
        let n = n.normalize_or_zero();
        mesh.positions.extend([p.x, p.y, p.z]);
        mesh.normals.extend([n.x, n.y, n.z]);
        mesh.uvs.extend([0.0, 0.0]);
        lo = lo.min(*p);
        hi = hi.max(*p);
    }
    mesh.indices = indices;
    mesh.bounds = [lo.x, lo.y, lo.z, hi.x, hi.y, hi.z];
    mesh
}

/// The mesh of `rings` (bottom first) with `sides` faces round, closed at both
/// ends. `power` 2 is round and 4 is a rounded box. `along_x` lays the shape
/// down: its axis runs along +X.
fn lathe(rings: &[Ring], sides: usize, power: f32, along_x: bool, flat: bool) -> asset::MeshData {
    let tau = std::f32::consts::TAU;
    let lay = |p: Vec3| if along_x { Vec3::new(p.y, p.x, -p.z) } else { p };
    let n = rings.len();
    surface(
        n,
        sides,
        flat,
        lay(Vec3::new(0.0, rings[0].0, rings[0].3)),
        lay(Vec3::new(0.0, rings[n - 1].0, rings[n - 1].3)),
        |r, s| {
            let (y, rx, rz, dz) = rings[r];
            let a = tau * (s as f32 + 0.5) / sides as f32;
            let (c, s) = (math::cos(a), math::sin(a));
            let k = math::powf(math::powf(c.abs(), power) + math::powf(s.abs(), power), -1.0 / power);
            lay(Vec3::new(rx * k * c, y, rz * k * s + dz))
        },
    )
}

/// The rows of a sculpted head: height, girth, how far the face stands
/// forward, how far the back of the skull stands back, and how far the nose
/// stands out of the face (parts of its size).
const SKULL: [(f32, f32, f32, f32, f32); 19] = [
    (-0.5, 0.2, 0.1, 0.0, 0.0),
    (-0.46, 0.4, 0.115, 0.0, 0.0),
    (-0.4, 0.55, 0.11, 0.0, 0.0),
    (-0.34, 0.66, 0.09, 0.0, 0.0),
    (-0.295, 0.73, 0.1, 0.0, 0.0),
    (-0.25, 0.78, 0.1, 0.0, 0.0),
    (-0.21, 0.83, 0.085, 0.0, 0.015),
    (-0.175, 0.87, 0.075, 0.01, 0.11),
    (-0.135, 0.9, 0.07, 0.02, 0.13),
    (-0.07, 0.94, 0.055, 0.03, 0.085),
    (0.0, 0.97, 0.045, 0.04, 0.05),
    (0.07, 1.0, 0.04, 0.06, 0.035),
    (0.14, 1.0, 0.065, 0.07, 0.01),
    (0.24, 0.98, 0.05, 0.06, 0.0),
    (0.33, 0.89, 0.02, 0.04, 0.0),
    (0.395, 0.75, 0.0, 0.02, 0.0),
    (0.445, 0.57, 0.0, 0.01, 0.0),
    (0.48, 0.37, 0.0, 0.0, 0.0),
    (0.497, 0.17, 0.0, 0.0, 0.0),
];
const HEAD_SIDES: usize = 32;

/// Where the hair starts at `side` degrees round from the nose, as a height:
/// a peak over the brow, back over the temples, down behind the ears.
fn hairline(side: f32) -> f32 {
    if side < 18.0 {
        0.27 + 0.05 * side / 18.0
    } else if side < 80.0 {
        0.32 - 0.3 * (side - 18.0) / 62.0
    } else {
        (0.02 - 0.3 * (side - 80.0) / 50.0).max(-0.28)
    }
}

/// A head centred on the origin and facing -Z, full size `w` by `h` by `d`:
/// a chin and jaw, a nose, eye sockets, a brow and a round skull. `hair`
/// gives its hair instead: the same skull a little larger, only above the
/// hairline (the rest is drawn in, inside the head).
fn skull(w: f32, h: f32, d: f32, hair: bool) -> asset::MeshData {
    let tau = std::f32::consts::TAU;
    let n = SKULL.len();
    surface(
        n,
        HEAD_SIDES,
        false,
        Vec3::new(0.0, SKULL[0].0 * h, -SKULL[0].2 * d),
        Vec3::new(0.0, (SKULL[n - 1].0 + 0.006) * h * if hair { 1.22 } else { 1.0 }, 0.0),
        |r, s| {
            let (y, girth, fore, aft, nose) = SKULL[r];
            let a = tau * s as f32 / HEAD_SIDES as f32;
            let (c, sn) = (math::cos(a), math::sin(a));
            let k = math::powf(math::powf(c.abs(), 2.6) + math::powf(sn.abs(), 2.6), -1.0 / 2.6);
            let front = (-sn).max(0.0);
            let back = sn.max(0.0);
            // Each eye sits in a hollow, 24 degrees to its side of the nose.
            let side = math::atan2(c.abs(), -sn).to_degrees();
            let across = (side - 24.0) / 11.0;
            let up = (y - 0.06) / 0.045;
            let socket = 0.035 * math::exp(-across * across - up * up);
            // The nose is the column of points at the front; the next column
            // each side makes its wings near the tip.
            let column = (side / (360.0 / HEAD_SIDES as f32) + 0.5) as u32;
            let ridge = match column {
                0 => nose,
                1 => nose * if nose > 0.1 { 0.42 } else { 0.12 },
                _ => 0.0,
            };
            let mut p = Vec3::new(
                girth * k * c * w / 2.0,
                y * h,
                girth * k * sn * d / 2.0 + (socket - (fore * front * front + ridge) + aft * back * back) * d,
            );
            if hair {
                let grown = if y >= hairline(side) { 1.05 } else { 0.86 };
                // The hair stands higher towards the crown, so the top is round.
                let lift = 1.0 + 0.22 * ((y - 0.15) / 0.35).clamp(0.0, 1.0);
                p = Vec3::new(p.x * grown, p.y * lift, p.z * grown);
            }
            p
        },
    )
}
/// Registers the sculpted head of that size, or (`hair`) the hair on it.
pub fn sculpted(w: &mut World, size: [f32; 3], hair: bool) -> Mesh {
    let id = size.iter().fold(hair as u64 + 7, |id, f| (id ^ f.to_bits() as u64).wrapping_mul(0x0100_0000_01b3));
    w.generated(&format!("head-{id:016x}.model"), skull(size[0], size[1], size[2], hair))
        .unwrap()
}

fn register(w: &mut World, rings: &[Ring], sides: usize, power: f32, along_x: bool) -> Mesh {
    let mut id: u64 = 0xcbf2_9ce4_8422_2325 ^ sides as u64 ^ ((along_x as u64) << 8);
    for f in rings.iter().flat_map(|r| [r.0, r.1, r.2, r.3]).chain([power]) {
        id = (id ^ f.to_bits() as u64).wrapping_mul(0x0100_0000_01b3);
    }
    w.generated(&format!("shape-{id:016x}.model"), lathe(rings, sides, power, along_x, false))
        .unwrap()
}
/// Registers `rings` as a round mesh; the same rings give the same mesh.
pub fn solid(w: &mut World, rings: &[Ring], sides: usize) -> Mesh {
    register(w, rings, sides, 2.0, false)
}
/// `solid`, with a rounded-box section: chests, palms.
pub fn boxy(w: &mut World, rings: &[Ring], sides: usize) -> Mesh {
    register(w, rings, sides, 4.0, false)
}
/// `solid`, lying down: the top of the rings points along +X.
pub fn lying(w: &mut World, rings: &[Ring], sides: usize) -> Mesh {
    register(w, rings, sides, 2.0, true)
}

/// A limb centred on the origin: full width and depth at the top and at the
/// bottom, rounded at both ends, a little thicker in the middle.
pub fn limb(top: (f32, f32), bottom: (f32, f32), height: f32) -> Vec<Ring> {
    let (tw, td, bw, bd) = (top.0 / 2.0, top.1 / 2.0, bottom.0 / 2.0, bottom.1 / 2.0);
    let (mw, md) = ((tw + bw) * 0.53, (td + bd) * 0.53);
    let h = height / 2.0;
    vec![
        (-h, bw * 0.55, bd * 0.55, 0.0),
        (-h * 0.86, bw, bd, 0.0),
        (0.0, mw, md, 0.0),
        (h * 0.86, tw, td, 0.0),
        (h, tw * 0.55, td * 0.55, 0.0),
    ]
}

/// An egg centred on the origin, full size `w` by `h` by `d`.
pub fn egg(w: f32, h: f32, d: f32) -> Vec<Ring> {
    [-0.94f32, -0.7, -0.35, 0.0, 0.35, 0.7, 0.94]
        .iter()
        .map(|&t| {
            let r = (1.0 - t * t).sqrt();
            (t * h / 2.0, r * w / 2.0, r * d / 2.0, 0.0)
        })
        .collect()
}

/// A skirt standing on the origin: `r` at the hem, `waist` at the top.
pub fn skirt(r: f32, waist: f32, height: f32) -> Vec<Ring> {
    vec![
        (0.0, r * 0.97, r * 0.97, 0.0),
        (height * 0.05, r, r, 0.0),
        (height * 0.45, mix(r, waist, 0.62), mix(r, waist, 0.62), 0.0),
        (height * 0.85, waist * 1.08, waist * 1.08, 0.0),
        (height, waist, waist, 0.0),
    ]
}

fn mix(a: f32, b: f32, k: f32) -> f32 {
    a + (b - a) * k
}

/// Many flat-faced shapes joined into one coloured mesh: a creature's part
/// with its scales, spikes and teeth.
#[derive(Default)]
pub struct Clay {
    mesh: asset::MeshData,
}
impl Clay {
    /// Adds `rings` with `sides` flat faces round, turned by `turn` and moved
    /// to `at`. `along_x` lays the rings along +X first.
    pub fn add(&mut self, rings: &[Ring], sides: usize, along_x: bool, at: Vec3, turn: Quat, colour: [f32; 3]) {
        let piece = lathe(rings, sides, 2.0, along_x, true);
        let base = (self.mesh.positions.len() / 3) as u32;
        for (p, n) in piece.positions.as_chunks::<3>().0.iter().zip(piece.normals.as_chunks::<3>().0) {
            let p = turn * Vec3::from(*p) + at;
            let n = turn * Vec3::from(*n);
            self.mesh.positions.extend([p.x, p.y, p.z]);
            self.mesh.normals.extend([n.x, n.y, n.z]);
            self.mesh.uvs.extend([0.0, 0.0]);
            self.mesh.colors.extend([colour[0], colour[1], colour[2], 1.0]);
        }
        self.mesh.indices.extend(piece.indices.iter().map(|i| i + base));
    }
    /// Registers the joined mesh under `name`.
    pub fn mesh(mut self, w: &mut World, name: &str) -> Mesh {
        let mut lo = Vec3::splat(f32::MAX);
        let mut hi = Vec3::splat(f32::MIN);
        for p in self.mesh.positions.as_chunks::<3>().0 {
            lo = lo.min(Vec3::from(*p));
            hi = hi.max(Vec3::from(*p));
        }
        self.mesh.bounds = [lo.x, lo.y, lo.z, hi.x, hi.y, hi.z];
        w.generated(name, self.mesh).unwrap()
    }
}
