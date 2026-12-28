import package::ray::base_uv;
import package::constants::{MAX_GEOMETRY_DEPTH, SKY_DEPTH};

@group(0) @binding(0)
var source: texture_storage_2d<rgba16float, read>;
@group(0) @binding(1)
var motion_vectors: texture_storage_2d<rgba16float, read>;
@group(0) @binding(2)
var read_history: texture_2d<f32>;
@group(0) @binding(3)
var write_history: texture_storage_2d<rgba16float, write>;
@group(0) @binding(4)
var read_sampler: sampler;

const BLEND: f32 = 0.1;
const VARIANCE_GAMMA: f32 = 1.5;
const DEPTH_REJECT_THRESHOLD: f32 = 0.05;

@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3u) {
    let size = vec2f(textureDimensions(source));
    if any(id.xy >= vec2u(size)) {
        return;
    }
    let pixel = vec2i(id.xy);
    let max_pixel = vec2i(size) - 1;

    let current_color = textureLoad(source, pixel);
    let motion = textureLoad(motion_vectors, pixel);
    let uv = base_uv(vec2f(pixel), vec2u(size));
    let prev_uv = uv - motion.xy;
    let cur_depth = motion.w;

    if any(prev_uv < vec2f(0.0)) || any(prev_uv > vec2f(1.0))
        || is_disoccluded(prev_uv, motion.z, size) {
        textureStore(write_history, pixel, vec4f(current_color.rgb, cur_depth));
        return;
    }

    var m1 = vec3f(0.0);
    var m2 = vec3f(0.0);
    var min_c = vec3f(1e9);
    var max_c = vec3f(-1e9);
    for(var y = -1; y <= 1; y++) {
        for(var x = -1; x <= 1; x++) {
            let p = clamp(pixel + vec2i(x, y), vec2i(0), max_pixel);
            let c = rgb_to_ycocg(tonemap(textureLoad(source, p).rgb));
            m1 += c;
            m2 += c * c;
            min_c = min(min_c, c);
            max_c = max(max_c, c);
        }
    }
    let mean = m1 / 9.0;
    let sigma = sqrt(max(m2 / 9.0 - mean * mean, vec3f(0.0)));
    let box_min = max(mean - VARIANCE_GAMMA * sigma, min_c);
    let box_max = min(mean + VARIANCE_GAMMA * sigma, max_c);

    let history_rgb = sample_catmull_rom(prev_uv, size);
    let history = clip_aabb(rgb_to_ycocg(tonemap(history_rgb)), box_min, box_max);

    let current = rgb_to_ycocg(tonemap(current_color.rgb));
    let result = mix(history, current, BLEND);

    textureStore(write_history, pixel, vec4f(inverse_tonemap(ycocg_to_rgb(result)), cur_depth));
}

fn is_disoccluded(prev_uv: vec2f, expected_depth: f32, size: vec2f) -> bool {
    let max_pixel = vec2i(size) - 1;
    let base = vec2i(floor(prev_uv * size - 0.5));
    let expected_sky = expected_depth > MAX_GEOMETRY_DEPTH;

    for(var y = 0; y <= 1; y++) {
        for(var x = 0; x <= 1; x++) {
            let p = clamp(base + vec2i(x, y), vec2i(0), max_pixel);
            let history_depth = textureLoad(read_history, p, 0).a;
            let history_sky = history_depth > MAX_GEOMETRY_DEPTH;

            if expected_sky {
                if history_sky {
                    return false;
                }
            } else if !history_sky {
                if abs(history_depth - expected_depth) <= DEPTH_REJECT_THRESHOLD * expected_depth {
                    return false;
                }
            }
        }
    }
    return true;
}

fn sample_catmull_rom(uv: vec2f, size: vec2f) -> vec3f {
    let sample_pos = uv * size;
    let tex_pos1 = floor(sample_pos - 0.5) + 0.5;
    let f = sample_pos - tex_pos1;

    let w0 = f * (-0.5 + f * (1.0 - 0.5 * f));
    let w1 = 1.0 + f * f * (-2.5 + 1.5 * f);
    let w2 = f * (0.5 + f * (2.0 - 1.5 * f));
    let w3 = f * f * (-0.5 + 0.5 * f);

    let w12 = w1 + w2;
    let offset12 = w2 / w12;

    let tex_pos0 = (tex_pos1 - 1.0) / size;
    let tex_pos3 = (tex_pos1 + 2.0) / size;
    let tex_pos12 = (tex_pos1 + offset12) / size;

    var result = vec3f(0.0);
    var weight = 0.0;

    var w = w12.x * w0.y;
    result += textureSampleLevel(read_history, read_sampler, vec2f(tex_pos12.x, tex_pos0.y), 0.0)
            .rgb * w;
    weight += w;

    w = w0.x * w12.y;
    result += textureSampleLevel(read_history, read_sampler, vec2f(tex_pos0.x, tex_pos12.y), 0.0)
            .rgb * w;
    weight += w;

    w = w12.x * w12.y;
    result += textureSampleLevel(read_history, read_sampler, tex_pos12, 0.0).rgb * w;
    weight += w;

    w = w3.x * w12.y;
    result += textureSampleLevel(read_history, read_sampler, vec2f(tex_pos3.x, tex_pos12.y), 0.0)
            .rgb * w;
    weight += w;

    w = w12.x * w3.y;
    result += textureSampleLevel(read_history, read_sampler, vec2f(tex_pos12.x, tex_pos3.y), 0.0)
            .rgb * w;
    weight += w;

    return max(result / weight, vec3f(0.0));
}

fn clip_aabb(color: vec3f, box_min: vec3f, box_max: vec3f) -> vec3f {
    let center = 0.5 * (box_max + box_min);
    let extents = 0.5 * (box_max - box_min) + 1e-5;
    let offset = color - center;
    let ts = abs(offset / extents);
    let t = max(ts.x, max(ts.y, ts.z));
    if t > 1.0 {
        return center + offset / t;
    }
    return color;
}

fn rgb_to_ycocg(rgb: vec3<f32>) -> vec3<f32> {
    let y = dot(rgb, vec3<f32>(0.25, 0.50, 0.25));
    let co = dot(rgb, vec3<f32>(0.50, 0.00, -0.50));
    let cg = dot(rgb, vec3<f32>(-0.25, 0.50, -0.25));
    return vec3<f32>(y, co, cg);
}

fn ycocg_to_rgb(ycocg: vec3<f32>) -> vec3<f32> {
    let y = ycocg.x;
    let co = ycocg.y;
    let cg = ycocg.z;
    return vec3<f32>(y + co - cg, y + cg, y - co - cg);
}

fn luma(rgb: vec3<f32>) -> f32 {
    return dot(rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
}

fn tonemap(rgb: vec3<f32>) -> vec3<f32> {
    return rgb / (1.0 + luma(rgb));
}

fn inverse_tonemap(rgb: vec3<f32>) -> vec3<f32> {
    return rgb / max(1.0 - luma(rgb), 1e-4);
}
