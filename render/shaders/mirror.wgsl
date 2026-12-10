// The mirror pass: the finished HDR frame, broken like a mirror. Cracks run out
// from one point and cut the frame into shards; each shard shows the middle of
// the picture again, at its own size, turn and offset, so one face becomes many.
// `params` is (amount, frost, spread, flash); `size` is the frame in pixels.
struct Mirror {
    params: vec4<f32>,
    size: vec4<f32>,
}
@group(0) @binding(0) var<uniform> mirror: Mirror;
@group(0) @binding(1) var scene: texture_2d<f32>;

const SECTORS: i32 = 9;
const TAU: f32 = 6.2831853;

@vertex fn mirror_vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let p = vec2(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4(p * 2.0 - 1.0, 0.0, 1.0);
}

fn hash(n: f32) -> f32 {
    return fract(sin(n * 12.9898 + 4.1) * 43758.5453);
}

// The frame at `uv`, folded back at its edges so a shard never shows nothing.
fn load(uv: vec2<f32>) -> vec3<f32> {
    let size = mirror.size.xy;
    let folded = 1.0 - abs(1.0 - (uv - 2.0 * floor(uv / 2.0)));
    let pixel = clamp(folded * size, vec2(0.0), size - 1.0);
    return textureLoad(scene, vec2<i32>(pixel), 0).rgb;
}

// Where crack `i` leaves the break, as a fraction of a turn.
fn crack(i: i32) -> f32 {
    return (f32(i) + (hash(f32(i)) - 0.5) * 0.7) / f32(SECTORS);
}

@fragment fn mirror_fs(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> {
    let size = mirror.size.xy;
    let uv = p.xy / size;
    let amount = mirror.params.x;
    let frost = mirror.params.y;
    let spread = mirror.params.z;
    let flash = mirror.params.w;
    var color = load(uv);
    if amount > 0.001 {
        let aspect = vec2(size.x / size.y, 1.0);
        let broke = vec2(0.44, 0.56);
        let d = (uv - broke) * aspect;
        let r = length(d);
        let turn = atan2(d.y, d.x) / TAU + 0.5;

        // Which two cracks this pixel lies between.
        var sector = SECTORS - 1;
        for (var i = 1; i < SECTORS; i++) {
            if turn >= crack(i) && (i == SECTORS - 1 || turn < crack(i + 1)) {
                sector = i;
            }
        }
        if turn < crack(1) && turn >= crack(0) {
            sector = 0;
        }
        var lo = crack(sector);
        var hi = crack(sector + 1);
        if sector == SECTORS - 1 {
            hi = crack(0) + 1.0;
        }
        var t = turn;
        if t < lo {
            t += 1.0;
        }
        let across = (t - lo) / (hi - lo);
        let s = f32(sector);

        // Two straight cuts across each wedge make three shards of it.
        let mid_turn = ((lo + hi) * 0.5 - 0.5) * TAU;
        let lean = mid_turn + (hash(s + 60.0) - 0.5) * 1.3;
        let along = dot(d, vec2(cos(lean), sin(lean)));
        let cut1 = 0.13 + 0.2 * hash(s + 20.0);
        let cut2 = cut1 + 0.2 + 0.3 * hash(s + 40.0);
        var band = 0.0;
        var middle = cut1 * 0.6;
        if along > cut2 {
            band = 2.0;
            middle = cut2 + 0.22;
        } else if along > cut1 {
            band = 1.0;
            middle = (cut1 + cut2) * 0.5;
        }
        let id = s * 3.0 + band;
        let h1 = hash(id + 100.0);
        let h2 = hash(id + 200.0);
        let h3 = hash(id + 300.0);
        let h4 = hash(id + 400.0);

        // How far this pixel is lo the nearest crack or cut.
        let side = min(across, 1.0 - across) * (hi - lo) * TAU * r;
        let edge = min(side, min(abs(along - cut1), abs(along - cut2)));
        let gap = 0.003 + spread * (0.02 + 0.05 * h3);
        let line = 1.0 - smoothstep(gap, gap + 0.004, edge);

        // The shard's own view of the middle of the frame.
        let centre = vec2(cos(mid_turn), sin(mid_turn)) * middle;
        let local = d - centre * (1.0 + spread * 0.35);
        let angle = (h2 - 0.5) * 1.1;
        let turned = vec2(
            local.x * cos(angle) - local.y * sin(angle),
            local.x * sin(angle) + local.y * cos(angle),
        );
        let zoom = mix(0.75, 1.7, h1);
        let focus = vec2(0.5, 0.48) + (vec2(h3, h4) - 0.5) * 0.16;
        let seen = load(focus + turned / zoom / aspect) * (0.7 + 0.6 * h2);
        let ice = vec3(0.75, 0.86, 1.0) * (0.5 + 1.1 * h4);
        let shard = mix(seen, ice, frost * (0.75 + 0.25 * h1));
        let broken = mix(shard, vec3(1.6, 1.8, 2.2), line);
        color = mix(color, broken, amount);
    }
    color = mix(color, vec3(2.5, 2.7, 3.0), flash);
    return vec4(color, 1.0);
}
