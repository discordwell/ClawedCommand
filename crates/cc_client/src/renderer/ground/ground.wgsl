// The ground of a map. The mesh gives the shape (tops, cliff sides, rocks); this
// decides the colour of every pixel from a picture with one texel per tile.
// Where two natural kinds of ground meet, the border is the line where the
// blended weight of the upper kind passes one half, bent by noise: no zigzag
// along the tiles, and sharp at every zoom.

#import bevy_sprite::mesh2d_vertex_output::VertexOutput
#import bevy_sprite::mesh2d_view_bindings::globals

struct Look {
    // rgb, layer
    base: vec4<f32>,
    // rgb of the broad patches
    tint: vec4<f32>,
}

struct Ground {
    // width and height of the map in tiles, 1 for a plain drawing
    size: vec4<f32>,
    // what lies around the map
    backdrop: vec4<f32>,
    looks: array<Look, 20>,
}

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> ground: Ground;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var tiles: texture_2d<f32>;
// r, g: soft clouds. b: distance to scattered points. a: grain.
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var noise: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(3) var noise_sampler: sampler;

const WATER: i32 = 4;
const SHALLOWS: i32 = 5;
const DIRT: i32 = 1;
const FOREST: i32 = 3;
const ROCK: i32 = 6;
const RAMP: i32 = 7;
const ROAD: i32 = 8;
const RUINS: i32 = 9;
const FIRST_BUILT: i32 = 10;
const CONCRETE: i32 = 10;
const LINOLEUM: i32 = 11;
const CARPET: i32 = 12;
const GRATE: i32 = 13;
const DRYWALL: i32 = 14;
const SIDEWALK: i32 = 15;
const BOARDWALK: i32 = 16;
const STEPS: i32 = 18;
const FACADE: i32 = 19;

// Marks added to the elevation (0 to 3) in a tile's texel; see mesh.rs.
const LEVEL: i32 = 15;
const SLOPE: u32 = 7u;
const LAVA: u32 = 6u;
const TOXIC: u32 = 5u;
const BLOCKED: u32 = 4u;

// Kind, elevation with marks, low edges, high edges.
fn tile(p: vec2<i32>) -> vec4<i32> {
    let inside = clamp(p, vec2<i32>(0), vec2<i32>(ground.size.xy) - 1);
    return vec4<i32>(round(textureLoad(tiles, inside, 0) * 255.0));
}

fn has(bits: i32, bit: u32) -> f32 {
    return f32((bits >> bit) & 1);
}

// 1 on the lines v = 0, 1, 2, ..., `width` wide on each side, `px` soft.
fn lines(v: f32, width: f32, px: f32) -> f32 {
    let d = abs(v - round(v));
    return 1.0 - smoothstep(width, width + px, d);
}

struct Noise {
    broad: vec4<f32>,
    mid: vec4<f32>,
    fine: vec4<f32>,
}

// Fine detail goes away before it is smaller than the pixels.
fn detail(px: f32, size: f32) -> f32 {
    return 1.0 - smoothstep(0.25 * size, 0.6 * size, px);
}

fn natural(kind: i32, g: vec2<f32>, n: Noise, px: f32, axis: f32) -> vec3<f32> {
    let look = ground.looks[kind];
    let patches = smoothstep(0.42, 0.58, n.broad.r + (n.mid.r - 0.5) * 0.5);
    var c = mix(look.base.rgb, look.tint.rgb, patches);
    c *= 1.0 + (n.mid.g - 0.5) * 0.16 + (n.fine.a - 0.5) * 0.09 * detail(px, 0.12);
    if kind == DIRT || kind == ROAD {
        let pebble = 1.0 - smoothstep(0.10, 0.16, n.fine.b);
        c *= 1.0 - 0.10 * pebble * detail(px, 0.2);
    }
    if kind == RAMP {
        let along = select(g.y, g.x, axis < 1.5);
        // Worn treads across the way up.
        let band = 0.5 + 0.5 * cos((along + 0.10 * (n.fine.r - 0.5)) * 6.2832 * 4.0);
        c *= 1.0 - 0.20 * smoothstep(0.45, 0.95, band) * detail(px, 0.25) * step(0.5, axis);
    }
    if kind == RUINS {
        let slab = max(lines(g.x * 1.5 + 0.25, 0.02, px * 2.0), lines(g.y * 1.5 + 0.1, 0.02, px * 2.0));
        c *= 1.0 - 0.22 * slab * detail(px, 0.3);
    }
    return c;
}

