// Fog of war: one sheet over the map. The picture has one texel per tile
// (r: ever seen, g: in sight now); it is read smoothly and bent by noise, so
// its edge is soft and never follows the tiles.

#import bevy_sprite::mesh2d_vertex_output::VertexOutput
#import bevy_sprite::mesh2d_view_bindings::globals

struct Fog {
    // rgb of the fog; the same as what lies around the map
    colour: vec4<f32>,
    // width and height of the map in tiles, 1 for a plain drawing
    size: vec4<f32>,
}

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> fog: Fog;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var sight: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var sight_sampler: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(3) var noise: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(4) var noise_sampler: sampler;

const UNSEEN: f32 = 0.80;
const REMEMBERED: f32 = 0.42;

// A smooth (cubic B-spline) reading of the picture out of four soft ones.
fn smooth_sight(place: vec2<f32>) -> vec2<f32> {
    let p = place - 0.5;
    let i = floor(p);
    let f = p - i;
    let f2 = f * f;
    let f3 = f2 * f;
    let w0 = (1.0 - f) * (1.0 - f) * (1.0 - f) / 6.0;
    let w1 = (4.0 - 6.0 * f2 + 3.0 * f3) / 6.0;
    let w3 = f3 / 6.0;
    let w2 = 1.0 - w0 - w1 - w3;
    let s0 = w0 + w1;
    let s1 = w2 + w3;
    let t0 = (i - 0.5 + w1 / s0 + 0.0) / fog.size.xy;
    let t1 = (i + 1.5 + w3 / s1 + 0.0) / fog.size.xy;
    let a = textureSampleLevel(sight, sight_sampler, vec2<f32>(t0.x, t0.y), 0.0).rg * s0.x * s0.y;
    let b = textureSampleLevel(sight, sight_sampler, vec2<f32>(t1.x, t0.y), 0.0).rg * s1.x * s0.y;
    let c = textureSampleLevel(sight, sight_sampler, vec2<f32>(t0.x, t1.y), 0.0).rg * s0.x * s1.y;
    let d = textureSampleLevel(sight, sight_sampler, vec2<f32>(t1.x, t1.y), 0.0).rg * s1.x * s1.y;
    return a + b + c + d;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let g = in.uv;
    let t = globals.time;
    var slow = 0.5;
    var bend = vec2<f32>(0.0);
    if fog.size.z < 0.5 {
        slow = textureSampleLevel(noise, noise_sampler, g * 0.031 + t * vec2<f32>(0.0011, 0.0007), 2.0).r;
        // A blurred level of the noise: wide bends without a ragged edge.
        bend = textureSampleLevel(noise, noise_sampler, g * 0.09 - t * vec2<f32>(0.0012, 0.0009), 4.0).rg - 0.5;
    }
    let s = smooth_sight(g + 0.5 + bend * 3.0);
    let seen = smoothstep(0.15, 0.85, s.x);
    let clear = smoothstep(0.15, 0.80, s.y);
    let unseen = UNSEEN + (slow - 0.5) * 0.22;
    let alpha = mix(mix(unseen, REMEMBERED, seen), 0.0, clear);
    return vec4<f32>(fog.colour.rgb, alpha);
}
