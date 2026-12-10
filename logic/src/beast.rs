//! The beast's body: each moving part is one mesh of flat-faced pieces, with
//! its scales, spikes, quills and teeth joined on. It looks along +X.
use super::shapes::{Clay, Ring};
use super::{deg, hash, mix, rx, rz, ry, v, PI};
use exact_game::*;

const HIDE: [[f32; 3]; 4] = [[0.07, 0.11, 0.035], [0.1, 0.14, 0.05], [0.045, 0.075, 0.03], [0.13, 0.15, 0.06]];
const DARK: [f32; 3] = [0.03, 0.04, 0.035];
const PLATE: [[f32; 3]; 3] = [[0.075, 0.085, 0.07], [0.11, 0.1, 0.075], [0.05, 0.065, 0.065]];
const GOLD: [[f32; 3]; 2] = [[0.55, 0.36, 0.06], [0.4, 0.24, 0.035]];
const QUILL: [f32; 3] = [0.42, 0.06, 0.07];
const IVORY: [f32; 3] = [0.8, 0.74, 0.55];
const FLESH: [f32; 3] = [0.38, 0.03, 0.04];

/// A blade: `long`, `wide` across and `thick`, full near the foot, then a
/// long taper to a point. It grows along +Y.
fn blade(long: f32, wide: f32, thick: f32) -> [Ring; 5] {
    let (a, b) = (wide / 2.0, thick / 2.0);
    [
        (0.0, a * 0.75, b * 0.8, 0.0),
        (long * 0.14, a, b, 0.0),
        (long * 0.5, a * 0.6, b * 0.7, 0.0),
        (long * 0.82, a * 0.2, b * 0.3, 0.0),
        (long, a * 0.01, b * 0.01, 0.0),
    ]
}
/// The turn that points a blade along `dir` with its flat side facing `out`.
fn aim(dir: Vec3, out: Vec3) -> Quat {
    let y = dir.normalize();
    let x = y.cross(out).normalize_or(Vec3::X);
    let z = x.cross(y);
    Quat::from_mat4(&Mat4::from_cols(x.extend(0.0), y.extend(0.0), z.extend(0.0), Vec4::W))
}
/// A hull lying along X: (x, half-height, half-depth) rows, tail end first.
struct Hull<'a>(&'a [(f32, f32, f32)]);
impl Hull<'_> {
    fn rings(&self) -> Vec<Ring> {
        self.0.iter().map(|&(x, h, d)| (x, h, d, 0.0)).collect()
    }
    /// Half-height and half-depth at `x`.
    fn at(&self, x: f32) -> (f32, f32) {
        let rows = self.0;
        for pair in rows.windows(2) {
            if x <= pair[1].0 {
                let u = ((x - pair[0].0) / (pair[1].0 - pair[0].0)).clamp(0.0, 1.0);
                return (mix(pair[0].1, pair[1].1, u), mix(pair[0].2, pair[1].2, u));
            }
        }
        let last = rows[rows.len() - 1];
        (last.1, last.2)
    }
    /// A point on the skin at `x`, `round` degrees down from the top on the
    /// `side` (1 or -1), and the way out from it.
    fn skin(&self, x: f32, round: f32, side: f32) -> (Vec3, Vec3) {
        let (h, d) = self.at(x);
        let (c, s) = (math::cos(deg(round)), math::sin(deg(round)));
        (v(x, h * c, side * d * s), v(0.0, c / h, side * s / d).normalize())
    }
    /// Rows of overlapping scales that point to the tail.
    #[allow(clippy::too_many_arguments)]
    fn scales(&self, clay: &mut Clay, across: (f32, f32, usize), round: (f32, f32, usize), size: f32, salt: f32) {
        for i in 0..across.2 {
            for j in 0..round.2 {
                for side in [1.0, -1.0] {
                    let n = i * 31 + j * 7 + if side > 0.0 { 0 } else { 3 };
                    let step = (across.1 - across.0) / across.2 as f32;
                    let x = across.0 + step * (i as f32 + 0.5 * (j % 2) as f32 + 0.3 * hash(n, salt));
                    let down = mix(round.0, round.1, (j as f32 + 0.5) / round.2 as f32);
                    let (p, out) = self.skin(x, down, side);
                    let big = size * (0.8 + 0.5 * hash(n, salt + 1.0));
                    let dir = v(-0.9, 0.0, 0.0) + out * (0.3 + 0.25 * hash(n, salt + 2.0));
                    let colour = HIDE[(hash(n, salt + 3.0) * 4.0) as usize % 4];
                    clay.add(&blade(big, big * 0.85, big * 0.22), 4, false, p - out * 0.03, aim(dir, out), colour);
                }
            }
        }
    }
}