// Light on the water: thin lines where two drifting patterns are equal.
fn glints(g: vec2<f32>, t: f32) -> f32 {
    let a = textureSampleLevel(noise, noise_sampler, g * 0.21 + t * vec2<f32>(0.006, 0.004), 1.0).g;
    let b = textureSampleLevel(noise, noise_sampler, g * 0.17 - t * vec2<f32>(0.005, 0.007), 1.0).r;
    return 1.0 - smoothstep(0.0, 0.035, abs(a - b));
}

fn water(g: vec2<f32>, n: Noise, deep: f32, land: f32) -> vec3<f32> {
    let t = globals.time;
    let shallow = ground.looks[SHALLOWS];
    let sea = ground.looks[WATER];
    let depth = smoothstep(0.35, 0.65, deep + (n.fine.r - 0.5) * 0.1);
    var c = mix(
        mix(shallow.base.rgb, shallow.tint.rgb, smoothstep(0.4, 0.6, n.mid.g)),
        mix(sea.base.rgb, sea.tint.rgb, smoothstep(0.4, 0.6, n.broad.r)),
        depth,
    );
    if ground.size.z < 0.5 {
        c *= 1.0 + glints(g, t) * mix(0.13, 0.17, depth);
    }
    // Two lines of foam that breathe along the shore.
    let swell = land + 0.035 * sin(t * 0.8 + n.mid.r * 14.0);
    let near = smoothstep(0.37, 0.40, swell) * (1.0 - smoothstep(0.42, 0.45, swell));
    let far = smoothstep(0.22, 0.24, swell) * (1.0 - smoothstep(0.25, 0.27, swell));
    let foam = near * 0.55 + far * 0.25 * smoothstep(0.45, 0.6, n.fine.g);
    return mix(c, vec3<f32>(0.72, 0.82, 0.82), foam);
}

fn built(kind: i32, g: vec2<f32>, n: Noise, px: f32, axis: f32) -> vec3<f32> {
    let look = ground.looks[kind];
    var c = mix(look.base.rgb, look.tint.rgb, smoothstep(0.35, 0.65, n.broad.r));
    c *= 1.0 + (n.fine.a - 0.5) * 0.05 * detail(px, 0.12);
    let e = g + 0.5;
    if kind == CONCRETE {
        c *= 1.0 - 0.16 * max(lines(e.x * 0.5, 0.008, px), lines(e.y * 0.5, 0.008, px));
    } else if kind == LINOLEUM {
        let check = fract((floor(e.x * 2.0) + floor(e.y * 2.0)) * 0.5) * 2.0;
        c *= 1.0 - 0.045 * check;
    } else if kind == CARPET {
        let check = fract((floor(e.x) + floor(e.y)) * 0.5) * 2.0;
        c *= 1.0 - 0.05 * check;
    } else if kind == GRATE {
        let bars = max(lines(e.x * 4.0, 0.12, px * 5.0), lines(e.y * 4.0, 0.12, px * 5.0));
        c *= 1.0 - 0.22 * (1.0 - bars) * detail(px, 0.25);
    } else if kind == SIDEWALK {
        c *= 1.0 - 0.17 * max(lines(e.x * 2.0, 0.018, px * 2.0), lines(e.y * 2.0, 0.018, px * 2.0)) * detail(px, 0.5);
    } else if kind == BOARDWALK {
        let plank = floor(e.y * 4.0);
        c *= 0.94 + 0.12 * fract(plank * 0.618);
        c *= 1.0 - 0.35 * lines(e.y * 4.0, 0.03, px * 4.0) * detail(px, 0.25);
        c *= 1.0 - 0.25 * lines(e.x * 0.5 + fract(plank * 0.381), 0.008, px) * detail(px, 0.25);
    } else if kind == STEPS {
        let along = fract(select(e.y, e.x, axis < 1.5) * 4.0);
        c *= 1.0 - 0.28 * smoothstep(0.6, 1.0, along) + 0.10 * (1.0 - smoothstep(0.0, 0.25, along));
    } else if kind == FACADE {
        c *= 1.0 - 0.10 * lines(e.y * 4.0, 0.05, px * 4.0) * detail(px, 0.25);
    }
    return c;
}

