//! Frost Summon: a summon cinematic and its finishing move, as a timeline.
//!
//! Every animated value is a pure function of the scene and its time, so the
//! clock can seek to any shot. `summon` and `overdrive` fill a `Look`; `apply`
//! writes it to the world. The models are primitives on purpose: the work here
//! is the timing, the camera, the mirror pass and the finger snap.
use exact_game::*;

mod beast;
mod rig;
mod shapes;
use shapes::{boxy, egg, limb, lying, sculpted, skirt, solid};

#[derive(Default, Args)]
pub struct Options {
    #[live]
    pub paused: bool,
    #[restart]
    pub restart: bool,
}

pub const READY: u32 = 0;
pub const SUMMON: u32 = 1;
pub const SUMMONED: u32 = 2;
pub const OVERDRIVE: u32 = 3;
pub const DONE: u32 = 4;
/// Seconds each sequence runs.
pub const SUMMON_S: f32 = 30.0;
pub const OVERDRIVE_S: f32 = 27.5;

/// Which sequence plays, the tick it began and the shot on screen.
#[derive(Default, Resource)]
pub struct Show {
    pub scene: u32,
    pub start: u64,
    pub shot: u32,
    /// The open command list: `MENU_MAIN` or `MENU_SUMMON`.
    pub menu: u32,
    /// The row the cursor is on.
    pub cursor: u32,
    /// The tick the command list last changed; a press just after is ignored.
    pub since: u64,
}

pub const MENU_MAIN: u32 = 0;
pub const MENU_SUMMON: u32 = 1;
/// The caller's commands; `SUMMON_ROW` opens the list of spirits.
const CALLER_ROWS: [&str; 4] = ["Attack", "Summon", "Magic", "Item"];
pub const SUMMON_ROW: u32 = 1;
const SPIRITS: [&str; 1] = ["Frost Maiden"];
/// The spirit's commands; `SNAP_ROW` is her finishing move.
const SPIRIT_ROWS: [&str; 4] = ["Attack", "Frost Magic", "Glacier Snap", "Dismiss"];
pub const SNAP_ROW: u32 = 2;
/// Ticks after the command list changes before it takes a press.
const MENU_REST: u64 = 8;

/// One command as the HUD shows it.
#[derive(Clone, Default, Data)]
struct Row {
    key: String,
    name: String,
    action: String,
    /// The cursor is on this row.
    on: bool,
    /// The row opens another list.
    more: bool,
}
/// One fighter's status as the HUD shows it.
#[derive(Clone, Default, Data)]
struct Member {
    name: String,
    hp: u32,
    hp_max: u32,
    mp: u32,
    /// The overdrive gauge, 0 to 100.
    gauge: u32,
}
fn member(name: &str, hp: u32, hp_max: u32, mp: u32, gauge: u32) -> Member {
    Member { name: name.into(), hp, hp_max, mp, gauge }
}

/// The shard pass (render/shaders/mirror.wgsl): the frame broken into shards
/// that each show the middle of the picture again. The render hooks read it.
#[derive(Default, Clone, Copy, PartialEq, Resource)]
pub struct Mirror {
    /// 0 leaves the frame alone; 1 is the whole broken mirror.
    pub amount: f32,
    /// White ice inside the shards, 0 to 1.
    pub frost: f32,
    /// How far the shards have moved apart, 0 to 1.
    pub spread: f32,
    /// A white flash over everything, 0 to 1.
    pub flash: f32,
    /// The bright mist of the descent, 0 to 1: what stands `haze_depth` metres
    /// from the camera shows in it as a blue silhouette. `haze_at` is the light
    /// behind it, in screen heights from the middle (right and up).
    pub haze: f32,
    pub haze_at: [f32; 2],
    pub haze_depth: f32,
    pub time: f32,
}

#[derive(Default, Data)]
struct Hud {
    phase: String,
    shot: u32,
    damage: String,
    /// Whose commands these are; empty while a sequence plays.
    title: String,
    rows: Vec<Row>,
    party: Vec<Member>,
    /// Who acts next, the first now.
    turns: Vec<Turn>,
}
/// One place in the turn order.
#[derive(Clone, Default, Data)]
struct Turn {
    key: String,
    name: String,
    foe: bool,
}

const CALLER: Vec3 = Vec3::new(5.0, 0.0, 1.0);
const SPOT: Vec3 = Vec3::new(5.5, 0.0, -2.5);
const BEAST: Vec3 = Vec3::new(-6.0, 0.0, 0.0);
/// The battle camera: behind the fighters' right shoulders, the beast beyond.
const CAM_EYE: Vec3 = Vec3::new(15.0, 2.3, 6.6);
const CAM_AIM: Vec3 = Vec3::new(-1.0, 1.9, -0.9);
const CALLER_HEAD: f32 = 1.571;
/// The spirit stands taller than the people.
/// A long lens, so the beast stays large behind the fighters.
const CAM_FOV: f32 = 30.0;
const SPIRIT_SIZE: f32 = 1.15;
const SPIRIT_HEAD: f32 = 1.75 * SPIRIT_SIZE;
const SHARDS: usize = 64;
const CRYSTALS: usize = 7;
const ICE: usize = 7;
const STREAKS: usize = 10;
const MOTES: usize = 8;
const SHAFTS: usize = 3;
const CREST: usize = 7;
/// The thrown cloak is strips hinged side by side, so it folds: the middle
/// one, and this many on each side of it.
const CLOUDS: usize = 34;
/// Each cloud is shells one inside the other, the outer ones thin, so its edge is soft:
/// a shell's size and how solid it is.
const CLOUD_SHELLS: [(f32, f32); 4] = [(1.0, 0.14), (0.8, 0.22), (0.6, 0.4), (0.38, 0.8)];
/// Degrees each eye is turned out, to lie along the face.
const EYE_TURN: f32 = 15.0;
const CLOAK_SIDE: usize = 4;
const CLOAK_STRIP: f32 = 1.5 / (2 * CLOAK_SIDE + 1) as f32;
/// The left hand is drawn larger than life, so the snap reads.
const HAND_SIZE: f32 = 1.0;
/// The other two fighters: name, where they stand, size, and how long after
/// the summon starts they run.
const PARTY: [(&str, Vec3, f32, f32); 2] = [
    ("tarn", Vec3::new(4.2, 0.0, -2.0), 1.0, 0.1),
    ("pim", Vec3::new(5.7, 0.0, 3.9), 0.72, 0.3),
];
/// Seconds into the summon when they are out of the picture.
const PARTY_GONE: f32 = 1.5;
const PI: f32 = std::f32::consts::PI;

fn deg(d: f32) -> f32 {
    d * PI / 180.0
}
fn seg(t: f32, a: f32, b: f32) -> f32 {
    ((t - a) / (b - a)).clamp(0.0, 1.0)
}
/// A smooth 0 to 1 between `a` and `b`.
fn k(t: f32, a: f32, b: f32) -> f32 {
    let x = seg(t, a, b);
    x * x * (3.0 - 2.0 * x)
}
/// 0 to 1 with an overshoot, for things that burst out.
fn pop(t: f32, a: f32, b: f32) -> f32 {
    let x = seg(t, a, b);
    let y = x - 1.0;
    1.0 + 2.7 * y * y * y + 1.7 * y * y
}
fn mix(a: f32, b: f32, k: f32) -> f32 {
    a + (b - a) * k
}
fn rx(d: f32) -> Quat {
    Quat::from_rotation_x(deg(d))
}
fn ry(d: f32) -> Quat {
    Quat::from_rotation_y(deg(d))
}
fn rz(d: f32) -> Quat {
    Quat::from_rotation_z(deg(d))
}
/// A repeatable 0 to 1 for item `i`.
fn hash(i: usize, salt: f32) -> f32 {
    let x = math::sin(i as f32 * 12.9898 + salt * 78.233) * 43758.547;
    x - math::floor(x)
}
fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}
fn orbit(centre: Vec3, degrees: f32, radius: f32, height: f32) -> Vec3 {
    let a = deg(degrees);
    centre + v(radius * math::cos(a), height, radius * math::sin(a))
}

/// The left hand's fingers: curls in degrees, and where the thumb points.
#[derive(Clone, Copy)]
struct Hand {
    index: f32,
    middle: f32,
    rest: f32,
    thumb: Vec3,
}
const HAND_OPEN: Hand = Hand {
    index: 8.0,
    middle: 10.0,
    rest: 14.0,
    thumb: Vec3::new(-0.5, -0.8, -0.3),
};
/// For the breath: the hand flat and a little cupped, palm up, under her lips.
const HAND_BREATH: Hand = Hand {
    index: 6.0,
    middle: 8.0,
    rest: 12.0,
    thumb: Vec3::new(0.4, -0.9, -0.08),
};
/// Thumb against the middle finger, ready to snap.
const HAND_PINCH: Hand = Hand {
    index: 105.0,
    middle: 135.0,
    rest: 190.0,
    thumb: Vec3::new(0.36, -0.62, -0.7),
};
/// After the snap: the middle finger on the palm, the thumb up by the index.
const HAND_SNAPPED: Hand = Hand {
    index: 4.0,
    middle: 215.0,
    rest: 210.0,
    thumb: Vec3::new(0.1, -0.95, -0.3),
};
impl Hand {
    fn to(self, other: Hand, k: f32) -> Hand {
        Hand {
            index: mix(self.index, other.index, k),
            middle: mix(self.middle, other.middle, k),
            rest: mix(self.rest, other.rest, k),
            thumb: self.thumb.lerp(other.thumb, k),
        }
    }
}

/// Everything one frame of the show sets.
struct Look {
    shot: u32,
    eye: Vec3,
    aim: Vec3,
    fov: f32,
    /// 0 is the dusk of the battle, 1 the dark of the cinematic.
    dark: f32,
    caller_yaw: f32,
    caller_arm_l: Quat,
    staff_at: Vec3,
    staff_turn: Quat,
    staff_glow: f32,
    /// Her left elbow's bend in degrees.
    caller_elbow_l: f32,
    /// Rings on the ground at the caller and at the spot, 0 hidden.
    circle: f32,
    circle_spot: f32,
    crystal: [f32; CRYSTALS],
    crystal_glow: f32,
    crystal_centre: bool,
    shafts: f32,
    spirit: bool,
    spirit_at: Vec3,
    spirit_yaw: f32,
    spirit_lean: f32,
    head_yaw: f32,
    /// How far her head tips back, in degrees.
    head_tilt: f32,
    /// Degrees her right elbow bends, and degrees she bends forward at the waist.
    elbow_r: f32,
    bow: f32,
    /// How far her skirt flares out, 0 to 1.
    skirt: f32,
    /// The same for the caller's skirt.
    caller_skirt: f32,
    /// How far her left hand has come up to her nose, 0 to 1.
    touch: f32,
    eyes_open: bool,
    crest: f32,
    worn_cloak: bool,
    shoulder_l: Quat,
    elbow_l: f32,
    wrist_l: Quat,
    hand: Hand,
    shoulder_r: Quat,
    /// The thrown cloak: where, how it is turned, and how much it folds (0 to 1).
    cloak: Option<(Vec3, Quat, f32)>,
    /// How far the cloak has settled over the caller's arm.
    cloak_land: f32,
    /// Where shards fly from, how long ago, and their size.
    shards: Option<(Vec3, f32, f32)>,
    bubble: f32,
    halo: f32,
    orb: f32,
    orb_at: Vec3,
    motes: [Option<Vec3>; MOTES],
    mote_size: f32,
    /// Seconds of wind, or none.
    wind: Option<f32>,
    frost_disc: f32,
    frozen: f32,
    ice: [f32; ICE],
    beast_tilt: f32,
    /// Seconds since the snap, or none.
    snap_ring: Option<f32>,
    mirror: Mirror,
    /// The light behind the figure in the haze, in the world.
    haze_light: Vec3,
    /// How fast the spirit turns (degrees a second) and falls (metres a second),
    /// and where her arms were a moment ago. `look` fills these in.
    spin: f32,
    fall: f32,
    /// How far her lips are parted, 0 to 1.
    mouth: f32,
    /// How far her lids are down when her eyes are open, 0 to 1, and whether she blinks.
    shut: f32,
    blinks: bool,
    /// Degrees her chest is turned (her left shoulder forward), and how far she
    /// sinks at the knees, 0 to 1.
    twist: f32,
    dip: f32,
    was_shoulder_l: Quat,
    was_shoulder_r: Quat,
    was_elbow_l: f32,
    damage: bool,
    /// The beast's death, 0 to 1: it rolls over, then it goes.
    beast_dead: f32,
    /// The two other fighters: on the field, and seconds into their run off it.
    party: bool,
    party_run: Option<f32>,
}
impl Look {
    /// The battle at rest, seen from the side.
    fn battle(time: f32, spirit: bool) -> Self {
        let sway = math::sin(time * 0.4) * 0.25;
        Look {
            shot: 0,
            eye: CAM_EYE + v(0.0, 0.0, sway),
            aim: CAM_AIM,
            fov: CAM_FOV,
            dark: 0.0,
            caller_yaw: 90.0,
            caller_arm_l: rx(8.0 + math::sin(time * 1.5) * 2.5),
            staff_at: v(0.3, 1.0, -0.22),
            staff_turn: Quat::IDENTITY,
            staff_glow: 0.0,
            caller_elbow_l: 14.0,
            circle: 0.0,
            circle_spot: 0.0,
            crystal: [0.0; CRYSTALS],
            crystal_glow: 0.0,
            crystal_centre: true,
            shafts: 0.0,
            spirit,
            spirit_at: SPOT + v(0.0, math::sin(time * 1.3) * 0.015, 0.0),
            spirit_yaw: 90.0,
            spirit_lean: math::sin(time * 0.9) * 1.5,
            head_yaw: math::sin(time * 0.5) * 8.0,
            head_tilt: 0.0,
            touch: 0.0,
            elbow_r: 10.0,
            bow: 0.0,
            skirt: 0.0,
            caller_skirt: 0.0,
            eyes_open: true,
            crest: 0.3,
            worn_cloak: false,
            shoulder_l: rz(-10.0 + math::sin(time * 1.3) * 3.0),
            elbow_l: 12.0 + math::sin(time * 1.3 + 1.0) * 5.0,
            wrist_l: Quat::IDENTITY,
            hand: HAND_OPEN,
            shoulder_r: rz(10.0 - math::sin(time * 1.3) * 3.0),
            cloak: None,
            cloak_land: 0.0,
            shards: None,
            bubble: 0.0,
            halo: 0.0,
            orb: 0.0,
            orb_at: Vec3::ZERO,
            motes: [None; MOTES],
            mote_size: 1.0,
            wind: None,
            frost_disc: 0.0,
            frozen: 0.0,
            ice: [0.0; ICE],
            beast_tilt: 0.0,
            snap_ring: None,
            mirror: Mirror::default(),
            haze_light: SPOT,
            spin: 0.0,
            fall: 0.0,
            mouth: 0.0,
            shut: 0.0,
            blinks: true,
            twist: 0.0,
            dip: 0.0,
            was_shoulder_l: rz(-10.0),
            was_shoulder_r: rz(10.0),
            was_elbow_l: 12.0,
            damage: false,
            beast_dead: 0.0,
            party: !spirit,
            party_run: None,
        }
    }
}

