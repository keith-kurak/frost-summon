// The mirror pass: the finished HDR frame, broken like a mirror. Cracks run out
// from one point and cut the frame into shards; each shard shows the middle of
// the picture again, at its own size, turn and offset, so one face becomes many.
// `params` is (amount, frost, spread, flash); `size` is the frame in pixels.
//
// The haze comes first: a bright mist with rays of light, in which whatever
// stands near the figure's depth shows as a blue silhouette with lit edges.
// `haze` is (amount, the light's place in screen heights from the middle (x, y),
// the figure's depth in metres); `size.z` is the time in seconds.
struct Mirror {
    params: vec4<f32>,
    size: vec4<f32>,
    haze: vec4<f32>,
}
@group(0) @binding(0) var<uniform> mirror: Mirror;
@group(0) @binding(1) var scene: texture_2d<f32>;
@group(0) @binding(2) var depth: texture_2d<f32>;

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

fn hash2(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453);
}
fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash2(i), hash2(i + vec2(1.0, 0.0)), u.x), mix(hash2(i + vec2(0.0, 1.0)), hash2(i + vec2(1.0, 1.0)), u.x), u.y);
}
fn cloud(p: vec2<f32>) -> f32 {
    return 0.5 * noise(p) + 0.3 * noise(p * 2.1 + 7.0) + 0.2 * noise(p * 4.3 + 19.0);
}
// How much of the figure is at this pixel: 1 inside it, 0 in the mist.
fn figure(pixel: vec2<f32>) -> f32 {
    let size = mirror.size.xy;
    let d = textureLoad(depth, vec2<i32>(clamp(pixel, vec2(0.0), size - 1.0)), 0).r;
    return step(0.001, d) * (1.0 - smoothstep(1.5, 2.6, abs(d - mirror.haze.w)));
}
// The frame in the mist.
fn hazed(color: vec3<f32>, p: vec2<f32>) -> vec3<f32> {
    let size = mirror.size.xy;
    let time = mirror.size.z;
    let q = (p - size * 0.5) / size.y * 2.0;
    let from_light = q - vec2(mirror.haze.y, -mirror.haze.z);
    let r = length(from_light);
    let turn = atan2(from_light.y, from_light.x);

    // The mist: pale, brightest round the light, with slow clouds, rays from the
    // light and thin streaks that cross the frame.
    let rays = pow(0.5 + 0.5 * sin(turn * 7.0 + 1.3 * sin(turn * 3.0 + time * 0.4) + time * 0.25), 3.0)
        * (0.6 + 0.4 * noise(vec2(turn * 5.0, time * 0.6)));
    let clouds = cloud(q * 1.6 + vec2(time * 0.12, -time * 0.3));
    let across = dot(q, vec2(0.34, 0.94)) * 9.0 + 2.0 * noise(q * 2.0 + time * 0.2);
    let streak = pow(noise(vec2(across, time * 0.7 + dot(q, vec2(0.94, -0.34)) * 0.6)), 5.0);
    let glow = exp(-r * 1.5);
    var mist = mix(vec3(0.2, 0.22, 0.6), vec3(0.5, 0.54, 0.95), clouds);
    mist += vec3(1.0, 1.0, 1.1) * (1.1 * glow * glow + 0.3 * glow + 0.55 * rays * exp(-r * 0.6) + 0.8 * streak);

    // The figure: its own shading, as blues; its brightest parts stay white.
    let lum = dot(color, vec3(0.2126, 0.7152, 0.0722));
    var body = mix(vec3(0.012, 0.016, 0.11), vec3(0.1, 0.13, 0.5), smoothstep(0.02, 0.7, lum));
    body = mix(body, vec3(1.3, 1.3, 1.5), smoothstep(0.75, 1.3, lum) * 0.7);

    // The light wraps round the figure's edges: the more mist near this pixel,
    // the more of the light it takes.
    let here = figure(p);
    let reach = size.y * 0.012;
    var open = 0.0;
    for (var i = 0; i < 8; i++) {
        let a = f32(i) * 0.7853982;
        let way = vec2(cos(a), sin(a));
        open += 1.0 - figure(p + way * reach);
        open += 1.0 - figure(p + way * reach * 2.6);
    }
    open /= 16.0;
    body += vec3(0.8, 0.85, 1.2) * pow(open, 1.6) * (0.35 + 1.3 * glow);
    // Mist and streaks drift in front of it too.
    body = mix(body, mist, 0.06 + 0.55 * streak + 0.12 * clouds * glow);
    return mix(mist, body, here);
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
    if mirror.haze.x > 0.001 {
        color = mix(color, hazed(color, p.xy), mirror.haze.x);
    }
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