// Light on the upper edges of cliffs, shade at the foot of higher ground.
fn edges(c: vec3<f32>, own: vec4<i32>, rel: vec2<f32>, n: Noise, px: f32) -> vec3<f32> {
    // Distance to the edges +x, +y, -x, -y.
    let d = vec4<f32>(0.5 - rel.x, 0.5 - rel.y, 0.5 + rel.x, 0.5 + rel.y);
    let low = vec4<f32>(has(own.z, 0u), has(own.z, 1u), has(own.z, 2u), has(own.z, 3u));
    let high = vec4<f32>(has(own.w, 0u), has(own.w, 1u), has(own.w, 2u), has(own.w, 3u));
    let width = 0.055 + 0.05 * (n.fine.r - 0.5);
    let rims = low * (1.0 - smoothstep(vec4<f32>(width), vec4<f32>(width + px + 0.02), d));
    let rim = max(max(rims.x, rims.y), max(rims.z, rims.w));
    // The light comes from the left: a long shade right of higher ground, a
    // short one everywhere else.
    let reach = vec4<f32>(0.16, 0.16, 0.55, 0.30);
    let depth = vec4<f32>(0.18, 0.18, 0.42, 0.30);
    var shade = high * depth * (1.0 - smoothstep(vec4<f32>(0.0), reach, d));
    var dark = max(max(shade.x, shade.y), max(shade.z, shade.w));
    let left = has(own.w, 5u) * (1.0 - smoothstep(0.0, 0.5, length(vec2<f32>(d.z, d.y))));
    let back = has(own.w, 6u) * (1.0 - smoothstep(0.0, 0.42, length(vec2<f32>(d.z, d.w))));
    dark = max(dark, 0.36 * max(left, back));
    return mix(c, c * 1.32 + 0.012, rim * 0.75) * (1.0 - dark);
}

// What hurts or stops a unit is the one thing on the ground that is loud.
fn hazards(ground_colour: vec3<f32>, danger: vec3<f32>, g: vec2<f32>, n: Noise, px: f32) -> vec3<f32> {
    if danger.x + danger.y + danger.z == 0.0 {
        return ground_colour;
    }
    let t = globals.time;
    var c = ground_colour;
    // Cracks run where two patterns are equal.
    let drift = textureSampleLevel(noise, noise_sampler, g * 0.13 + t * vec2<f32>(0.003, 0.002), 2.0).rg;
    let crack = 1.0 - smoothstep(0.012, 0.045, abs(drift.r - drift.g));
    c = mix(c, c * mix(0.62, 0.25, crack), smoothstep(0.45, 0.55, danger.z));
    let poison = smoothstep(0.42, 0.58, danger.y);
    c = mix(c, mix(vec3<f32>(0.19, 0.27, 0.05), vec3<f32>(0.42, 0.52, 0.10), smoothstep(0.4, 0.6, drift.r)), poison * 0.72);
    let pulse = 0.85 + 0.15 * sin(t * 1.3 + n.mid.r * 9.0);
    let crust = mix(vec3<f32>(0.075, 0.030, 0.025), vec3<f32>(0.16, 0.045, 0.025), n.mid.g);
    let molten = mix(crust, vec3<f32>(1.0, 0.36, 0.05) * pulse, crack);
    let edge = 1.0 - smoothstep(0.0, 0.14, abs(danger.x - 0.5));
    c = mix(c, mix(molten, vec3<f32>(1.0, 0.42, 0.08) * pulse, edge * 0.8), smoothstep(0.5 - px, 0.5 + px, danger.x));
    return c;
}