/// Where the summoned spirit is while she comes down: high above the spot,
/// then into the middle crystal.
fn descent(t: f32) -> f32 {
    if t < 14.0 {
        mix(26.0, 9.0, seg(t, 10.5, 14.0))
    } else {
        let x = seg(t, 14.0, 16.6);
        9.0 * (1.0 - x) * (1.0 - x)
    }
}
/// The thrown cloak's path from the spirit to the caller's arms.
fn cloak_path(t: f32) -> (Vec3, Quat, f32) {
    let u = k(t, 23.2, 27.6);
    let from = SPOT + v(-0.2, 1.7, 0.4);
    let to = CALLER + v(0.0, 1.22, 0.42);
    // Thrown, it tumbles for a moment; then it floats down like a sheet,
    // rocking from side to side, and settles flat.
    let tumble = 1.0 - k(t, 23.3, 24.5);
    let loose = 1.0 - k(t, 26.6, 27.6);
    let rock = math::sin(t * 2.3);
    let drift = v(0.3 * rock, 0.0, 0.18 * math::cos(t * 1.4)) * loose * (1.0 - tumble);
    let at = from.lerp(to, u) + v(0.0, 4.2 * math::sin(PI * u), 0.0) + drift;
    let turn = ry(18.0 * math::sin(t * 0.8) * loose)
        * rx((math::cos(t * 1.4) * 10.0 + math::sin(t * 5.0) * 60.0 * tumble) * loose)
        * rz((-rock * 16.0 + math::cos(t * 3.7) * 45.0 * tumble) * loose);
    (at, turn, 0.25 + 0.45 * loose * k(t, 23.2, 23.9))
}

/// The summon: the caller's ritual, the ice, the descent, the mirror, the
/// shatter and the thrown cloak. `t` is seconds from its start.
fn summon(t: f32, time: f32) -> Look {
    let mut l = Look::battle(time, false);
    let head = CALLER + v(0.0, CALLER_HEAD, 0.0);
    l.dark = k(t, 0.0, 1.5) * (1.0 - k(t, 28.5, 29.8));
    l.caller_yaw = mix(90.0, 180.0, k(t, 0.2, 1.3) * (1.0 - k(t, 28.5, 28.6)));
    // The other two leave the field to the spirit.
    l.party = t < PARTY_GONE;
    l.party_run = Some(t);

    // The caller: arms wide, arms in, staff up, staff planted, then the catch.
    let wide = k(t, 1.5, 2.4) * (1.0 - k(t, 3.5, 4.6));
    let up = k(t, 5.5, 7.0) * (1.0 - k(t, 8.0, 8.35));
    let plant = k(t, 8.0, 8.35) * (1.0 - k(t, 25.5, 26.5));
    let catch = k(t, 26.0, 27.0) * (1.0 - k(t, 28.5, 28.6));
    l.caller_arm_l = rx(8.0)
        .slerp(rz(-100.0), wide)
        .slerp(rx(40.0) * rz(-25.0), plant)
        .slerp(rx(32.0) * rz(-8.0), catch);
    l.caller_elbow_l = mix(14.0, 78.0, catch);
    l.staff_at = v(0.3, 1.0, -0.22)
        .lerp(v(0.82, 1.5, 0.0), wide)
        .lerp(v(0.26, 2.35, -0.02), up)
        .lerp(v(0.3, 0.98, -0.42), plant)
        .lerp(v(0.42, 1.0, 0.1), catch);
    l.staff_turn = Quat::IDENTITY
        .slerp(rz(-38.0), wide)
        .slerp(Quat::IDENTITY, up.max(plant));
    l.staff_glow = k(t, 5.8, 7.5) * (1.0 - k(t, 9.0, 10.5));
    l.circle = pop(t, 1.5, 2.3) * (1.0 - k(t, 8.4, 9.2));
    // The circle's wind lifts her skirt a little.
    l.caller_skirt = 0.35 * k(t, 1.5, 2.6) * (1.0 - k(t, 8.4, 9.6));
    l.circle_spot = pop(t, 6.8, 7.6) * (1.0 - k(t, 8.4, 9.0));

    // The ice: the middle crystal, then the six around it.
    for (i, g) in l.crystal.iter_mut().enumerate() {
        let at = if i == 0 { 8.3 } else { 8.85 + 0.07 * i as f32 };
        *g = if t < 22.0 { pop(t, at, at + 0.45) } else { 0.0 };
    }
    l.crystal_glow = k(t, 17.0, 19.0);
    l.shafts = k(t, 10.5, 11.5) * (1.0 - k(t, 15.0, 16.5));

    // The spirit: down from the sky in her cloak, into the ice.
    l.spirit = t >= 10.5;
    l.spirit_at = SPOT + v(0.0, descent(t), 0.0);
    l.spirit_yaw = if t < 16.6 {
        180.0 + (16.6 - t) * 60.0
    } else if t < 28.5 {
        180.0
    } else {
        90.0
    };
    l.spirit_lean = 12.0 * (1.0 - k(t, 15.6, 16.6));
    // The skirt billows on the way down and settles when she lands.
    l.skirt = 0.55 * (1.0 - k(t, 15.8, 17.2));
    l.worn_cloak = t < 23.2;
    // In the mirror her eyes open once, at once, and she does not blink: a lid
    // that is part way shows as a disc that shrinks in the eye.
    l.eyes_open = t >= 20.2;
    l.blinks = t >= 23.0;
    l.crest = mix(0.15, 0.6, k(t, 22.0, 22.6));
    let toss = k(t, 23.2, 23.6) * (1.0 - k(t, 24.0, 25.0));
    // Her arm stays in the cloak until it leaves her, then throws it off, elbow bent.
    l.elbow_l = mix(if t < 23.2 { 4.0 } else { l.elbow_l }, 40.0, toss);
    l.shoulder_l = rz(if t < 23.2 { -4.0 } else { -10.0 }).slerp(rz(-115.0) * rx(30.0) * ry(90.0), toss);
    // In the air her head is bowed; near the ice she looks up. Her arms stay in the cloak.
    let hang = 1.0 - k(t, 15.2, 16.6);
    l.head_tilt = -16.0 * hang + 22.0 * k(t, 14.6, 15.8) * (1.0 - k(t, 16.0, 17.0));
    // The cloak floats down, settles over her arm, and is gone when the battle
    // comes back.
    // Her eyes follow the cloak up and away, then come back.
    let watch = k(t, 23.3, 24.2) * (1.0 - k(t, 26.2, 27.4));
    l.head_tilt += 17.0 * watch;
    l.head_yaw = mix(l.head_yaw, -28.0, watch);
    if (23.2..28.5).contains(&t) {
        l.cloak = Some(cloak_path(t));
        l.cloak_land = k(t, 26.4, 27.7);
    }
    if (22.0..24.8).contains(&t) {
        l.shards = Some((SPOT + v(0.0, 1.6, 0.0), t - 22.0, 1.0));
    }
    l.mirror.flash = (1.0 - seg(t, 8.3, 8.8)) * if t >= 8.3 { 0.5 } else { 0.0 }
        + (1.0 - seg(t, 22.0, 22.5)) * if t >= 22.0 { 1.0 } else { 0.0 }
        + k(t, 15.7, 16.0) * (1.0 - seg(t, 16.0, 16.5));

    // She comes down through a bright mist, a silhouette against its light.
    // It ends in a flash, at the cut to the ice.
    l.mirror.haze = if t < 16.0 { k(t, 10.5, 11.3) } else { 0.0 };
    l.haze_light = l.spirit_at + v(0.0, 1.9, 0.0);

    let spirit_head = l.spirit_at + v(0.0, SPIRIT_HEAD, 0.0);
    if t < 1.5 {
        // From the battle, in towards the caller.
        let u = k(t, 0.0, 1.5);
        l.shot = 1;
        l.eye = CAM_EYE.lerp(CALLER + v(0.0, 1.0, 7.5), u);
        l.aim = CAM_AIM.lerp(CALLER + v(0.0, 1.3, 0.0), u);
        l.fov = mix(CAM_FOV, 45.0, u);
    } else if t < 3.5 {
        // Front and low: the arms go wide.
        let u = seg(t, 1.5, 3.5);
        l.shot = 2;
        l.eye = CALLER + v(0.0, mix(0.6, 0.8, u), mix(4.6, 3.8, u));
        l.aim = CALLER + v(0.0, 1.35, 0.0);
        l.fov = 50.0;
    } else if t < 5.5 {
        // Round the caller's face, from the front to behind.
        let u = k(t, 3.5, 5.5);
        l.shot = 3;
        l.eye = orbit(head, mix(70.0, -80.0, u), mix(0.95, 1.5, u), mix(0.02, 0.3, u));
        l.aim = head + v(0.0, mix(0.0, 0.25, u), 0.0);
        l.fov = 36.0;
    } else if t < 8.0 {
        // Behind and to the side, pulling away: the staff goes up.
        let u = k(t, 5.5, 8.0);
        l.shot = 4;
        l.eye = CALLER + v(mix(2.6, 5.0, u), mix(1.5, 2.4, u), mix(-2.6, -4.6, u));
        l.aim = CALLER + v(0.0, mix(1.6, 2.1, u), 0.0);
        l.fov = 48.0;
    } else if t < 10.5 {
        // Front: the ice bursts up behind the caller.
        let u = k(t, 8.0, 10.5);
        l.shot = 5;
        l.eye = CALLER + v(mix(-0.6, -0.2, u), mix(1.0, 1.3, u), mix(5.0, 7.5, u));
        l.aim = v(5.3, mix(1.6, 2.6, u), -1.5);
        l.fov = 52.0;
    } else if t < 14.0 {
        // Up past the crystal tips into the dark: she comes down the light.
        let u = k(t, 10.5, 13.6);
        l.shot = 6;
        l.eye = SPOT + v(-0.8, 2.0, 7.5);
        l.aim = SPOT + v(0.0, mix(4.0, 13.5, u), 0.0);
        l.fov = 55.0;
    } else if t < 16.0 {
        // Close on the falling figure, swinging round her.
        let u = seg(t, 14.0, 16.0);
        l.shot = 7;
        l.eye = orbit(l.spirit_at, mix(60.0, 150.0, u), 2.6, mix(-0.4, 1.4, u));
        l.aim = l.spirit_at + v(0.0, 1.1, 0.0);
        l.fov = 50.0;
    } else if t < 19.0 {
        // In towards the ice: she stands inside it.
        let u = k(t, 16.0, 19.0);
        l.shot = 8;
        l.eye = SPOT + v(mix(-2.2, -0.5, u), 1.7, mix(3.4, 2.3, u));
        l.aim = SPOT + v(0.0, 1.65, 0.0);
        l.fov = 46.0;
    } else if t < 22.0 {
        // The mirror: her face again in every shard.
        let u = seg(t, 19.0, 22.0);
        l.shot = 9;
        // No ice round her here: a bright crystal behind the head flickers in
        // every shard as the camera moves.
        l.crystal = [0.0; CRYSTALS];
        l.crystal_centre = false;
        l.head_yaw = mix(-55.0, 35.0, k(t, 19.0, 21.6));
        l.eye = spirit_head + v(mix(-0.25, 0.25, u), 0.04, mix(1.25, 1.05, u));
        l.aim = spirit_head + v(0.0, 0.02, 0.0);
        l.fov = 30.0;
        l.mirror.amount = 1.0;
        l.mirror.frost = (1.0 - k(t, 19.0, 20.0)).max(k(t, 21.5, 22.0));
        l.mirror.spread = k(t, 21.2, 22.0);
    } else if t < 24.5 {
        // The ice flies apart; she throws the cloak.
        let u = k(t, 22.0, 24.5);
        l.shot = 10;
        l.eye = SPOT + v(mix(-3.2, -4.4, u), 1.5, mix(2.6, 3.4, u));
        l.aim = SPOT + v(0.0, mix(1.6, 2.0, u), 0.0);
        l.fov = 50.0;
    } else if t < 26.5 {
        // From above, with the cloak.
        let at = cloak_path(t).0;
        l.shot = 11;
        l.eye = at + v(0.6, 4.5, 2.2);
        l.aim = at;
        l.fov = 50.0;
    } else if t < 28.5 {
        // Above the caller: the cloak comes down into her arms.
        let u = k(t, 26.5, 28.5);
        l.shot = 12;
        l.eye = CALLER + v(0.3, mix(6.0, 4.2, u), mix(3.2, 2.8, u));
        // Once it rests on her arm, the camera pans away toward the field.
        l.aim = CALLER + v(-5.5 * k(t, 27.7, 28.5), 1.2, 0.2);
        l.fov = 45.0;
    } else {
        l.shot = 13;
    }
    l
}

