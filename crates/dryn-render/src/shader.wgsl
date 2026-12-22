// SPDX-License-Identifier: Zlib

// Rounded rectangles: one quad per rectangle, edges from a signed distance.

struct Screen {
    size: vec2<f32>,
    _pad: vec2<f32>,
}

@group(0) @binding(0) var<uniform> screen: Screen;

struct Instance {
    @location(0) rect: vec4<f32>,
    @location(1) color: vec4<f32>,
    @location(2) radius: f32,
}

struct Vertex {
    @builtin(position) position: vec4<f32>,
    @location(0) from_center: vec2<f32>,
    @location(1) half_size: vec2<f32>,
    @location(2) color: vec4<f32>,
    @location(3) radius: f32,
}

@vertex
fn vertex(@builtin(vertex_index) index: u32, instance: Instance) -> Vertex {
    var corners = array<vec2<f32>, 6>(
        vec2(0.0, 0.0), vec2(1.0, 0.0), vec2(0.0, 1.0),
        vec2(0.0, 1.0), vec2(1.0, 0.0), vec2(1.0, 1.0),
    );
    let corner = corners[index];
    // One extra pixel around, for the soft edge.
    let pixel = instance.rect.xy - 1.0 + corner * (instance.rect.zw + 2.0);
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
    return out;
}

@fragment
fn fragment(in: Vertex) -> @location(0) vec4<f32> {
    let q = abs(in.from_center) - in.half_size + in.radius;
    let distance = length(max(q, vec2(0.0))) + min(max(q.x, q.y), 0.0) - in.radius;
    let coverage = clamp(0.5 - distance, 0.0, 1.0);
    let alpha = in.color.a * coverage;
    return vec4(in.color.rgb * alpha, alpha);
}
