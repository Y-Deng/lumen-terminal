// A strip of four vertices per mask. The first vertex encodes the physical
// baseline origin, so moving a row doesn't change its instance buffer.
@group(0) @binding(0) var atlas: texture_2d<f32>;
@group(0) @binding(1) var<uniform> pane: vec4<f32>;

struct Vertex {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
}

@vertex fn vs(@builtin(vertex_index) vertex: u32,
              @location(0) pos: vec2<i32>,
              @location(1) rect: vec4<u32>,
              @location(2) ink: vec4<f32>) -> Vertex {
    let corner = vec2<u32>(vertex & 1u, (vertex >> 1u) & 1u) * rect.zw;
    let point = pos + vec2<i32>(corner) + vec2<i32>(0, i32(vertex >> 2u) - 65536);
    let ndc = (vec2<f32>(point) - pane.xy) / pane.zw * 2.0 - 1.0;
    return Vertex(vec4<f32>(ndc.x, -ndc.y, 0.0, 1.0), vec2<f32>(rect.xy + corner), ink);
}

@fragment fn fs(in: Vertex) -> @location(0) vec4<f32> {
    let coverage = textureLoad(atlas, vec2<i32>(in.uv), 0).r;
    return vec4<f32>(in.color.rgb, coverage * in.color.a);
}