/// The finishing move: the breath, the spin, the sphere, the freeze, the
/// finger snap and the shatter. `t` is seconds from its start.
fn overdrive(t: f32, time: f32) -> Look {
    let mut l = Look::battle(time, true);
    l.spirit_at = SPOT;
    let head = SPOT + v(0.0, SPIRIT_HEAD, 0.0);
    let target = BEAST + v(0.0, 1.5, 0.0);
    l.dark = k(t, 0.0, 1.0) * (1.0 - k(t, 26.0, 27.3));

    // Her left arm, the one towards the camera, leads; the right one answers it.
    // Each line is one pose, and how much of it she is in.
    let lips = k(t, 1.2, 2.1) * (1.0 - k(t, 2.9, 3.3));
    // The hand leaves her lips and follows the breath out, palm up.
    let sweep = k(t, 2.85, 3.35) * (1.0 - k(t, 3.4, 4.1));
    let wide = k(t, 3.5, 4.3) * (1.0 - k(t, 6.4, 7.2));
    // In the middle of the first spin the arms come in to her chest, and open again.
    let fold = k(t, 4.9, 5.4) * (1.0 - k(t, 5.8, 6.4));
    let cross = k(t, 6.6, 7.6) * (1.0 - k(t, 9.4, 9.9));
    // Through the second spin the crossed arms open low, palms out.
    let unfold = k(t, 7.8, 9.1) * (1.0 - k(t, 9.4, 9.9));
    let over = k(t, 9.5, 10.3) * (1.0 - k(t, 11.4, 12.2));
    // The light comes down between her hands and she holds it.
    let hold = k(t, 11.4, 12.2) * (1.0 - k(t, 12.3, 12.62));
    // She draws it back, throws it, and lets the arm come down after it.
    let wind = k(t, 12.25, 12.62) * (1.0 - k(t, 12.68, 12.84));
    let thrust = k(t, 12.68, 12.86) * (1.0 - k(t, 16.5, 17.5));
    let follow = k(t, 13.5, 15.2) * (1.0 - k(t, 16.5, 17.5));
    let reach = k(t, 19.0, 19.7) * (1.0 - k(t, 22.0, 23.0));
    l.shoulder_l = rz(-10.0)
        .slerp(rz(22.0) * rx(48.0), lips)
        .slerp(rz(-52.0) * rx(58.0), sweep)
        .slerp(rz(-112.0) * rx(-17.0), wide)
        .slerp(rz(-26.0) * rx(40.0), fold)
        .slerp(rz(40.0) * rx(50.0), cross)
        .slerp(rz(-60.0) * rx(20.0), unfold)
        .slerp(rx(176.0), over)
        .slerp(rz(15.0) * rx(80.0), hold)
        .slerp(rz(-42.0) * rx(30.0), wind)
        .slerp(rz(-7.0) * rx(101.0), thrust)
        .slerp(rz(-9.0) * rx(84.0), follow)
        .slerp(rx(74.0), reach);
    l.elbow_l = [(150.0, lips), (34.0, sweep), (20.0, wide), (108.0, fold), (95.0, cross), (40.0, unfold), (9.0, over), (70.0, hold), (118.0, wind), (11.0, thrust), (18.0, follow)]
        .into_iter()
        .fold(12.0, |at, (to, part)| mix(at, to, part));
    // The snap: the hand is held up, pinched; then the wrist drops and the arm
    // with it, as the middle finger strikes the palm.
    const SNAP: f32 = 20.3;
    let flick = k(t, SNAP, SNAP + 0.14);
    l.elbow_l = mix(l.elbow_l, mix(38.0, 24.0, flick), reach);
    l.wrist_l = Quat::IDENTITY
        .slerp(rx(-30.0), sweep)
        .slerp(rx(-24.0) * rz(8.0), wide)
        .slerp(rx(-28.0), unfold)
        .slerp(rx(-34.0), hold)
        .slerp(rx(-38.0), thrust * (1.0 - follow))
        .slerp(rx(22.0), follow)
        .slerp(ry(-30.0) * rx(mix(42.0, -22.0, flick)), reach);
    l.shoulder_r = rz(10.0)
        .slerp(rz(-10.0) * rx(16.0), lips)
        .slerp(rz(84.0) * rx(-9.0), wide)
        .slerp(rz(26.0) * rx(40.0), fold)
        .slerp(rz(-40.0) * rx(50.0), cross)
        .slerp(rz(56.0) * rx(15.0), unfold)
        .slerp(rz(150.0) * ry(-90.0), over)
        .slerp(rz(22.0) * rx(46.0), hold)
        .slerp(rz(10.0) * rx(72.0), wind)
        .slerp(rz(24.0) * rx(-24.0), thrust)
        .slerp(rz(18.0) * rx(-10.0), follow)
        .slerp(rz(17.0) * rx(-12.0), reach);
    l.elbow_r = [(50.0, lips), (30.0, wide), (108.0, fold), (100.0, cross), (36.0, unfold), (85.0, over), (78.0, hold), (26.0, wind), (42.0, thrust), (26.0, follow), (36.0, reach)]
        .into_iter()
        .fold(10.0, |at, (to, part)| mix(at, to, part));
    // Her whole body is in it: she sinks before a spin and the throw, turns her
    // shoulder back for the throw and through with it, and bows after it.
    l.twist = -24.0 * wind + 30.0 * thrust * (1.0 - 0.6 * follow) + 10.0 * sweep - 8.0 * lips + 7.0 * reach;
    l.dip = (k(t, 4.3, 4.8) * (1.0 - k(t, 4.8, 5.3)))
        .max(0.6 * k(t, 6.5, 6.8) * (1.0 - k(t, 6.8, 7.3)))
        .max(wind)
        .max(0.55 * thrust * (1.0 - follow))
        .max(0.5 * past(t, 6.35).abs())
        .max(0.5 * past(t, 9.15).abs());
    // She leans forward into the breath, and farther as she blows.
    let blow = k(t, 1.9, 2.3) * (1.0 - k(t, 2.95, 3.25));
    l.bow = 19.0 * thrust * (1.0 - 0.35 * follow) - 13.0 * wind + 9.0 * past(t, 12.85) * (1.0 - k(t, 16.5, 17.5)) + 9.0 * lips + 8.0 * blow + 5.0 * hold;
    l.hand = HAND_OPEN
        .to(HAND_BREATH, lips)
        .to(HAND_PINCH, k(t, 19.3, 19.8) * (1.0 - k(t, 22.0, 23.0)))
        .to(
            HAND_SNAPPED,
            seg(t, SNAP, SNAP + 0.05) * (1.0 - k(t, 22.0, 23.0)),
        );
    if (SNAP..SNAP + 1.2).contains(&t) {
        l.snap_ring = Some(t - SNAP);
    }
    l.eyes_open = !(1.0..3.2).contains(&t) && !(17.0..18.2).contains(&t);
    // Along the crest and in profile her eyes open once; no other blink in those shots.
    l.blinks = !(17.0..21.5).contains(&t);
    // Her chin comes up a little from the lean, so her face is level over the palm.
    l.head_tilt = 7.0 * k(t, 0.9, 1.7) * (1.0 - k(t, 2.9, 3.3));
    l.touch = lips;
    // Her lips part while she blows.
    l.mouth = k(t, 1.9, 2.1) * (1.0 - k(t, 2.95, 3.15));
    // She looks up at her hands, down at the light she holds, and after the throw.
    l.head_tilt += 20.0 * over + 12.0 * thrust + 9.0 * wide - 15.0 * hold - 6.0 * sweep;
    l.head_yaw += 14.0 * sweep - 18.0 * wind + 10.0 * reach;
    l.crest = mix(0.3, 1.0, k(t, 3.3, 4.0)) * mix(1.0, 0.45, k(t, 16.5, 17.5));
    // Before each spin she winds up the other way, and she comes out of it a
    // little past the front before she settles.
    l.spirit_yaw = 90.0 + 360.0 * k(t, 4.8, 6.4) + 360.0 * k(t, 6.8, 9.2)
        - 16.0 * k(t, 4.3, 4.8) * (1.0 - k(t, 4.8, 5.1))
        + 14.0 * past(t, 6.35)
        + 12.0 * past(t, 9.15);
    // Each spin throws the skirt out; it falls back as the spin slows.
    let (a, b) = (seg(t, 4.8, 6.6), seg(t, 6.8, 9.5));
    l.skirt = (0.9 * 4.0 * a * (1.0 - a)).max(0.7 * 4.0 * b * (1.0 - b));

    // The sphere round her, the ring above it and the light in her hand.
    l.bubble = pop(t, 6.6, 7.8) * (1.0 - k(t, 12.7, 13.0));
    l.halo = pop(t, 9.6, 10.3) * (1.0 - k(t, 12.7, 13.1));
    if t < 3.2 {
        l.mote_size = 0.3;
    }
    for (i, mote) in l.motes.iter_mut().enumerate() {
        let f = i as f32;
        if (2.1..3.1).contains(&t) && i < 4 {
            // Her breath, off the palm that she holds out before her lips.
            let age = t - 2.1 - f * 0.1;
            if age > 0.0 {
                *mote = Some(
                    head + v(
                        -0.44 - age * 0.9,
                        -0.15 + age * (0.05 + 0.1 * (f - 1.5)),
                        -0.03 + 0.02 * f + age * 0.06 * (f - 1.5),
                    ),
                );
            }
        } else if (6.8..12.8).contains(&t) {
            let a = t * (1.6 + 0.2 * f) + f * 0.8;
            let r = 1.25 * l.bubble.min(1.0);
            *mote = Some(
                SPOT + v(
                    r * math::cos(a),
                    1.3 + 0.9 * math::sin(a * 0.7 + f),
                    r * math::sin(a),
                ),
            );
        }
    }
    let hand_up = SPOT + v(-0.05, 2.55, 0.25);
    let hand_out = SPOT + v(-0.8, 1.45, 0.25);
    l.orb = k(t, 10.0, 11.0) * (1.0 + 0.6 * k(t, 11.4, 12.6)) * (1.0 - k(t, 13.3, 13.7));
    l.orb_at = hand_up
        .lerp(hand_out, k(t, 11.4, 12.4))
        .lerp(target, k(t, 12.8, 13.5));

    // The cold reaches the beast: wind, frost on the ground, then ice.
    if (12.8..17.0).contains(&t) {
        l.wind = Some(t - 12.8);
    }
    l.frost_disc = k(t, 13.6, 15.2) * (1.0 - k(t, 21.5, 23.0));
    l.frozen = k(t, 13.8, 15.6) * (1.0 - k(t, 21.5, 22.2));
    for (i, g) in l.ice.iter_mut().enumerate() {
        let at = 15.0 + 0.12 * i as f32;
        *g = if t < 21.5 { pop(t, at, at + 0.4) } else { 0.0 };
    }
    if (21.5..24.5).contains(&t) {
        l.shards = Some((target, t - 21.5, 1.6));
        let age = t - 21.5;
        l.beast_tilt = -9.0 * math::sin(age * 9.0) / (1.0 + age * age * 6.0);
    }
    l.damage = (21.8..24.4).contains(&t);
    // The blow kills it: it rolls over and goes up as lights.
    l.beast_dead = seg(t, 23.0, 25.8);
    if t >= 24.2 {
        l.mote_size = 3.0;
        for (i, mote) in l.motes.iter_mut().enumerate() {
            let age = t - 24.2 - 0.12 * i as f32;
            if (0.0..2.6).contains(&age) {
                let out = v(hash(i, 3.0) * 4.0 - 2.0, 0.6 + age * (1.2 + hash(i, 5.0)), hash(i, 7.0) * 2.4 - 1.2);
                *mote = Some(BEAST + out + v(math::sin(age * 3.0 + i as f32) * 0.3, 0.0, 0.0));
            }
        }
    }
    l.mirror.flash = (1.0 - seg(t, 12.8, 13.2)) * if t >= 12.8 { 0.2 } else { 0.0 }
        + (1.0 - seg(t, SNAP, SNAP + 0.25)) * if t >= SNAP { 0.12 } else { 0.0 }
        + (1.0 - seg(t, 21.5, 22.0)) * if t >= 21.5 { 1.0 } else { 0.0 };

    if t < 1.0 {
        // From the battle, in towards the spirit.
        let u = k(t, 0.0, 1.0);
        l.shot = 21;
        l.eye = CAM_EYE.lerp(SPOT + v(-3.0, 1.7, 3.4), u);
        l.aim = CAM_AIM.lerp(SPOT + v(0.0, 1.4, 0.0), u);
        l.fov = mix(CAM_FOV, 46.0, u);
    } else if t < 3.0 {
        // Her face, eyes shut: the hand comes to her lips.
        let u = seg(t, 1.0, 3.0);
        l.shot = 22;
        // Level with her face: a camera below it made her look as if she leaned back.
        l.eye = head + v(mix(-0.95, -1.05, u), 0.03, 0.8);
        l.aim = head + v(-0.12, -0.07, -0.06);
        l.fov = 28.0;
    } else if t < 4.5 {
        // From behind her round to the front: the arms go wide.
        let u = k(t, 3.0, 4.5);
        l.shot = 23;
        l.eye = orbit(SPOT, mix(25.0, 150.0, u), 3.3, 1.6);
        l.aim = SPOT + v(0.0, 1.4, 0.0);
        l.fov = 46.0;
    } else if t < 6.5 {
        // Behind her at the waist, the beast beyond: she spins. Her feet are out of
        // the frame, so she does not look as if she turns on a stand.
        let u = seg(t, 4.5, 6.5);
        l.shot = 24;
        l.eye = SPOT + v(mix(1.9, 1.6, u), 1.3, mix(0.9, 0.6, u));
        l.aim = SPOT + v(-3.0, 1.6, -0.3);
        l.fov = 46.0;
    } else if t < 9.5 {
        // Round the sphere as it closes over her.
        let u = seg(t, 6.5, 9.5);
        l.shot = 25;
        l.eye = orbit(SPOT, mix(200.0, 380.0, u), mix(3.1, 2.7, u), mix(1.5, 2.3, u));
        l.aim = SPOT + v(0.0, 1.9, 0.0);
        l.fov = 40.0;
    } else if t < 11.0 {
        // Front and wide: the hand goes up under the ring.
        let u = k(t, 9.5, 11.0);
        l.shot = 26;
        l.eye = SPOT + v(mix(-7.0, -6.0, u), 1.1, 1.2);
        l.aim = SPOT + v(0.0, 2.4, 0.0);
        l.fov = 50.0;
    } else if t < 13.5 {
        // Beside her: the light comes down and she throws it.
        let u = k(t, 11.0, 13.5);
        l.shot = 27;
        l.eye = SPOT + v(mix(-1.4, -2.4, u), mix(1.75, 1.6, u), mix(2.9, 2.3, u));
        l.aim = SPOT + v(mix(-0.2, -0.8, u), 1.6, 0.0);
        l.fov = 44.0;
    } else if t < 17.0 {
        // The beast in the wind, freezing.
        let u = k(t, 13.5, 17.0);
        l.shot = 28;
        l.eye = BEAST + v(mix(6.5, 5.0, u), mix(1.0, 1.4, u), mix(5.5, 4.2, u));
        l.aim = BEAST + v(0.4, 1.3, 0.0);
        l.fov = 46.0;
    } else if t < 19.0 {
        // Along the crest to her face.
        let u = k(t, 17.0, 19.0);
        l.shot = 29;
        l.eye = head + v(mix(1.0, -0.35, u), 0.08, 1.1);
        l.aim = head + v(mix(0.55, -0.15, u), 0.05, 0.0);
        l.fov = 30.0;
    } else if t < 21.5 {
        // Her profile on the right, the arm out to the left: the snap.
        let u = k(t, 19.0, 21.5);
        l.shot = 30;
        l.eye = head + v(mix(-0.46, -0.5, u), -0.06, mix(1.7, 1.55, u));
        l.aim = head + v(-0.5, -0.1, 0.0);
        l.fov = 27.0;
        if t >= 19.8 {
            // Close on the hand for the snap itself.
            l.eye = head + v(-0.8, mix(-0.23, -0.27, u), 1.0);
            l.aim = head + v(-0.74, -0.26, 0.25);
            l.fov = 24.0;
        }
    } else if t < 26.0 {
        // Wide on the beast: the ice goes, and then the beast.
        let u = k(t, 21.5, 26.0);
        l.shot = 31;
        l.eye = BEAST + v(mix(4.0, 5.5, u), mix(2.0, 2.8, u), mix(8.5, 11.0, u));
        l.aim = BEAST + v(0.0, 1.7, 0.0);
        l.fov = 46.0;
    } else {
        l.shot = 32;
    }
    l
}