fn top(in: VertexOutput, n: Noise, px: f32) -> vec3<f32> {
    let g = in.uv;
    let at = vec2<i32>(round(g));
    let own = tile(at);
    let rel = g - vec2<f32>(at);
    let axis = in.color.w;
    if own.x >= FIRST_BUILT {
        return edges(built(own.x, g, n, px, axis), own, rel, n, px);
    }

    // The four tiles around the bent position and their weights.
    let q = g + (n.mid.rg - 0.5) * 0.95 + (n.fine.rg - 0.5) * 0.16;
    let corner = floor(q);
    let f = q - corner;
    let first = vec2<i32>(corner);
    var kinds: array<i32, 4>;
    var weights = array<f32, 4>(
        (1.0 - f.x) * (1.0 - f.y), f.x * (1.0 - f.y), (1.0 - f.x) * f.y, f.x * f.y,
    );
    // How much lava, poison and broken ground lies here.
    var danger = vec3<f32>(0.0);
    for (var i = 0; i < 4; i++) {
        let other = tile(first + vec2<i32>(i & 1, i >> 1u));
        // Ground across a cliff or under a floor does not reach over here.
        let joined = other.x < FIRST_BUILT
            && ((other.y & LEVEL) == (own.y & LEVEL) || ((other.y | own.y) >> SLOPE) == 1);
        kinds[i] = select(own.x, other.x, joined);
        danger += weights[i] * vec3<f32>(has(other.y, LAVA), has(other.y, TOXIC), has(other.y, BLOCKED));
    }
    // Lowest layer first.
    for (var i = 0; i < 3; i++) {
        for (var j = 0; j < 3 - i; j++) {
            if ground.looks[kinds[j]].base.w > ground.looks[kinds[j + 1]].base.w {
                let k = kinds[j];
                kinds[j] = kinds[j + 1];
                kinds[j + 1] = k;
                let w = weights[j];
                weights[j] = weights[j + 1];
                weights[j + 1] = w;
            }
        }
    }

    var land = 0.0;
    var deep = 0.0;
    for (var i = 0; i < 4; i++) {
        if kinds[i] == WATER {
            deep += weights[i];
        } else if kinds[i] != SHALLOWS {
            land += weights[i];
        }
    }
    var c = vec3<f32>(0.0);
    if land < 1.0 {
        c = water(g, n, deep / (1.0 - land), land);
    }
    var above = 1.0;
    for (var i = 0; i < 4; i++) {
        let kind = kinds[i];
        let weight = above;
        above -= weights[i];
        if kind == WATER || kind == SHALLOWS {
            continue;
        }
        if i == 0 {
            c = natural(kind, g, n, px, axis);
            continue;
        }
        let lower = kinds[i - 1];
        if lower == kind {
            continue;
        }
        let edge = weight - 0.5;
        let shore = lower == WATER || lower == SHALLOWS;
        // The upper kind throws a small shade on the lower one and has a light rim.
        c *= 1.0 - select(0.14, 0.34, shore) * smoothstep(-0.10, 0.0, edge);
        var upper = natural(kind, g, n, px, axis);
        let rim = 1.0 - smoothstep(0.03, 0.09, edge);
        if shore {
            // A strip of wet sand between any ground and the water.
            upper = mix(upper, ground.looks[2].base.rgb * 0.82, rim);
        } else {
            upper = mix(upper, upper * 1.10, rim);
        }
        c = mix(c, upper, smoothstep(-px, px, edge));
    }
    c = edges(c * in.color.z, own, rel, n, px);
    return hazards(c, danger, g, n, px);
}

// Upright sides. `info`: surface, kind, pixels below the upper edge, pixels
// above the lower edge.
fn side(info: vec4<f32>, n: Noise) -> vec3<f32> {
    let surface = i32(round(info.x));
    let kind = i32(round(info.y));
    let lit = surface == 1 || surface == 4;
    let look = ground.looks[kind].base.rgb;
    var c: vec3<f32>;
    if kind >= FIRST_BUILT {
        c = look * select(0.86, 0.94, kind == DRYWALL);
        c *= 1.0 - 0.18 * (1.0 - smoothstep(2.5, 3.5, info.w));
    } else {
        // Layers of earth and stone, the ground's own colour hanging over the top.
        c = mix(vec3<f32>(0.235, 0.195, 0.150), look, 0.22);
        c *= 0.80 + 0.42 * smoothstep(0.35, 0.65, n.fine.r) - 0.10 * step(n.fine.b, 0.2);
        let fringe = 2.5 + 7.0 * (n.fine.g - 0.35);
        c = mix(look * 1.12, c, smoothstep(fringe - 0.6, fringe + 0.6, info.z));
        c *= 1.0 - 0.30 * (1.0 - smoothstep(0.0, 7.0, info.w));
    }
    c *= select(0.60, 0.98, lit);
    if surface >= 4 {
        c = mix(c, ground.backdrop.rgb, smoothstep(10.0, 34.0, info.z));
    }
    return c;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let g = in.uv;
    let size = fwidth(g);
    let px = max(size.x, size.y);
    let surface = i32(round(in.color.x));
    let upright = surface == 1 || surface == 2 || surface >= 4;
    let along = select(g.y, g.x, surface == 1 || surface == 4);
    let turned = vec2<f32>(g.x * 0.8 - g.y * 0.6, g.x * 0.6 + g.y * 0.8);
    var n: Noise;
    n.mid = textureSample(noise, noise_sampler, g * 0.17 + 0.37);
    if ground.size.z > 0.5 {
        n.broad = n.mid.grba;
        n.fine = vec4<f32>(0.5);
    } else {
        n.broad = textureSample(noise, noise_sampler, turned * 0.041);
        n.fine = textureSample(
            noise,
            noise_sampler,
            select(turned.yx * 0.71, vec2<f32>(along * 0.34, in.color.z * 0.014), upright),
        );
    }
    var c: vec3<f32>;
    if upright {
        c = side(in.color, n);
    } else if surface == 3 {
        let look = ground.looks[ROCK];
        c = mix(look.base.rgb, look.tint.rgb, in.color.w);
        c *= in.color.z * (1.0 + (n.fine.r - 0.5) * 0.25 + (n.mid.g - 0.5) * 0.2);
    } else {
        c = top(in, n, px);
    }
    return vec4<f32>(c, 1.0);
}
