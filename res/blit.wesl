import lygia::color::tonemap::aces::tonemapACES3;
import lygia::color::exposure::exposure3;
import lygia::color::space::rgb2luma::rgb2luma;
import lygia::color::vibrance::vibrance3;
import lygia::color::dither::blueNoise::ditherBlueNoise3;
import lygia::color::whiteBalance::whiteBalance3;

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(1) uv: vec2<f32>,
}

@vertex
fn vs_main(@builtin(vertex_index) in_vertex_index: u32) -> VertexOutput {
    var out: VertexOutput;
    out.uv = vec2<f32>(f32((in_vertex_index << 1) & 2), f32(in_vertex_index & 2));
    out.clip_position = vec4<f32>(out.uv * 2 - 1, 0, 1);
    out.uv.y = 1 - out.uv.y;
    return out;
}

@group(0) @binding(0)
var render_texture: texture_2d<f32>;

@group(0) @binding(1)
var render_sampler: sampler;

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let hdr = textureSample(render_texture, render_sampler, in.uv).xyz;
    // white balance
    let balanced = whiteBalance3(hdr, 0.35, 0.0);
    // tonemap + exposure boost
    var out = tonemapACES3(exposure3(balanced, 0.2));
    let luma = rgb2luma(out);

    // some random split toning color grading i found somewhere
    let shadow_w = (1.0 - luma) * (1.0 - luma);
    let high_w = luma * luma;
    out += shadow_w * vec3<f32>(-0.012, 0.004, 0.022);
    out *= vec3<f32>(1.0) + high_w * vec3<f32>(0.05, 0.02, -0.04);

    // saturation boost
    out = vibrance3(out, 0.5);

    // vignette
    let d = in.uv - 0.5;
    let k = 0.25;
    out *= 1.0 - k * dot(d, d);

    // dither
    out = ditherBlueNoise3(out, in.clip_position.xy);
    return vec4<f32>(out, 1.0);
}