/// After the kill: round to the front of the two of them. The spirit lifts
/// an arm and the caller her staff.
fn victory(t: f32, time: f32) -> Look {
    let mut l = Look::battle(time, true);
    l.shot = 40;
    l.beast_dead = 1.0;
    let mid = (SPOT + CALLER) * 0.5 + v(0.0, 2.0, 0.0);
    let turn = deg(mix(75.0, 25.0, k(t, 0.0, 6.0)));
    let front = mid + v(-7.5 * math::cos(turn), -1.3, 7.5 * math::sin(turn));
    let u = k(t, 0.0, 1.6);
    l.eye = CAM_EYE.lerp(front, u);
    l.aim = CAM_AIM.lerp(mid, u);
    l.fov = mix(CAM_FOV, 44.0, u);
    let lift = k(t, 1.4, 2.2);
    let wave = math::sin(time * 2.2) * 6.0 * lift;
    l.shoulder_l = l.shoulder_l.slerp(rz(-158.0 + wave) * rx(12.0), lift);
    l.elbow_l = mix(l.elbow_l, 20.0, lift);
    l.hand = HAND_OPEN;
    l.crest = mix(0.3, 0.75, lift);
    l.head_yaw = mix(l.head_yaw, -25.0, lift);
    let cheer = k(t, 1.9, 2.8);
    l.staff_at = l.staff_at.lerp(v(0.26, 2.35 + 0.03 * math::sin(time * 2.2), -0.02), cheer);
    l.staff_glow = cheer * 0.4;
    l
}

/// The look for this scene and moment.
fn look(scene: u32, t: f32, time: f32) -> Look {
    let mut l = staged(scene, t, time);
    // What she did a moment ago: her hair, her skirt and her hands come after her.
    const AGO: f32 = 0.14;
    if t > AGO {
        let was = staged(scene, t - AGO, time - AGO);
        l.spin = (l.spirit_yaw - was.spirit_yaw) / AGO;
        l.fall = (was.spirit_at.y - l.spirit_at.y) / AGO;
        l.was_shoulder_l = was.shoulder_l;
        l.was_shoulder_r = was.shoulder_r;
        l.was_elbow_l = was.elbow_l;
    }
    l
}
fn staged(scene: u32, t: f32, time: f32) -> Look {
    match scene {
        SUMMON => summon(t, time),
        OVERDRIVE => overdrive(t, time),
        READY => Look::battle(time, false),
        DONE => victory(t, time),
        _ => Look::battle(time, true),
    }
}

/// Mira's upper arm and her forearm to the palm, in metres; and where on the
/// staff she holds it, from its middle.
const ARM: (f32, f32) = (0.28, 0.33);
const GRIP: f32 = -0.12;
/// A swing past the mark that dies away: 0 before `at`, then a fading wave.
fn past(t: f32, at: f32) -> f32 {
    let age = t - at;
    if age < 0.0 { 0.0 } else { math::sin(age * 7.0) * math::exp(-age * 4.0) }
}

/// Degrees the hand rolls about its fingers so its palm is up under her lips.
/// Degrees the bent arm swings about the line from shoulder to hand.
const ELBOW_OUT: f32 = 35.0;

/// The turn that takes the X axis to `x` and the Y axis to `y` (unit, at right angles).
fn frame(x: Vec3, y: Vec3) -> Quat {
    let a = Quat::from_rotation_arc(Vec3::X, x);
    let from = a * Vec3::Y;
    Quat::from_axis_angle(x, math::atan2(x.dot(from.cross(y)), from.dot(y))) * a
}

/// Which face of the hanging hand is its palm: 1 for the back (+z), -1 for the front.
const PALM: f32 = -1.0;
/// Where the heel of the hand is from her lips: to her right, below, ahead.
const BREATH_AT: (f32, f32, f32) = (0.0, 0.05, 0.13);

/// How far her eyes are shut by a blink at `time`, 0 to 1: one every few seconds.
fn blink(time: f32) -> f32 {
    let one = |at: f32| if (0.0..0.24).contains(&at) { math::sin(at / 0.24 * PI) } else { 0.0 };
    one(time % 4.7).max(one((time + 2.1) % 11.3))
}

/// The models' arms rest raised by 45 degrees; the code poses them as hanging.
/// Poses a skirt's eight strips: a slow sway, `flare` (0 to 1) outward, and `hang`
/// to keep it falling straight when the figure leans.
fn skirt_pose(p: &mut rig::Posing, time: f32, flare: f32, hang: Quat) {
    for i in 0..8 {
        let a = i as f32 * std::f32::consts::TAU / 8.0;
        // Turning about this axis swings the strip outward.
        let axis = v(-math::cos(a), 0.0, math::sin(a));
        let sway = math::sin(time * 1.3 + i as f32 * 0.8) * 1.2 + math::sin(time * 2.1 + i as f32 * 2.3) * 0.6;
        let ripple = math::sin(time * 5.0 + i as f32 * 1.7) * 3.0 * flare;
        p.turn(&format!("skirt-{i}"), hang * Quat::from_axis_angle(axis, deg(sway + 20.0 * flare + ripple)));
        p.turn(&format!("skirt-{i}-b"), Quat::from_axis_angle(axis, deg(sway * 1.5 + 12.0 * flare - ripple)));
    }
}

const ARMS_DOWN: [(&str, Quat); 2] = [
    ("sh-l", Quat::from_xyzw(0.0, 0.0, 0.382_683_43, 0.923_879_5)),
    ("sh-r", Quat::from_xyzw(0.0, 0.0, -0.382_683_43, 0.923_879_5)),
];

/// Writes poses: on a cut every pose jumps, so nothing smears across it.
struct Stage<'a> {
    w: &'a mut World,
    cut: bool,
}
impl Stage<'_> {
    fn pose(&mut self, name: &str, at: Vec3, turn: Quat, scale: Vec3) {
        let pose = Transform {
            position: at,
            rotation: turn,
            scale,
        };
        if self.cut {
            let e = self.w.named(name).unwrap();
            self.w.teleport(e, pose);
        } else {
            *self.w.require_mut::<Transform>(name) = pose;
        }
    }
    fn at(&mut self, name: &str, at: Vec3, turn: Quat) {
        self.pose(name, at, turn, Vec3::ONE);
    }
    fn turn(&mut self, name: &str, turn: Quat) {
        let at = self.w.require::<Transform>(name).position;
        self.pose(name, at, turn, Vec3::ONE);
    }
    fn show(&mut self, name: &str, shown: bool) {
        let mut v = self.w.require_mut::<Visible>(name);
        if v.0 != shown {
            v.0 = shown;
        }
    }
    fn paint(&mut self, name: &str, material: Material) {
        let mut m = self.w.require_mut::<Material>(name);
        if *m != material {
            *m = material;
        }
    }
}