/// The mesh of beast part `i`, whose full size is `s`.
pub fn part_mesh(w: &mut World, i: usize, s: [f32; 3]) -> Mesh {
    let mut clay = Clay::default();
    match i {
        0 => body(&mut clay),
        1 => shell(&mut clay),
        2 => head(&mut clay),
        3 => jaw(&mut clay),
        4 | 5 => tail(&mut clay, s, i == 5),
        _ => leg(&mut clay, s),
    }
    clay.mesh(w, &format!("beast-part-{}.model", i.min(6)))
}

fn body(clay: &mut Clay) {
    let hull = Hull(&[
        (-1.85, 0.25, 0.3),
        (-1.4, 0.62, 0.8),
        (-0.6, 0.86, 1.25),
        (0.3, 0.9, 1.36),
        (1.1, 0.76, 1.1),
        (1.6, 0.52, 0.72),
        (1.9, 0.32, 0.42),
    ]);
    clay.add(&hull.rings(), 8, true, Vec3::ZERO, Quat::IDENTITY, HIDE[2]);
    hull.scales(clay, (-1.6, 1.7, 11), (38.0, 128.0, 6), 0.52, 1.0);
    // Quills stand out of the shoulders and the flanks.
    for side in [1.0, -1.0] {
        for q in 0..9 {
            let x = mix(1.5, 0.2, q as f32 / 8.0);
            let (p, out) = hull.skin(x, 62.0 + 9.0 * hash(q, 5.0), side);
            let long = 0.55 + 0.4 * hash(q, 6.0);
            let dir = v(-0.5, 0.25, 0.0) + out * 0.9;
            clay.add(&blade(long, 0.11, 0.09), 4, false, p - out * 0.05, aim(dir, out), QUILL);
        }
    }
}

fn shell(clay: &mut Clay) {
    // Three tiers of plate, each smaller, higher and further back.
    for (t, colour) in PLATE.into_iter().enumerate() {
        let u = t as f32;
        let (a, b) = (1.55 - 0.36 * u, 1.15 - 0.27 * u);
        let rings = [(0.0, a * 0.92, b * 0.92, 0.0), (0.1, a, b, 0.0), (0.5, a * 0.62, b * 0.62, 0.0), (0.62, a * 0.2, b * 0.2, 0.0)];
        let at = v(-0.17 * u, -0.5 + 0.3 * u, 0.0);
        clay.add(&rings, 9, false, at, rz(7.0 * u) * ry(20.0 * u), colour);
    }
    // A ridge of blades swept back down the middle, a row each side.
    let top = |x: f32, z: f32| 0.55 * math::sqrt((1.0 - (x / 1.5) * (x / 1.5) - (z / 1.1) * (z / 1.1)).max(0.0));
    for i in 0..9 {
        let u = i as f32 / 8.0;
        let x = mix(1.15, -1.35, u);
        let tall = 0.5 + 1.25 * math::sin(PI * (0.12 + 0.7 * u));
        clay.add(&blade(tall, 0.75, 0.13), 4, false, v(x, top(x, 0.0) - 0.2, 0.0), rz(mix(20.0, 50.0, u)), PLATE[i % 3]);
    }
    for z in [-0.42f32, 0.42] {
        for i in 0..7 {
            let u = i as f32 / 6.0;
            let x = mix(1.0, -1.2, u);
            let tall = 0.35 + 0.7 * math::sin(PI * (0.12 + 0.7 * u));
            let turn = rx(z.signum() * 20.0) * rz(mix(22.0, 48.0, u));
            clay.add(&blade(tall, 0.6, 0.11), 4, false, v(x, top(x, z) - 0.16, z), turn, PLATE[(i + 1) % 3]);
        }
    }
    // Leaf plates stand round the rim, a small one between each pair.
    for i in 0..14 {
        let a = (i as f32 + 0.5) / 14.0 * 360.0;
        for (b, wide, tall, tilt, low) in [(a, 0.78, 0.95, -36.0, -0.42), (a + 12.9, 0.42, 0.5, -58.0, -0.5)] {
            let (c, sn) = (math::cos(deg(b)), math::sin(deg(b)));
            let tall = tall * (0.88 + 0.24 * hash(i, 9.0));
            let turn = ry(-b) * rz(tilt);
            clay.add(&blade(tall, 0.14, wide), 4, false, v(1.4 * c, low, 1.04 * sn), turn, GOLD[i % 2]);
        }
    }
}

