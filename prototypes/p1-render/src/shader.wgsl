// SPDX-License-Identifier: Zlib

struct Globals { size: vec2<f32>, pad: vec2<f32> };
@group(0) @binding(0) var<uniform> globals: Globals;
@group(0) @binding(1) var atlas: texture_2d<f32>;

struct RectIn {
    @location(0) rect: vec4<f32>,   // x, y, w, h
    @location(1) radius: f32,
    @location(2) color: vec4<f32>,  // straight rgba 0..1
};
struct RectOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) local: vec2<f32>,
    @location(1) half: vec2<f32>,
    @location(2) radius: f32,
    @location(3) color: vec4<f32>,
};

fn corner(i: u32) -> vec2<f32> {
    // two triangles of a unit quad
    var c = array<vec2<f32>, 6>(
        vec2(0.0, 0.0), vec2(1.0, 0.0), vec2(0.0, 1.0),
        vec2(1.0, 0.0), vec2(1.0, 1.0), vec2(0.0, 1.0));
    return c[i];
}
fn to_clip(p: vec2<f32>) -> vec4<f32> {
    return vec4(p.x / globals.size.x * 2.0 - 1.0, 1.0 - p.y / globals.size.y * 2.0, 0.0, 1.0);
}

@vertex
fn vs_rect(@builtin(vertex_index) vi: u32, r: RectIn) -> RectOut {
    let c = corner(vi);
    var o: RectOut;
    let p = r.rect.xy + c * r.rect.zw;
    o.pos = to_clip(p);
    o.half = r.rect.zw * 0.5;
    o.local = (c - vec2(0.5)) * r.rect.zw;
    o.radius = min(r.radius, min(o.half.x, o.half.y));
    o.color = r.color;
    return o;
}

@fragment
fn fs_rect(i: RectOut) -> @location(0) vec4<f32> {
    let q = abs(i.local) - i.half + vec2(i.radius);
    let d = length(max(q, vec2(0.0))) + min(max(q.x, q.y), 0.0) - i.radius;
    let cov = clamp(0.5 - d, 0.0, 1.0);
    let a = i.color.a * cov;
    return vec4(i.color.rgb * a, a);
}

struct GlyphIn {
    @location(0) dst: vec4<f32>,    // x, y, w, h
    @location(1) src: vec2<f32>,    // atlas x, y (pixels)
    @location(2) color: vec4<f32>,
};
struct GlyphOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) texel: vec2<f32>,
    @location(1) color: vec4<f32>,
};

@vertex
fn vs_glyph(@builtin(vertex_index) vi: u32, g: GlyphIn) -> GlyphOut {
    let c = corner(vi);
    var o: GlyphOut;
    o.pos = to_clip(g.dst.xy + c * g.dst.zw);
    o.texel = g.src + c * g.dst.zw;
    o.color = g.color;
    return o;
}

@fragment
fn fs_glyph(i: GlyphOut) -> @location(0) vec4<f32> {
    let t = vec2<i32>(floor(i.texel));
    let cov = textureLoad(atlas, t, 0).r;
    let a = i.color.a * cov;
    return vec4(i.color.rgb * a, a);
}