fn apply(w: &mut World, l: &Look, cut: bool) {
    let time = w.tick() as f32 / w.hz() as f32;
    let mut s = Stage { w, cut };

    // Camera and sky.
    let camera = Transform::at(l.eye.x, l.eye.y, l.eye.z).looking_at(l.aim, Vec3::Y);
    s.pose("camera", camera.position, camera.rotation, Vec3::ONE);
    {
        let mut c = s.w.require_mut::<Camera>("camera");
        if c.fov_y_degrees != l.fov {
            c.fov_y_degrees = l.fov;
        }
    }
    let sky = environment(l.dark);
    {
        let mut e = s.w.resource_mut::<Environment>();
        if *e != sky {
            *e = sky;
        }
    }
    for i in 0..CLOUDS {
        let lit = 1.0 - l.dark;
        // Some clouds are warm and pale, some a cold grey-green.
        let cold = hash(i, 37.0);
        let c = [mix(0.92, 0.5, cold), mix(0.8, 0.66, cold), mix(0.82, 0.7, cold)];
        for (j, (_, solid)) in CLOUD_SHELLS.iter().enumerate() {
            s.paint(
                &format!("cloud-{i}-{j}"),
                Material::rgb(mix(0.07, c[0], lit), mix(0.075, c[1], lit), mix(0.11, c[2], lit))
                    .emissive(mix(0.012, c[0] * 0.5, lit), mix(0.014, c[1] * 0.5, lit), mix(0.022, c[2] * 0.5, lit))
                    .rough(1.0)
                    .alpha(*solid),
            );
        }
    }
    {
        let lux = mix(9000.0, 2500.0, l.dark);
        // In a close shot of a face the sun casts no shadows: at that size the
        // shadow map marks the skin.
        let shadows = !matches!(l.shot, 3 | 9 | 22 | 29 | 30);
        {
            let mut fill = s.w.require_mut::<DirectionalLight>("fill");
            let lux = mix(3200.0, 1300.0, l.dark);
            if fill.illuminance != lux {
                fill.illuminance = lux;
            }
        }
        let mut sun = s.w.require_mut::<DirectionalLight>("sun");
        if sun.shadows != shadows {
            sun.shadows = shadows;
        }
        if sun.illuminance != lux {
            sun.illuminance = lux;
        }
    }
    {
        let mut mirror = l.mirror;
        if mirror.haze > 0.0 {
            // Where the light and the figure are for this camera.
            let f = (l.aim - l.eye).normalize();
            let r = f.cross(Vec3::Y).normalize();
            let u = r.cross(f);
            let d = l.haze_light - l.eye;
            let z = d.dot(f).max(0.01) * math::tan(deg(l.fov / 2.0));
            mirror.haze_at = [d.dot(r) / z, d.dot(u) / z];
            mirror.haze_depth = (l.spirit_at + v(0.0, 1.0, 0.0) - l.eye).dot(f);
            mirror.time = time;
        }
        let mut m = s.w.resource_mut::<Mirror>();
        if *m != mirror {
            *m = mirror;
        }
    }

    // The other two: at rest, or running off to the right.
    for (name, home, size, wait) in PARTY {
        s.show(name, l.party);
        let r = l.party_run.map_or(0.0, |t| (t - wait).max(0.0));
        let go = k(r, 0.0, 0.3);
        let stride = math::sin(r * 15.0) * go;
        let at = home + v(8.0 * r * r.min(1.0), 0.05 * stride.abs(), 0.0);
        let breath = math::sin(time * 1.6 + wait * 9.0) * 1.5 * (1.0 - go);
        s.pose(
            name,
            at,
            ry(mix(90.0, -90.0, go)) * rx(-14.0 * go) * rz(math::sin(time * 0.9 + wait * 20.0) * 2.0 * (1.0 - go)),
            Vec3::splat(size),
        );
        s.turn(&format!("{name}-leg-l"), rx(48.0 * stride));
        s.turn(&format!("{name}-leg-r"), rx(-48.0 * stride));
        s.turn(&format!("{name}-arm-l"), rx(6.0 + breath - 55.0 * stride));
        s.turn(&format!("{name}-arm-r"), rx(mix(38.0, 20.0, go) + breath + 40.0 * stride));
    }

    // The caller.
    s.at("caller", CALLER, ry(l.caller_yaw) * rz(math::sin(time * 0.8) * 1.2));
    // Her right hand holds the staff: the arm reaches for the grip, and the
    // staff sits where the hand got to.
    let mut staff_at = l.staff_at;
    let mut forearm = None;
    if let Some(r) = rig::Rig::of(s.w, "mira.model", &ARMS_DOWN) {
        let mut p = r.posing();
        let grip = l.staff_at + l.staff_turn * v(0.0, GRIP, 0.0);
        let (shoulder, _, _) = rig::reach(p.place("sh-r"), grip, ARM.0, ARM.1);
        // The collar moves the shoulder, so the arm reaches again from where it is now.
        p.arm("r", shoulder);
        let (shoulder, elbow, hand) = rig::reach(p.place("sh-r"), grip, ARM.0, ARM.1);
        staff_at = l.staff_at + hand - grip;
        let arm_r = shoulder * elbow;
        p.arm("r", shoulder);
        p.turn("el-r", elbow);
        p.arm("l", l.caller_arm_l);
        p.turn("el-l", rx(l.caller_elbow_l));
        let root = ry(l.caller_yaw);
        let (elbow, hand) = (CALLER + root * p.place("el-l"), CALLER + root * p.place("hand-l"));
        forearm = Some(((elbow + hand) / 2.0 + v(0.0, 0.05, 0.0), (hand - elbow).normalize_or(Vec3::X)));
        skirt_pose(&mut p, time, l.caller_skirt, Quat::IDENTITY);
        // Each sleeve turns round its forearm so that its deep side hangs toward the ground.
        for (cuff, arm) in [("cuff-r", arm_r), ("cuff-l", l.caller_arm_l * rx(l.caller_elbow_l))] {
            let down = (root * arm).inverse() * -Vec3::Y;
            let flat = Vec2::new(down.x, down.z).length();
            let twist = math::atan2(down.x, down.z) * k(flat, 0.15, 0.6);
            p.turn(cuff, Quat::from_rotation_y(twist) * rx(math::sin(time * 1.4) * 1.5));
        }
        p.turn("tail-0", rx(math::sin(time * 1.1) * 2.0));
        p.turn("tail-1", rx(math::sin(time * 1.1 - 0.8) * 3.0));
        for lid in ["lid-l", "lid-r"] {
            p.scale(lid, Vec3::splat(0.02));
        }
        p.write(s.w, "caller", cut);
    }
    s.at("ca-staff", staff_at, l.staff_turn);
    s.paint(
        "ca-staff-orb",
        Material::hex("#ffe9a8").emissive(
            1.0 + 9.0 * l.staff_glow,
            0.8 + 8.0 * l.staff_glow,
            0.4 + 6.0 * l.staff_glow,
        ),
    );
    for (name, at, size) in [("circle", CALLER, l.circle), ("circle-spot", SPOT, l.circle_spot)] {
        s.show(name, size > 0.01);
        s.pose(
            name,
            at + v(0.0, 0.13, 0.0),
            ry(time * 14.0),
            Vec3::splat(size.max(0.01)),
        );
    }

    // The summon's ice.
    for (i, &g) in l.crystal.iter().enumerate() {
        let name = format!("crystal-{i}");
        s.show(&name, g > 0.01 && (i != 0 || l.crystal_centre));
        let (at, turn, size) = crystal_pose(SPOT, i, 1.0);
        let size = v(size.x, size.y * g.max(0.01), size.z);
        s.pose(&name, at + turn * v(0.0, size.y / 2.0, 0.0), turn, size);
        let glow = l.crystal_glow;
        s.paint(
            &name,
            Material::hex("#cfe4ff")
                .emissive(0.12 + 0.9 * glow, 0.18 + 1.0 * glow, 0.3 + 1.2 * glow)
                .alpha(mix(0.45, 0.6, glow)),
        );
    }
    for i in 0..SHAFTS {
        let name = format!("shaft-{i}");
        s.show(&name, l.shafts > 0.01);
        s.paint(
            &name,
            Material::glow([0.8, 0.9, 1.2]).alpha(0.05 * l.shafts),
        );
    }

    // The spirit.
    s.show("spirit", l.spirit);
    // When she sinks at the knees her whole body comes down a little.
    let sunk = v(0.0, -0.07 * l.dip * SPIRIT_SIZE, 0.0);
    s.pose(
        "spirit",
        l.spirit_at + sunk,
        ry(l.spirit_yaw) * rx(-l.spirit_lean),
        Vec3::splat(SPIRIT_SIZE),
    );
    let mut tips = SPOT + v(-0.9, 1.7, 0.3);
    if let Some(r) = rig::Rig::of(s.w, "maiden.model", &ARMS_DOWN) {
        let mut p = r.posing();
        // She is alive: she breathes, her weight rests on one leg and shifts,
        // her head is never quite still, and she blinks.
        let breath = math::sin(time * 1.5);
        let shift = math::sin(time * 0.37) + 0.4 * math::sin(time * 0.83 + 1.0);
        let drift = v(math::sin(time * 0.61 + 2.0), math::sin(time * 0.47), math::sin(time * 0.53 + 4.0));
        p.turn("hips", rz(2.6 * shift) * ry(2.0 * drift.x + 0.25 * l.twist));
        p.turn("leg-l", rz(-2.6 * shift) * rx(-5.0 * (0.5 - 0.5 * shift).max(0.0)));
        p.turn("knee-l", rx(9.0 * (0.5 - 0.5 * shift).max(0.0)));
        p.turn("leg-r", rz(-2.6 * shift) * rx(-5.0 * (0.5 + 0.5 * shift).max(0.0)));
        p.turn("knee-r", rx(9.0 * (0.5 + 0.5 * shift).max(0.0)));
        if l.dip > 0.0 {
            for side in ["l", "r"] {
                p.turn(&format!("leg-{side}"), rx(-20.0 * l.dip));
                p.turn(&format!("knee-{side}"), rx(40.0 * l.dip));
            }
        }
        let spine = rz(-1.8 * shift) * ry(-1.4 * drift.x) * rx(-0.8 * breath);
        let chest = rz(-1.4 * shift) * rx(-1.6 * breath + 1.0 * drift.y);
        p.turn("neck", ry(l.head_yaw * 0.3 + 1.5 * drift.z) * rx(l.head_tilt * 0.4 + 0.8 * breath) * rz(0.9 * shift));
        p.turn("head", ry(l.head_yaw * 0.7 + 2.5 * drift.z) * rx(l.head_tilt * 0.6 + 2.0 * drift.y) * rz(1.2 * shift + 1.5 * drift.x));
        p.scale("mouth", Vec3::splat(mix(0.02, 1.0, l.mouth)));
        let shut = if l.eyes_open { l.shut.max(if l.blinks { blink(time) } else { 0.0 }) } else { 1.0 };
        for lid in ["lid-l", "lid-r"] {
            p.scale(lid, Vec3::splat(mix(0.02, 1.0, shut)));
        }
        // The locks hang at rest; `crest_pose` turns them from standing up.
        for i in 0..CREST {
            let (_, turn) = crest_pose(i, l.crest, time);
            // A spin throws the locks out and they trail behind it; a fall lifts them.
            let side = i as f32 - (CREST as f32 - 1.0) / 2.0;
            let thrown = (l.spin.abs() / 360.0).min(1.2);
            let trail = (l.spin / 360.0).clamp(-1.2, 1.2);
            let risen = (l.fall / 6.0).clamp(0.0, 1.0);
            let carried = rz(-22.0 * trail - side * 3.0 * thrown) * rx(-26.0 * thrown - 42.0 * risen);
            p.turn(&format!("lock-{i}"), carried * turn * rx(180.0));
            let lift = 180.0 - mix(168.0, 128.0, l.crest);
            p.turn(
                &format!("lock-{i}-b"),
                rz(-16.0 * trail) * rx(lift * 0.6 - 14.0 * thrown - 20.0 * risen + math::sin(time * 2.0 + i as f32 - 0.9) * 3.0),
            );
        }
        let (mut shoulder, mut elbow, mut wrist) = (l.shoulder_l, rx(l.elbow_l), l.wrist_l);
        if l.touch > 0.0 {
            // The arm brings the open hand, palm up, under her lips: the wrist a
            // little below and before her chin, the fingers pointing away from her.
            // The hand is flat and level with her lips, the palm up and the fingers
            // pointing the way she faces. All of it is measured from where her
            // head and chest are now.
            let upper = (p.place("el-l") - p.place("sh-l")).length();
            let fore = (p.place("hand-l") - p.place("el-l")).length();
            let across = (p.place("col-r") - p.place("col-l")).normalize_or(Vec3::X);
            let back = across.cross(p.place("neck") - p.place("chest")).normalize_or(Vec3::Z);
            let chest = frame(across, back.cross(across)).inverse();
            let (eye_l, eye_r, mouth) = (p.place("lid-l"), p.place("lid-r"), p.place("mouth"));
            let side = (eye_r - eye_l).normalize_or(Vec3::X);
            let ahead = ((eye_l + eye_r) / 2.0 - mouth).cross(side).normalize_or(-Vec3::Z);
            // Level: her head is tipped back, but the hand lies flat to her chest's upright.
            let up = back.cross(across);
            let ahead = (ahead - up * ahead.dot(up)).normalize_or(-Vec3::Z);
            let heel = mouth - up * BREATH_AT.1 + ahead * BREATH_AT.2 + side * BREATH_AT.0;
            let flat = frame((-ahead).cross(up * PALM), -ahead);
            let mut solved = (Quat::IDENTITY, Quat::IDENTITY);
            for _ in 0..2 {
                let to = chest * (heel - p.place("sh-l"));
                let (a, b, _) = rig::reach(Vec3::ZERO, to, upper, fore);
                // The elbow swings out to her side, so the forearm stays clear of her chest.
                let a = Quat::from_axis_angle(to.normalize_or(Vec3::Y), ELBOW_OUT.to_radians()) * a;
                solved = (a, b);
                p.arm("l", shoulder.slerp(a, l.touch));
            }
            let (a, b) = solved;
            let bent = (a * b).inverse() * chest * flat;
            shoulder = shoulder.slerp(a, l.touch);
            elbow = elbow.slerp(b, l.touch);
            wrist = wrist.slerp(bent, l.touch);
        }
        // The forearm and the hand come after the upper arm: they keep a part of
        // where the arm was a moment ago. Not while she touches her face or holds
        // the pinch, where the hand must be exact.
        let loose = (1.0 - l.touch) * (1.0 - ((l.hand.middle - HAND_OPEN.middle).abs() / 25.0).min(1.0));
        let behind_l = (shoulder.inverse() * l.was_shoulder_l).normalize();
        let behind_r = (l.shoulder_r.inverse() * l.was_shoulder_r).normalize();
        let elbow = elbow * Quat::IDENTITY.slerp(behind_l, 0.55 * loose) * rx((l.was_elbow_l - l.elbow_l) * 0.25 * loose);
        let wrist = wrist * Quat::IDENTITY.slerp(behind_l, 0.5 * loose);
        // A spin carries both arms a little out from the body.
        let out = (l.spin.abs() / 360.0).min(1.0) * 9.0;
        p.arm("l", rz(-out) * shoulder);
        p.turn("el-l", elbow);
        p.turn("hand-l", wrist);
        p.scale("hand-l", Vec3::splat(HAND_SIZE));
        // A finger's curl is shared by its three joints.
        for (name, curl) in [("f-index", l.hand.index), ("f-middle", l.hand.middle), ("f-rest", l.hand.rest)] {
            p.turn(name, rx(curl * 0.42));
            p.turn(&format!("{name}-2"), rx(curl * 0.38));
            p.turn(&format!("{name}-3"), rx(curl * 0.2));
        }
        p.turn("thumb", Quat::from_rotation_arc(-Vec3::Y, l.hand.thumb.normalize()));
        p.turn("thumb-2", rx(12.0));
        p.arm("r", rz(out) * l.shoulder_r);
        p.turn("el-r", rx(l.elbow_r) * Quat::IDENTITY.slerp(behind_r, 0.55));
        // The skirt flares with any spin or fall, on top of what the show asks.
        let flare = (l.skirt + 0.35 * (l.spin.abs() / 360.0).min(1.0) + 0.3 * (l.fall / 6.0).clamp(0.0, 1.0)).min(1.0);
        skirt_pose(&mut p, time, flare, rx(l.spirit_lean * 0.8));
        // The body goes with the arms: it arches as they rise, turns a shoulder
        // toward a reach, and leans away from an arm held out to one side.
        let (arm_l, arm_r) = (shoulder * -Vec3::Y, l.shoulder_r * -Vec3::Y);
        let rise = ((arm_l.y + 1.0) + (arm_r.y + 1.0)) / 4.0;
        let twist = -(arm_r.z - arm_l.z) * 13.0;
        let lean = (arm_l.x + arm_r.x) * 6.0;
        let twist = twist - l.twist;
        let with_arms = |part: f32| ry(twist * part) * rz(lean * part) * rx(11.0 * rise * part);
        p.turn("spine", rx(-l.bow * 0.55) * with_arms(0.4) * spine);
        p.turn("chest", rx(-l.bow * 0.45) * with_arms(0.6) * chest);
        // The right hand is never flat: the wrist is a little bent and turned in.
        p.turn("hand-r", rx(10.0 + 3.0 * breath) * rz(-6.0) * ry(8.0) * Quat::IDENTITY.slerp(behind_r, 0.5));
        let root = ry(l.spirit_yaw) * rx(-l.spirit_lean);
        tips = l.spirit_at + root * (p.place("f-middle") * SPIRIT_SIZE);
        p.write(s.w, "spirit", cut);
    }
    s.show("sp-cloak", l.worn_cloak);
    s.show("cloak", l.cloak.is_some());
    if let Some((mut at, mut turn, fold)) = l.cloak {
        // Landing, it turns to lie along her forearm and hangs down both sides.
        let land = l.cloak_land;
        if let Some((mid, along)) = forearm {
            at = at.lerp(mid, land);
            turn = turn.slerp(Quat::from_rotation_arc(Vec3::X, along), land);
        }
        s.at("cloak", at, turn);
        // Each hinge bends with a wave that runs out from the middle.
        for (side, dir) in [("a", 1.0), ("b", -1.0)] {
            for i in 1..=CLOAK_SIDE {
                let wave = math::sin(time * 3.2 - i as f32 * 1.1 + dir * 0.8);
                let loose = fold * (14.0 + 30.0 * wave + 8.0 * i as f32);
                // Draped, it curves down over the arm, more near the arm than at the hem.
                let hung = -([46.0, 26.0, 10.0, 4.0][i - 1] + 2.0 * wave);
                let bend = mix(loose, hung, land);
                let step = if i == 1 { CLOAK_STRIP / 2.0 } else { CLOAK_STRIP };
                s.at(&format!("cloak-{side}{i}"), v(0.0, 0.0, dir * step), rx(-dir * bend));
            }
        }
    }

    // Shards, from whichever ice just broke.
    for i in 0..SHARDS {
        let name = format!("shard-{i}");
        match l.shards {
            Some((from, age, size)) if age < 2.8 => {
                s.show(&name, true);
                let (at, turn, scale) = shard_pose(i, from, age, size);
                s.pose(&name, at, turn, scale);
            }
            _ => s.show(&name, false),
        }
    }

    // The finishing move's effects.
    s.show("bubble", l.bubble > 0.01);
    s.pose(
        "bubble",
        SPOT + v(0.0, 1.35, 0.0),
        Quat::IDENTITY,
        Vec3::splat(l.bubble.max(0.01)),
    );
    s.show("halo", l.halo > 0.01);
    s.pose(
        "halo",
        SPOT + v(0.0, 3.6, 0.0),
        ry(time * 90.0) * rx(8.0),
        Vec3::splat(l.halo.max(0.01)),
    );
    s.show("orb", l.orb > 0.01);
    s.pose(
        "orb",
        l.orb_at,
        Quat::IDENTITY,
        Vec3::splat(l.orb.max(0.01)),
    );
    for (i, mote) in l.motes.iter().enumerate() {
        let name = format!("mote-{i}");
        s.show(&name, mote.is_some());
        if let Some(at) = mote {
            s.pose(&name, *at, Quat::IDENTITY, Vec3::splat(l.mote_size));
        }
    }
    for i in 0..STREAKS {
        let name = format!("streak-{i}");
        s.show(&name, l.wind.is_some());
        if let Some(age) = l.wind {
            // Each streak runs from the spirit past the beast, again and again.
            let phase = age * (0.9 + 0.5 * hash(i, 1.0)) + hash(i, 2.0);
            let run = phase - math::floor(phase);
            let x = mix(SPOT.x - 1.0, BEAST.x - 7.0, run);
            let fade = (age * 2.0).min(1.0) * (1.0 - k(age, 3.4, 4.2));
            s.pose(
                &name,
                v(x, 0.4 + 2.6 * hash(i, 3.0), -1.8 + 3.6 * hash(i, 4.0)),
                Quat::IDENTITY,
                v(1.0, fade.max(0.01), fade.max(0.01)),
            );
        }
    }
    s.show("frost", l.frost_disc > 0.01);
    s.pose(
        "frost",
        BEAST + v(0.0, 0.02, 0.0),
        Quat::IDENTITY,
        Vec3::splat(l.frost_disc.max(0.01)),
    );
    for (i, &g) in l.ice.iter().enumerate() {
        let name = format!("ice-{i}");
        s.show(&name, g > 0.01);
        let (at, turn, size) = crystal_pose(BEAST, i, 1.15);
        let size = v(size.x, size.y * g.max(0.01), size.z);
        s.pose(&name, at + turn * v(0.0, size.y / 2.0, 0.0), turn, size);
    }
    // The beast breathes, nods and swings its tail until the ice or the end.
    let roll = k(l.beast_dead, 0.0, 0.45);
    let left = 1.0 - k(l.beast_dead, 0.5, 1.0);
    let live = (1.0 - l.frozen) * (1.0 - roll);
    s.show("beast", left > 0.01);
    s.pose(
        "beast",
        BEAST + v(0.0, 0.9 * roll, 0.0),
        rz(l.beast_tilt) * rx(82.0 * roll),
        Vec3::splat(left.max(0.01)),
    );
    let breath = math::sin(time * 1.4) * live;
    let nod = math::sin(time * 1.4 - 0.9) * live;
    let swing = math::sin(time * 1.9) * live;
    for (i, part) in BEAST_PARTS.iter().enumerate() {
        let home = Vec3::from(part.2);
        let (shift, size) = match i {
            0 => (v(0.0, 0.02, 0.0) * breath, v(1.0, 1.0 + 0.03 * breath, 1.0 + 0.02 * breath)),
            1 | 10.. => (v(0.0, 0.045, 0.0) * breath, Vec3::ONE),
            2 => (v(0.03, 0.07, 0.0) * nod, Vec3::ONE),
            3 => (v(0.03, 0.07 - 0.05 * (1.0 + math::sin(time * 0.7)), 0.0) * nod.abs().max(0.3) * live, Vec3::ONE),
            4 => (v(0.0, 0.0, 0.12) * swing, Vec3::ONE),
            5 => (v(0.0, 0.0, 0.4) * swing, Vec3::ONE),
            _ => (Vec3::ZERO, Vec3::ONE),
        };
        s.pose(&format!("beast-{i}"), home + shift, Quat::IDENTITY, size);
    }
    for (side, z) in [("l", 0.33), ("r", -0.33)] {
        s.at(&format!("beast-eye-{side}"), v(2.6 + 0.03 * nod, 1.24 + 0.07 * nod, z), Quat::IDENTITY);
    }
    let ice = [0.36, 0.42, 0.95];
    for (i, part) in BEAST_PARTS.iter().enumerate() {
        let mut m = Material::hex(part.1).rough(0.55);
        for (c, cold) in m.color.iter_mut().zip(ice) {
            *c = mix(*c, cold, l.frozen * 0.85);
        }
        s.paint(&format!("beast-{i}"), m);
    }
    s.show("snap", l.snap_ring.is_some());
    if let Some(age) = l.snap_ring {
        // A ripple off her fingertips, facing the camera.
        let size = 0.05 + 0.5 * k(age, 0.0, 0.9);
        s.pose("snap", tips, rx(90.0), Vec3::splat(size));
        let fade = 1.0 - seg(age, 0.2, 1.1);
        s.paint("snap", Material::glow([2.2, 2.8, 4.2]).alpha(0.9 * fade));
        s.paint("snap-soft", Material::glow([0.4, 0.55, 1.0]).alpha(0.4 * fade));
        s.paint("snap-haze", Material::glow([0.05, 0.07, 0.14]).alpha(0.4 * fade));
    }
}