fn head(clay: &mut Clay) {
    let hull = Hull(&[(-0.68, 0.36, 0.44), (-0.4, 0.46, 0.56), (0.15, 0.36, 0.45), (0.5, 0.27, 0.33), (0.7, 0.14, 0.18)]);
    clay.add(&hull.rings(), 6, true, Vec3::ZERO, Quat::IDENTITY, HIDE[0]);
    hull.scales(clay, (-0.55, 0.5, 5), (10.0, 75.0, 3), 0.26, 20.0);
    // The roof of the mouth.
    clay.add(&[(-0.5, 0.12, 0.36, 0.0), (0.0, 0.1, 0.34, 0.0), (0.6, 0.05, 0.15, 0.0)], 6, true, v(0.0, -0.33, 0.0), Quat::IDENTITY, FLESH);
    for side in [1.0, -1.0] {
        // A brow over each eye, two horns, and quills behind the jaw.
        clay.add(&blade(0.5, 0.2, 0.12), 4, false, v(0.42, 0.26, side * 0.27), aim(v(-0.9, 0.42, side * 0.12), Vec3::Y), DARK);
        clay.add(&blade(0.85, 0.2, 0.14), 4, false, v(-0.35, 0.36, side * 0.3), aim(v(-0.85, 0.5, side * 0.25), Vec3::Y), DARK);
        for q in 0..6 {
            let up = q as f32 / 5.0;
            let (p, out) = hull.skin(-0.45, 60.0 + 70.0 * up, side);
            let dir = v(-0.75, 0.0, 0.0) + out * 0.8;
            clay.add(&blade(0.45 + 0.25 * hash(q, 3.0), 0.09, 0.07), 4, false, p - out * 0.04, aim(dir, out), QUILL);
        }
        // Upper teeth, longest near the front.
        for t in 0..8 {
            let x = mix(-0.2, 0.62, t as f32 / 7.0);
            let (h, d) = hull.at(x);
            let long = 0.14 + 0.1 * hash(t, 4.0) + if t == 6 { 0.12 } else { 0.0 };
            clay.add(&blade(long, 0.075, 0.06), 4, false, v(x, -h * 0.72, side * d * 0.86), aim(v(0.1, -1.0, side * 0.12), Vec3::X), IVORY);
        }
    }
    clay.add(&blade(0.28, 0.14, 0.12), 4, false, v(0.52, 0.2, 0.0), aim(v(0.25, 1.0, 0.0), Vec3::X), DARK);
}

