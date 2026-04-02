struct Globals {
    surface_and_origin: vec4<f32>,
    cell_size_and_padding: vec4<f32>,
    glyph_and_atlas_size: vec4<f32>,
};

@group(0) @binding(0)
var glyph_texture: texture_2d<f32>;
@group(0) @binding(1)
var glyph_sampler: sampler;
@group(0) @binding(2)
var<uniform> globals: Globals;

struct VertexInput {
    @location(0) cell_pos: vec2<f32>,
    @location(1) atlas_cell: vec2<f32>,
    @location(2) foreground: vec4<f32>,
    @location(3) background: vec4<f32>,
};

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) local_uv: vec2<f32>,
    @location(1) atlas_cell: vec2<f32>,
    @location(2) foreground: vec4<f32>,
    @location(3) background: vec4<f32>,
};

@vertex
fn vs_main(input: VertexInput, @builtin(vertex_index) vertex_index: u32) -> VertexOutput {
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 0.0), vec2<f32>(1.0, 1.0),
        vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 1.0), vec2<f32>(0.0, 1.0),
    );
    let surface_size = globals.surface_and_origin.xy;
    let origin = globals.surface_and_origin.zw;
    let cell_size = globals.cell_size_and_padding.xy;
    let corner = corners[vertex_index];
    let pixel_pos = origin + (input.cell_pos + corner) * cell_size;

    var out: VertexOutput;
    out.position = vec4<f32>(
        (pixel_pos.x / surface_size.x) * 2.0 - 1.0,
        1.0 - (pixel_pos.y / surface_size.y) * 2.0,
        0.0,
        1.0,
    );
    out.local_uv = corner;
    out.atlas_cell = input.atlas_cell;
    out.foreground = input.foreground;
    out.background = input.background;
    return out;
}

@fragment
fn fs_main(input: VertexOutput) -> @location(0) vec4<f32> {
    let glyph_size = globals.glyph_and_atlas_size.xy;
    let atlas_size = globals.glyph_and_atlas_size.zw;
    let glyph_pixel = input.local_uv * (glyph_size - vec2<f32>(1.0, 1.0)) + vec2<f32>(0.5, 0.5);
    let atlas_pixel = input.atlas_cell * glyph_size + glyph_pixel;
    let atlas_uv = atlas_pixel / atlas_size;
    let mask = textureSample(glyph_texture, glyph_sampler, atlas_uv).r;
    return mix(input.background, input.foreground, vec4<f32>(mask, mask, mask, mask));
}