/// One crystal of a cluster of seven round `centre`: where its foot is, how it
/// leans and its full size. The first stands in the middle.
fn crystal_pose(centre: Vec3, i: usize, scale: f32) -> (Vec3, Quat, Vec3) {
    if i == 0 {
        return (
            centre,
            Quat::IDENTITY,
            v(1.35 * scale, 6.2 * scale, 1.35 * scale),
        );
    }
    let a = 60.0 * i as f32 + 20.0;
    let lean = 24.0 + 14.0 * hash(i, 5.0);
    let turn = ry(-a) * rz(-lean);
    let out = ry(-a) * v(1.25 * scale, 0.0, 0.0);
    let wide = (0.75 + 0.35 * hash(i, 6.0)) * scale;
    (
        centre + out,
        turn,
        v(wide, (3.4 + 1.6 * hash(i, 7.0)) * scale, wide),
    )
}

/// A crest spine on the back of the spirit's head; `fan` spreads them.
fn crest_pose(i: usize, fan: f32, time: f32) -> (Vec3, Quat) {
    let side = i as f32 - (CREST as f32 - 1.0) / 2.0;
    let sway = math::sin(time * 2.0 + i as f32) * 3.0;
    // The locks hang down her back; `fan` lifts and spreads them.
    let turn = rz(-side * (5.0 + 7.0 * fan) + sway * 0.5) * rx(mix(168.0, 128.0, fan) - side.abs() * 3.0 + sway);
    let foot = v(side * 0.028, 0.23 - side.abs() * 0.014, 0.1);
    (foot + turn * v(0.0, 0.33, 0.0), turn)
}

/// A shard `age` seconds after the ice broke: thrown out, falling, spinning.
fn shard_pose(i: usize, from: Vec3, age: f32, size: f32) -> (Vec3, Quat, Vec3) {
    let around = hash(i, 1.0) * 2.0 * PI;
    let rise = mix(-0.15, 1.1, hash(i, 2.0));
    let speed = mix(3.0, 9.0, hash(i, 3.0)) * size;
    let dir = v(
        math::cos(around) * math::cos(rise),
        math::sin(rise),
        math::sin(around) * math::cos(rise),
    );
    let start = from + v(dir.x, (hash(i, 4.0) - 0.4) * 3.0, dir.z) * 0.7 * size;
    let mut at = start + dir * speed * age + v(0.0, -4.5 * age * age, 0.0);
    at.y = at.y.max(0.04);
    let axis = v(hash(i, 5.0) - 0.5, hash(i, 6.0) - 0.5, hash(i, 7.0) - 0.5).normalize();
    let turn = Quat::from_axis_angle(axis, age * mix(3.0, 11.0, hash(i, 8.0)));
    let big = mix(0.25, 0.9, hash(i, 9.0)) * size * (1.0 - k(age, 2.0, 2.8));
    (at, turn, v(big, big * 1.6, big * 0.12).max(Vec3::splat(0.001)))
}

fn environment(dark: f32) -> Environment {
    let blend = |a: [f32; 3], b: [f32; 3]| [0, 1, 2].map(|i| mix(a[i], b[i], dark));
    let horizon = blend([0.75, 0.5, 0.48], [0.022, 0.022, 0.03]);
    Environment {
        zenith: blend([0.2, 0.26, 0.42], [0.003, 0.006, 0.014]),
        horizon,
        ground: blend([0.05, 0.06, 0.08], [0.01, 0.012, 0.016]),
        ambient: mix(0.6, 0.5, dark),
        sun_disc: 0.0,
        fog: Some(Fog {
            color: Some(horizon.into()),
            ..Fog::new(0.006, 0.05)
        }),
        ..Environment::default()
    }
}

/// The beast, as boxes: mesh size, colour and place. It looks along +X.
const BEAST_PARTS: [([f32; 3], &str, [f32; 3]); 10] = [
    ([3.7, 1.8, 2.7], "#ffffff", [0.0, 1.15, 0.0]),
    ([3.1, 1.3, 2.3], "#ffffff", [-0.1, 2.05, 0.0]),
    ([1.4, 0.9, 1.1], "#ffffff", [2.25, 1.0, 0.0]),
    ([1.1, 0.3, 0.9], "#ffffff", [2.25, 0.36, 0.0]),
    ([1.9, 0.75, 0.8], "#ffffff", [-2.5, 0.85, 0.0]),
    ([1.6, 0.35, 0.36], "#ffffff", [-3.9, 0.6, 0.0]),
    ([0.7, 0.9, 0.75], "#ffffff", [1.2, 0.45, 1.05]),
    ([0.7, 0.9, 0.75], "#ffffff", [1.2, 0.45, -1.05]),
    ([0.7, 0.9, 0.75], "#ffffff", [-1.2, 0.45, 1.05]),
    ([0.7, 0.9, 0.75], "#ffffff", [-1.2, 0.45, -1.05]),
];
/// Spawns one drawn part, under `parent` when there is one.
fn part(
    w: &mut World,
    name: &str,
    parent: Option<Entity>,
    mesh: Mesh,
    material: Material,
    at: Vec3,
) -> Entity {
    let e = w.spawn_named(
        name,
        (Transform::at(at.x, at.y, at.z), mesh, material, Visible(true)),
    );
    if let Some(p) = parent {
        w.insert(e, Parent(p));
    }
    e
}
/// Spawns a joint: a pose with nothing drawn.
fn joint(w: &mut World, name: &str, parent: Option<Entity>, at: Vec3) -> Entity {
    let e = w.spawn_named(name, (Transform::at(at.x, at.y, at.z), Visible(true)));
    if let Some(p) = parent {
        w.insert(e, Parent(p));
    }
    e
}
fn cuboid(x: f32, y: f32, z: f32) -> Mesh {
    Mesh::cuboid(v(x, y, z))
}