fn jaw(clay: &mut Clay) {
    let hull = Hull(&[(-0.55, 0.14, 0.44), (-0.2, 0.16, 0.47), (0.3, 0.12, 0.36), (0.55, 0.06, 0.18)]);
    clay.add(&hull.rings(), 6, true, Vec3::ZERO, Quat::IDENTITY, HIDE[2]);
    // The tongue and the floor of the mouth.
    clay.add(&[(-0.5, 0.06, 0.34, 0.0), (0.0, 0.07, 0.3, 0.0), (0.45, 0.03, 0.12, 0.0)], 6, true, v(0.0, 0.1, 0.0), Quat::IDENTITY, FLESH);
    for side in [1.0, -1.0] {
        for t in 0..7 {
            let x = mix(-0.25, 0.5, t as f32 / 6.0);
            let (_, d) = hull.at(x);
            let long = 0.12 + 0.1 * hash(t, 8.0);
            clay.add(&blade(long, 0.07, 0.055), 4, false, v(x, 0.08, side * d * 0.9), aim(v(0.05, 1.0, side * 0.1), Vec3::X), IVORY);
        }
        for q in 0..3 {
            let x = mix(-0.35, 0.2, q as f32 / 2.0);
            clay.add(&blade(0.3, 0.1, 0.08), 4, false, v(x, -0.1, side * 0.3), aim(v(-0.6, -0.8, side * 0.3), Vec3::X), QUILL);
        }
    }
}

fn tail(clay: &mut Clay, s: [f32; 3], end: bool) {
    let (l, h, d) = (s[0] / 2.0, s[1] / 2.0, s[2] / 2.0);
    let thin = if end { 0.06 } else { 0.45 };
    let hull = Hull(&[(-l, h * thin, d * thin), (0.0, h * mix(thin, 1.0, 0.6), d * mix(thin, 1.0, 0.6)), (l, h, d)]);
    clay.add(&hull.rings(), 6, true, Vec3::ZERO, Quat::IDENTITY, HIDE[2]);
    hull.scales(clay, (-l * 0.8, l * 0.9, 5), (35.0, 120.0, 2), s[1] * 0.55, 40.0);
    for b in 0..5 {
        let x = mix(l * 0.8, -l * 0.85, b as f32 / 4.0);
        let (top, _) = hull.at(x);
        clay.add(&blade(s[1] * (0.9 - 0.08 * b as f32), s[1] * 0.6, 0.07), 4, false, v(x, top * 0.7, 0.0), rz(42.0), PLATE[b % 3]);
    }
}

fn leg(clay: &mut Clay, s: [f32; 3]) {
    let (w, h, d) = (s[0] / 2.0, s[1] / 2.0, s[2] / 2.0);
    let rings = [(-h, w * 0.85, d * 0.9, 0.0), (-h * 0.6, w * 1.05, d * 1.1, 0.0), (h * 0.2, w * 0.95, d, 0.0), (h, w * 0.75, d * 0.8, 0.0)];
    clay.add(&rings, 6, false, Vec3::ZERO, Quat::IDENTITY, HIDE[2]);
    for z in [-0.22f32, 0.0, 0.22] {
        clay.add(&blade(0.42, 0.13, 0.12), 4, false, v(w * 0.7, -h * 0.82, z), aim(v(1.0, -0.22, z * 0.6), Vec3::Y), IVORY);
    }
    clay.add(&blade(0.4, 0.16, 0.12), 4, false, v(w * 0.7, h * 0.1, 0.0), aim(v(0.8, 0.6, 0.0), Vec3::Z), DARK);
    for row in 0..3 {
        for n in 0..7 {
            let a = deg(n as f32 / 7.0 * 360.0 + row as f32 * 25.0);
            let out = v(math::cos(a), 0.0, math::sin(a));
            let p = v(out.x * w, h * (0.7 - 0.5 * row as f32), out.z * d);
            let colour = HIDE[(n + row) % 4];
            clay.add(&blade(0.34, 0.3, 0.08), 4, false, p - out * 0.03, aim(v(0.0, -1.0, 0.0) + out * 0.35, out), colour);
        }
    }
}
