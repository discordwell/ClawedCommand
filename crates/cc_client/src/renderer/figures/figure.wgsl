// Bent pictures. Every corner says where it is, which pixel of the sheet it
// shows, and its colour. With `shape` above 0 only the outline counts: the
// figure is filled with the colour, grown by `shape` - 1 pixels of the sheet.

#import bevy_render::view::View

@group(0) @binding(0) var<uniform> view: View;
@group(1) @binding(0) var sheet: texture_2d<f32>;
@group(1) @binding(1) var smooth_sampler: sampler;

struct Corner {
    @location(0) place: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) color: vec4<f32>,
    @location(3) shape: f32,
}

struct Inked {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) shape: f32,
}

@vertex
fn vertex(in: Corner) -> Inked {
    var out: Inked;
    out.clip = view.clip_from_world * vec4<f32>(in.place, 1.0);
    out.uv = in.uv;
    out.color = in.color;
    out.shape = in.shape;
    return out;
}

@fragment
fn fragment(in: Inked) -> @location(0) vec4<f32> {
    let dx = dpdx(in.uv);
    let dy = dpdy(in.uv);
    let own = textureSampleGrad(sheet, smooth_sampler, in.uv, dx, dy);
    if in.shape < 0.5 {
        return own * in.color;
    }
    let reach = (in.shape - 1.0) / vec2<f32>(textureDimensions(sheet));
    var ink = own.a;
    for (var i = 0; i < 8; i++) {
        let way = f32(i) * 0.7853982;
        let at = in.uv + vec2<f32>(cos(way), sin(way)) * reach;
        ink = max(ink, textureSampleGrad(sheet, smooth_sampler, at, dx, dy).a);
    }
    return vec4<f32>(in.color.rgb, in.color.a * ink);
}