/// The colours of a face.
struct Face {
    skin: &'static str,
    iris: &'static str,
    brow: &'static str,
    lip: &'static str,
    hair: &'static str,
    /// Colour over the eyes, or none.
    shadow: Option<&'static str>,
}
/// A head with a face, centred at `at` under `parent`: a sculpted skull, eyes
/// with whites and irises on joints named `<name>-eye-l` and `-r`, lashes,
/// brows, a nose, lips and ears. `size` is its full width, height and depth.
fn build_face(w: &mut World, name: &str, parent: Entity, at: Vec3, size: [f32; 3], face: &Face) {
    let [wd, h, d] = size;
    let p = Some(parent);
    let skin = Material::hex(face.skin).rough(0.75);
    let mesh = sculpted(w, size, false);
    part(w, &format!("{name}-face"), p, mesh, skin, at);
    let hair = sculpted(w, size, true);
    part(w, &format!("{name}-scalp"), p, hair, Material::hex(face.hair).rough(0.6), at);
    let dark = Material::hex(face.brow);
    for (side, x) in [("l", -1.0), ("r", 1.0)] {
        let eye = joint(w, &format!("{name}-eye-{side}"), p, at + v(x * 0.2 * wd, 0.0565 * h, -0.462 * d));
        w.require_mut::<Transform>(eye).rotation = ry(-x * EYE_TURN);
        let white = solid(w, &egg(0.27 * wd, 0.1 * h, 0.05 * d), 10);
        part(w, &format!("{name}-white-{side}"), Some(eye), white, Material::hex("#f2f2ee"), Vec3::ZERO);
        let iris = solid(w, &egg(0.078 * h, 0.078 * h, 0.02 * d), 10);
        part(w, &format!("{name}-iris-{side}"), Some(eye), iris, Material::hex(face.iris).emissive(0.02, 0.05, 0.12), v(-x * 0.02 * wd, 0.0, -0.018 * d));
        let pupil = solid(w, &egg(0.034 * h, 0.034 * h, 0.02 * d), 8);
        part(w, &format!("{name}-pupil-{side}"), Some(eye), pupil, Material::hex("#05060c"), v(-x * 0.02 * wd, 0.0, -0.022 * d));
        let lash = lying(w, &limb((0.014 * h, 0.03 * d), (0.014 * h, 0.03 * d), 0.27 * wd), 5);
        let e = part(w, &format!("{name}-lash-{side}"), p, lash, dark, at + v(x * 0.2 * wd, 0.108 * h, -0.492 * d));
        w.require_mut::<Transform>(e).rotation = ry(-x * 22.0) * rz(-x * 5.0);
        if let Some(shadow) = face.shadow {
            let lid = solid(w, &egg(0.27 * wd, 0.085 * h, 0.05 * d), 8);
            let e = part(w, &format!("{name}-lid-{side}"), p, lid, Material::hex(shadow), at + v(x * 0.2 * wd, 0.128 * h, -0.49 * d));
            w.require_mut::<Transform>(e).rotation = ry(-x * 22.0);
        }
        let brow = lying(w, &limb((0.02 * h, 0.03 * d), (0.02 * h, 0.03 * d), 0.25 * wd), 5);
        let e = part(w, &format!("{name}-brow-{side}"), p, brow, dark, at + v(x * 0.2 * wd, 0.185 * h, -0.53 * d));
        w.require_mut::<Transform>(e).rotation = ry(-x * 24.0) * rz(-x * 7.0);
        let ear = solid(w, &egg(0.07 * wd, 0.2 * h, 0.12 * d), 6);
        part(w, &format!("{name}-ear-{side}"), p, ear, skin, at + v(x * 0.49 * wd, 0.01 * h, 0.07 * d));
    }
    let lip = Material::hex(face.lip).rough(0.4);
    let upper = solid(w, &egg(0.32 * wd, 0.03 * h, 0.06 * d), 8);
    part(w, &format!("{name}-lip-upper"), p, upper, lip, at + v(0.0, -0.262 * h, -0.487 * d));
    let lower = solid(w, &egg(0.25 * wd, 0.036 * h, 0.06 * d), 8);
    part(w, &format!("{name}-lip-lower"), p, lower, lip, at + v(0.0, -0.293 * h, -0.482 * d));
}

/// A foot or a hand: a small egg.
fn nub(w: &mut World, name: &str, parent: Entity, size: [f32; 3], colour: Material, at: Vec3) {
    let mesh = solid(w, &egg(size[0], size[1], size[2]), 6);
    part(w, name, Some(parent), mesh, colour, at);
}

fn build_caller(w: &mut World) {
    let root = w.spawn_named(
        "caller",
        (Transform::at(CALLER.x, CALLER.y, CALLER.z), Mesh::asset("mira.model"), Visible(true)),
    );
    let r = Some(root);
    let staff = joint(w, "ca-staff", r, v(0.3, 1.0, -0.22));
    let st = Some(staff);
    part(w, "ca-staff-pole", st, Mesh::cylinder(0.02, 1.9), Material::hex("#8a6a3a"), Vec3::ZERO);
    let ring = part(w, "ca-staff-ring", st, Mesh::torus(0.12, 0.02), Material::hex("#e0b040").metallic(0.8), v(0.0, 1.0, 0.0));
    w.require_mut::<Transform>(ring).rotation = rx(90.0);
    part(w, "ca-staff-orb", st, Mesh::sphere(0.05), Material::hex("#ffe9a8").emissive(1.0, 0.8, 0.4), v(0.0, 1.0, 0.0));
}

fn build_spirit(w: &mut World) {
    let root = w.spawn_named(
        "spirit",
        (Transform::at(SPOT.x, SPOT.y, SPOT.z), Mesh::asset("maiden.model"), Visible(true)),
    );
    let r = Some(root);
    // The cloak hangs from her shoulders to the ground and leaves the head clear.
    let cloak = solid(
        w,
        &[
            (0.0, 0.58, 0.58, 0.0),
            (0.08, 0.6, 0.6, 0.0),
            (0.9, 0.43, 0.4, 0.0),
            (1.4, 0.32, 0.22, 0.0),
            (1.53, 0.2, 0.15, 0.0),
            (1.6, 0.09, 0.09, 0.0),
        ],
        12,
    );
    part(w, "sp-cloak", r, cloak, Material::hex("#e8eef8"), Vec3::ZERO);
}

/// One of the other two fighters: legs and arms on joints so they can run.
/// `coat`, `trim`, `hair` are colours; `wide` scales the body's width.
fn build_member(w: &mut World, name: &str, at: Vec3, coat: &str, trim: &str, hair: &'static str, wide: f32) -> Entity {
    let root = joint(w, name, None, at);
    let r = Some(root);
    let coat = Material::hex(coat);
    let trim = Material::hex(trim);
    let skin = Material::hex("#d9b08c");
    for (side, x) in [("l", -0.1), ("r", 0.1)] {
        let leg = joint(w, &format!("{name}-leg-{side}"), r, v(x * wide, 0.85, 0.0));
        let shin = solid(w, &limb((0.18, 0.19), (0.11, 0.13), 0.85), 8);
        part(w, &format!("{name}-shin-{side}"), Some(leg), shin, trim, v(0.0, -0.425, 0.0));
        nub(w, &format!("{name}-foot-{side}"), leg, [0.12, 0.09, 0.26], trim, v(0.0, -0.81, -0.06));
    }
    let torso = boxy(w, &limb((0.4 * wide, 0.25), (0.31 * wide, 0.21), 0.54), 10);
    part(w, &format!("{name}-torso"), r, torso, coat, v(0.0, 1.12, 0.0));
    let belt = boxy(w, &limb((0.33 * wide, 0.225), (0.34 * wide, 0.23), 0.09), 10);
    part(w, &format!("{name}-belt"), r, belt, trim, v(0.0, 0.9, 0.0));
    let neck = solid(w, &limb((0.09, 0.09), (0.1, 0.1), 0.12), 6);
    part(w, &format!("{name}-neck"), r, neck, skin, v(0.0, 1.4, 0.0));
    let face = Face { skin: "#d9b08c", iris: "#5a4a32", brow: hair, lip: "#b0766a", hair, shadow: None };
    build_face(w, name, root, v(0.0, 1.52, 0.0), [0.21, 0.26, 0.23], &face);
    for (side, x) in [("l", -1.0), ("r", 1.0)] {
        let arm = joint(w, &format!("{name}-arm-{side}"), r, v(x * (0.19 * wide + 0.08), 1.34, 0.0));
        nub(w, &format!("{name}-ball-{side}"), arm, [0.16, 0.16, 0.16], coat, Vec3::ZERO);
        let sleeve = solid(w, &limb((0.15, 0.16), (0.1, 0.11), 0.55), 8);
        part(w, &format!("{name}-sleeve-{side}"), Some(arm), sleeve, coat, v(0.0, -0.275, 0.0));
        nub(w, &format!("{name}-hand-{side}"), arm, [0.08, 0.12, 0.06], skin, v(0.0, -0.58, 0.0));
    }
    root
}

fn build_party(w: &mut World) {
    // Tarn: a broad fighter in green with a curved blade.
    build_member(w, "tarn", PARTY[0].1, "#3f7a4a", "#3a2f26", "#1c1a22", 1.2);
    let arm = w.named("tarn-arm-r");
    let blade = part(w, "tarn-blade", arm, cuboid(0.05, 1.15, 0.12), Material::hex("#c8d2dc").metallic(0.8), v(0.0, -0.55, -0.6));
    w.require_mut::<Transform>(blade).rotation = rx(80.0);
    part(w, "tarn-guard", arm, cuboid(0.07, 0.07, 0.3), Material::hex("#e0b040"), v(0.0, -0.55, -0.02));
    let tarn = w.named("tarn");
    let scarf = boxy(w, &limb((0.3, 0.26), (0.4, 0.3), 0.12), 10);
    part(w, "tarn-scarf", tarn, scarf, Material::hex("#d8683a"), v(0.0, 1.38, 0.0));
    // Pim: a small mage in a wide hat with a lamp.
    build_member(w, "pim", PARTY[1].1, "#7a4a9a", "#2c2440", "#2c2440", 1.0);
    let pim = w.named("pim");
    part(w, "pim-brim", pim, Mesh::cylinder(0.34, 0.03), Material::hex("#c9a23a"), v(0.0, 1.7, 0.0));
    part(w, "pim-hat", pim, Mesh::cone(0.2, 0.5), Material::hex("#c9a23a"), v(0.0, 1.95, 0.0));
    let coat = solid(w, &skirt(0.42, 0.2, 0.62), 10);
    part(w, "pim-skirt", pim, coat, Material::hex("#7a4a9a"), v(0.0, 0.45, 0.0));
    let arm = w.named("pim-arm-r");
    part(w, "pim-lamp", arm, Mesh::sphere(0.09), Material::hex("#ffd27a").emissive(2.0, 1.3, 0.4), v(0.0, -0.66, 0.0));
}

