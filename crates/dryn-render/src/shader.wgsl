// SPDX-License-Identifier: Zlib

// One quad per item. A rectangle gets its edges from a signed distance; a glyph reads its
// coverage from the atlas, one texel per pixel.

struct Screen {
    size: vec2<f32>,
    _pad: vec2<f32>,
}

@group(0) @binding(0) var<uniform> screen: Screen;
@group(0) @binding(1) var atlas: texture_2d<f32>;

struct Instance {
    @location(0) rect: vec4<f32>,
    @location(1) color: vec4<f32>,
    @location(2) radius: f32,
    @location(3) is_glyph: f32,
    @location(4) texel: vec2<f32>,
}

struct Vertex {
    @builtin(position) position: vec4<f32>,
    @location(0) from_center: vec2<f32>,
    @location(1) half_size: vec2<f32>,
    @location(2) color: vec4<f32>,
    @location(3) radius: f32,
    @location(4) @interpolate(flat) is_glyph: f32,
    @location(5) texel: vec2<f32>,
}

@vertex
fn vertex(@builtin(vertex_index) index: u32, instance: Instance) -> Vertex {
    var corners = array<vec2<f32>, 6>(
        vec2(0.0, 0.0), vec2(1.0, 0.0), vec2(0.0, 1.0),
        vec2(0.0, 1.0), vec2(1.0, 0.0), vec2(1.0, 1.0),
    );
    let corner = corners[index];
    // One extra pixel around a rectangle, for the soft edge.
    let margin = 1.0 - instance.is_glyph;
    let pixel = instance.rect.xy - margin + corner * (instance.rect.zw + 2.0 * margin);
    var out: Vertex;
    out.position = vec4(
        pixel.x / screen.size.x * 2.0 - 1.0,
        1.0 - pixel.y / screen.size.y * 2.0,
        0.0,
        1.0,
    );
    out.half_size = instance.rect.zw * 0.5;
    out.from_center = pixel - (instance.rect.xy + out.half_size);
    out.color = instance.color;
    out.radius = instance.radius;
    out.is_glyph = instance.is_glyph;
    out.texel = instance.texel + corner * instance.rect.zw;
    return out;
}

@fragment
fn fragment(in: Vertex) -> @location(0) vec4<f32> {
    let q = abs(in.from_center) - in.half_size + in.radius;
    let distance = length(max(q, vec2(0.0))) + min(max(q.x, q.y), 0.0) - in.radius;
    var coverage = clamp(0.5 - distance, 0.0, 1.0);
    if in.is_glyph > 0.5 {
        coverage = textureLoad(atlas, vec2<i32>(in.texel), 0).r;
    }
    let alpha = in.color.a * coverage;
    return vec4(in.color.rgb * alpha, alpha);
}