pub struct FrostSummon;
impl Game for FrostSummon {
    const ID: &'static str = "frost-summon";
    const HZ: u32 = 60;
    const ASSETS: &'static [&'static str] = &["mira.model", "maiden.model", "ground.model"];
    type Args = Options;
    fn actions() -> Actions {
        Actions::new()
            .button("go", &["Space", "Enter", "GamepadSouth"])
            .button("back", &["Escape", "Backspace", "GamepadEast"])
            .button("up", &["ArrowUp", "KeyW", "GamepadUp"])
            .button("down", &["ArrowDown", "KeyS", "GamepadDown"])
            .button("row-0", &[])
            .button("row-1", &[])
            .button("row-2", &[])
            .button("row-3", &[])
    }
    fn register(w: &mut World, _: &std::collections::BTreeMap<&str, Value>) {
        w.register_resource::<Show>();
        w.register_resource::<Mirror>();
    }
    fn setup(w: &mut World, _: &Options) {
        w.insert_resource(Show {
            cursor: SUMMON_ROW,
            ..Show::default()
        });
        w.insert_resource(Mirror::default());
        w.insert_resource(environment(0.0));
        // The textured floor, and under it a plain one that runs on to the horizon.
        w.spawn((Transform::default(), Mesh::asset("ground.model")));
        w.spawn((
            Transform::at(0.0, -0.06, 0.0),
            Mesh::plane(900.0, 900.0),
            Material::hex("#33455c").rough(0.85),
        ));
        w.spawn_named("camera", (Transform::default(), Camera::default()));
        w.spawn_named(
            "sun",
            (
                Transform::at(6.0, 10.0, 8.0).looking_at(Vec3::ZERO, Vec3::Y),
                DirectionalLight {
                    color: [1.0, 0.92, 0.88],
                    illuminance: 9000.0,
                    shadows: true,
                },
            ),
        );
        // A second light from low on the other side fills the shadows on faces.
        w.spawn_named(
            "fill",
            (
                Transform::at(-7.0, 1.5, 9.0).looking_at(v(0.0, 1.5, 0.0), Vec3::Y),
                DirectionalLight {
                    color: [0.82, 0.88, 1.0],
                    illuminance: 3200.0,
                    shadows: false,
                },
            ),
        );
        // Clouds: long flat shapes far off, all round the field.
        let puff = solid(w, &egg(1.0, 1.0, 1.0), 12);
        for i in 0..CLOUDS {
            let around = (i as f32 + hash(i, 11.0)) / CLOUDS as f32 * 360.0;
            let far = 150.0 + 110.0 * hash(i, 13.0);
            // Every other one is a long thin band low over the horizon.
            let band = i % 2 == 0;
            let high = if band { 8.0 + 30.0 * hash(i, 17.0) } else { 26.0 + 75.0 * hash(i, 17.0) };
            let at = orbit(Vec3::ZERO, around, far, high);
            let size = if band {
                v(110.0 + 120.0 * hash(i, 23.0), 2.0 + 3.5 * hash(i, 29.0), 20.0 + 20.0 * hash(i, 31.0))
            } else {
                v(60.0 + 90.0 * hash(i, 23.0), 5.0 + 9.0 * hash(i, 29.0), 22.0 + 30.0 * hash(i, 31.0))
            };
            for (j, (shell, _)) in CLOUD_SHELLS.iter().enumerate() {
                // The inner shells sit a little off centre, so the cloud is not even.
                let off = v((hash(i * 7 + j, 41.0) - 0.5) * 0.3 * size.x, 0.0, 0.0) * (1.0 - shell);
                let turn = ry(-around + 90.0 + 30.0 * (hash(i, 19.0) - 0.5));
                let e = part(w, &format!("cloud-{i}-{j}"), None, puff.clone(), Material::hex("#f0e4e6"), at);
                *w.require_mut::<Transform>(e) = Transform {
                    position: at + turn * off,
                    rotation: turn,
                    scale: size * v(*shell, shell.sqrt(), *shell),
                };
            }
        }
        build_caller(w);
        build_spirit(w);
        build_party(w);
        let beast = joint(w, "beast", None, BEAST);
        for (i, (size, colour, at)) in BEAST_PARTS.iter().enumerate() {
            let mesh = beast::part_mesh(w, i, *size);
            part(w, &format!("beast-{i}"), Some(beast), mesh, Material::hex(colour), Vec3::from(*at));
        }
        for (side, z) in [("l", 0.33), ("r", -0.33)] {
            part(w, &format!("beast-eye-{side}"), Some(beast), Mesh::sphere(0.08), Material::hex("#ff5030").emissive(4.0, 0.6, 0.2), v(2.6, 1.24, z));
        }
        let ice = Material::hex("#cfe4ff").emissive(0.12, 0.18, 0.3).alpha(0.5);
        for i in 0..CRYSTALS {
            part(w, &format!("crystal-{i}"), None, Mesh::cone(0.5, 1.0), ice, SPOT);
        }
        for i in 0..ICE {
            part(w, &format!("ice-{i}"), None, Mesh::cone(0.5, 1.0), ice, BEAST);
        }
        for i in 0..SHARDS {
            part(w, &format!("shard-{i}"), None, Mesh::cone(0.5, 1.0), Material::hex("#e4f0ff").emissive(0.3, 0.4, 0.6).alpha(0.75), SPOT);
        }
        for i in 0..SHAFTS {
            let lean = [-7.0, 2.0, 9.0][i];
            let e = part(w, &format!("shaft-{i}"), None, Mesh::cylinder(0.22 + 0.1 * i as f32, 40.0), Material::glow([0.8, 0.9, 1.2]).alpha(0.1), SPOT);
            let turn = rz(lean) * rx(4.0 - 3.0 * i as f32);
            *w.require_mut::<Transform>(e) = Transform {
                position: SPOT + turn * v(0.0, 20.0, 0.0),
                rotation: turn,
                scale: Vec3::ONE,
            };
        }
        // A magic circle: a bright line with soft light either side of it,
        // a haze inside, marks round it and a faint column of light above.
        for name in ["circle", "circle-spot"] {
            let ring = part(w, name, None, Mesh::ring(1.57, 1.63), Material::glow([1.6, 2.0, 3.0]).alpha(0.9), SPOT);
            // The line lies above its soft layers, which are spaced so they do not flicker.
            // Eight wider, dimmer rings under the line make its soft edge.
            for i in 0..8 {
                let wide = 0.05 + 0.055 * i as f32;
                let dim = 0.3 * math::exp(-0.42 * i as f32);
                part(w, &format!("{name}-soft-{i}"), Some(ring), Mesh::ring(1.6 - wide, 1.6 + wide), Material::glow([0.6 * dim, 0.8 * dim, 1.5 * dim]).alpha(0.5), v(0.0, -0.012 * (i + 1) as f32, 0.0));
            }
            for (i, outer) in [1.57, 1.2, 0.8, 0.45].into_iter().enumerate() {
                part(w, &format!("{name}-haze-{i}"), Some(ring), Mesh::ring(0.0, outer), Material::glow([0.035, 0.05, 0.1]).alpha(0.5), v(0.0, 0.006 * (i + 1) as f32, 0.0));
            }
            part(w, &format!("{name}-line"), Some(ring), Mesh::ring(1.1, 1.118), Material::glow([0.5, 0.7, 1.3]).alpha(0.6), v(0.0, 0.03, 0.0));
            for i in 0..16 {
                let turn = ry(i as f32 * 22.5);
                let long = if i % 4 == 0 { 0.34 } else { 0.16 };
                let e = part(w, &format!("{name}-mark-{i}"), Some(ring), cuboid(long, 0.004, 0.022), Material::glow([0.7, 0.95, 1.6]).alpha(0.7), turn * v(1.34, 0.03, 0.0));
                w.require_mut::<Transform>(e).rotation = turn;
            }
        }
        let cloth = Material::hex("#dfe8fa").emissive(0.25, 0.28, 0.35);
        let cloak = joint(w, "cloak", None, SPOT);
        let strip = cuboid(1.2, 0.02, CLOAK_STRIP * 1.04);
        part(w, "cloak-0", Some(cloak), strip.clone(), cloth, Vec3::ZERO);
        for (side, dir) in [("a", 1.0), ("b", -1.0)] {
            let mut hinge = cloak;
            for i in 1..=CLOAK_SIDE {
                let step = if i == 1 { CLOAK_STRIP / 2.0 } else { CLOAK_STRIP };
                hinge = joint(w, &format!("cloak-{side}{i}"), Some(hinge), v(0.0, 0.0, dir * step));
                part(w, &format!("cloak-{side}{i}-cloth"), Some(hinge), strip.clone(), cloth, v(0.0, 0.0, dir * CLOAK_STRIP / 2.0));
            }
        }
        part(w, "bubble", None, Mesh::sphere(1.7), Material::glow([0.25, 0.4, 0.7]).alpha(0.16), SPOT);
        let halo = part(w, "halo", None, Mesh::torus(2.3, 0.05), Material::glow([0.7, 1.4, 4.2]).alpha(0.9), SPOT);
        part(w, "halo-soft-0", Some(halo), Mesh::torus(2.3, 0.13), Material::glow([0.2, 0.42, 1.4]).alpha(0.4), Vec3::ZERO);
        part(w, "halo-soft-1", Some(halo), Mesh::torus(2.3, 0.28), Material::glow([0.07, 0.15, 0.5]).alpha(0.3), Vec3::ZERO);
        let orb = part(w, "orb", None, Mesh::sphere(0.16), Material::glow([6.0, 7.0, 9.0]), SPOT);
        part(w, "orb-soft-0", Some(orb), Mesh::sphere(0.3), Material::glow([0.6, 0.8, 1.3]).alpha(0.35), Vec3::ZERO);
        part(w, "orb-soft-1", Some(orb), Mesh::sphere(0.55), Material::glow([0.15, 0.22, 0.4]).alpha(0.25), Vec3::ZERO);
        for i in 0..MOTES {
            part(w, &format!("mote-{i}"), None, Mesh::sphere(0.04), Material::glow([4.0, 5.0, 7.0]), SPOT);
        }
        for i in 0..STREAKS {
            part(w, &format!("streak-{i}"), None, cuboid(3.5, 0.04, 0.04), Material::glow([3.0, 3.5, 4.5]).alpha(0.7), BEAST);
        }
        part(w, "frost", None, Mesh::ring(0.0, 5.5), Material::hex("#eaf4ff").emissive(0.25, 0.3, 0.4).alpha(0.7), BEAST);
        let snap = part(w, "snap", None, Mesh::torus(0.5, 0.016), Material::glow([2.2, 2.8, 4.2]).alpha(0.9), SPOT);
        part(w, "snap-soft", Some(snap), Mesh::torus(0.5, 0.06), Material::glow([0.4, 0.55, 1.0]).alpha(0.4), Vec3::ZERO);
        part(w, "snap-haze", Some(snap), Mesh::ring(0.0, 0.5), Material::glow([0.05, 0.07, 0.14]).alpha(0.4), Vec3::ZERO);
        let l = Look::battle(0.0, false);
        apply(w, &l, true);
        publish(w, READY, &l);
    }
    fn paused(args: &Options) -> bool {
        args.paused
    }
    fn tick(w: &mut World, input: &Input, _: &Options) {
        let now = w.tick();
        let hz = w.hz() as f32;
        let (scene, t, before) = {
            let mut show = w.resource_mut::<Show>();
            let t = (now - show.start) as f32 / hz;
            // The command list: move the cursor, go back, or choose a row. A
            // row's own button chooses it wherever the cursor is.
            let count = rows(&show).len() as u32;
            let mut chosen = None;
            if count > 0 && now >= show.since + MENU_REST {
                if input.pressed("up") {
                    show.cursor = (show.cursor + count - 1) % count;
                }
                if input.pressed("down") {
                    show.cursor = (show.cursor + 1) % count;
                }
                let tapped = (0..count).find(|i| input.pressed(&format!("row-{i}")));
                if let Some(i) = tapped {
                    show.cursor = i;
                }
                if tapped.is_some() || input.pressed("go") {
                    chosen = Some(show.cursor);
                } else if input.pressed("back") && show.menu == MENU_SUMMON {
                    show.menu = MENU_MAIN;
                    show.cursor = SUMMON_ROW;
                    show.since = now;
                }
            }
            let next = match (show.scene, show.menu, chosen) {
                (READY, MENU_MAIN, Some(SUMMON_ROW)) => {
                    show.menu = MENU_SUMMON;
                    show.cursor = 0;
                    show.since = now;
                    None
                }
                (READY, MENU_SUMMON, Some(0)) => Some(SUMMON),
                (SUMMON, ..) if t >= SUMMON_S => Some(SUMMONED),
                (SUMMONED, _, Some(SNAP_ROW)) => Some(OVERDRIVE),
                (OVERDRIVE, ..) if t >= OVERDRIVE_S => Some(DONE),
                _ => None,
            };
            if let Some(next) = next {
                show.scene = next;
                show.start = now;
                show.menu = MENU_MAIN;
                show.cursor = SNAP_ROW;
                show.since = now;
            }
            (show.scene, (now - show.start) as f32 / hz, show.shot)
        };
        let l = look(scene, t, now as f32 / hz);
        apply(w, &l, l.shot != before);
        if l.shot != before {
            w.resource_mut::<Show>().shot = l.shot;
        }
        if scene == SUMMON || scene == OVERDRIVE {
            w.busy("the show is playing");
        }
        publish(w, scene, &l);
    }
}

/// The names in the open command list; none while a sequence plays.
fn rows(show: &Show) -> &'static [&'static str] {
    match (show.scene, show.menu) {
        (READY, MENU_SUMMON) => &SPIRITS,
        (READY, _) => &CALLER_ROWS,
        (SUMMONED, _) => &SPIRIT_ROWS,
        _ => &[],
    }
}

fn publish(w: &World, scene: u32, l: &Look) {
    let phase = ["ready", "summon", "summoned", "overdrive", "done"][scene as usize];
    let show = w.resource::<Show>();
    let names = rows(&show);
    let title = match (scene, show.menu) {
        (READY, MENU_SUMMON) => "Summon",
        (READY, _) => "Mira",
        (SUMMONED, _) => "Frost Maiden",
        _ => "",
    };
    let party = match scene {
        READY => vec![
            member("Tarn", 1480, 1480, 62, 35),
            member("Mira", 965, 965, 248, 60),
            member("Pim", 720, 720, 310, 10),
        ],
        SUMMONED => vec![member("Frost Maiden", 2140, 2140, 96, 100)],
        _ => Vec::new(),
    };
    let order: &[&str] = match scene {
        READY => &["Mira", "Tarn", "Beast", "Pim", "Mira", "Beast"],
        SUMMONED => &["Maiden", "Maiden", "Beast", "Maiden", "Maiden", "Beast"],
        _ => &[],
    };
    w.publish_record(&Hud {
        phase: phase.into(),
        shot: l.shot,
        damage: if l.damage { "24816".into() } else { String::new() },
        title: title.into(),
        rows: names
            .iter()
            .enumerate()
            .map(|(i, name)| Row {
                key: format!("{i}"),
                name: (*name).into(),
                action: format!("row-{i}"),
                on: i as u32 == show.cursor,
                more: scene == READY && show.menu == MENU_MAIN && i as u32 == SUMMON_ROW,
            })
            .collect(),
        party,
        turns: order
            .iter()
            .enumerate()
            .map(|(i, name)| Turn {
                key: format!("{i}"),
                name: (*name).into(),
                foe: *name == "Beast",
            })
            .collect(),
    });
}
