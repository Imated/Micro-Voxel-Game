import package::types::{HitInfo, PointLight, Ray};
import package::constants::{
    BRICK_SIZE,
    CHUNK_SIZE,
    EPSILON,
    INFINITY,
    PI,
    SUN_DIR,
    WORLD_SIZE,
    WORLD_VOXELS
};
import package::bindings::{brick_pool, camera, chunks, lights, voxel_data};
import package::ray::{create_ray, ray_aabb};
import package::trace::{dda_begin, dda_step, trace_ray};
import package::brdf::{D, F, G};
import package::ao::compute_ao;
import package::helpers::{hash33, hsv_to_rgb, rgb_to_hsv};
import lygia::generative::random::random2;
import lygia::math::cubic::cubic2;
import package::world::{
    chunk_loaded,
    chunk_slot,
    flatten,
    get_brick_in_chunk,
    get_voxel_in_brick,
    grid_offset
};

const CLOUD_CELL: f32 = 16.0;
const CLOUD_BOTTOM: f32 = 1024.0;
const CLOUD_TOP: f32 = CLOUD_BOTTOM + f32(CLOUD_LAYERS) * CLOUD_CELL;
const CLOUD_VIEW_DISTANCE: f32 = 4096.0;
const CLOUD_SIGMA: f32 = 0.09;
const CLOUD_BOTTOM_CELL: i32 = i32(CLOUD_BOTTOM / CLOUD_CELL);
const CLOUD_LAYERS: i32 = 20;
const CLOUD_FADE_START: f32 = CLOUD_VIEW_DISTANCE * 0.6;

fn cloud_value_noise(p: vec2f) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = cubic2(f);
    return mix(
            mix(random2(i), random2(i + vec2(1.0, 0.0)), u.x),
            mix(random2(i + vec2(0.0, 1.0)), random2(i + vec2(1.0, 1.0)), u.x),
            u.y,
        );
}

fn cloud_coverage(xz: vec2f) -> f32 {
    var p = xz / 20.0;
    var sum = 0.0;
    var amp = 0.5;
    for(var i = 0; i < 3; i++) {
        sum += cloud_value_noise(p) * amp;
        p = p * 2.03 + 17.0;
        amp *= 0.5;
    }
    return sum / 0.875;
}

const CLOUD_COVERAGE_BOTTOM: f32 = 0.5;
const CLOUD_COVERAGE_TOP: f32 = 0.9;
const CLOUD_TAPER_POWER: f32 = 2.5;

fn cloud_threshold(h: f32) -> f32 {
    return mix(CLOUD_COVERAGE_BOTTOM, CLOUD_COVERAGE_TOP, pow(h, CLOUD_TAPER_POWER));
}

fn cell_h(cell_y: i32) -> f32 {
    return f32(cell_y - CLOUD_BOTTOM_CELL) / f32(CLOUD_LAYERS - 1);
}

fn column_top_layer(cov: f32) -> i32 {
    let t = saturate((cov - CLOUD_COVERAGE_BOTTOM) / (CLOUD_COVERAGE_TOP - CLOUD_COVERAGE_BOTTOM));
    let h_top = pow(t, 1.0 / CLOUD_TAPER_POWER);
    return i32(floor(h_top * f32(CLOUD_LAYERS - 1)));
}

fn sun_od(cell: vec3<i32>, coverage: f32) -> f32 {
    let layer = cell.y - CLOUD_BOTTOM_CELL;
    let depth_cells = f32(column_top_layer(coverage) - layer) + 0.5;
    let path = depth_cells * CLOUD_CELL / max(normalize(SUN_DIR).y, 0.15);
    return path * CLOUD_SIGMA;
}

fn henyey_greenstein_phase(in_cos: f32, in_g: f32) -> f32 {
    let num = 1.0 - in_g * in_g;
    let denom = 1.0 + in_g * in_g - 2.0 * in_g * in_cos;
    let rsqrt_denom = inverseSqrt(denom);
    return num * rsqrt_denom * rsqrt_denom * rsqrt_denom;
}

fn march_clouds(ray: Ray, max_t: f32) -> vec4f {
    let t0 = (CLOUD_BOTTOM - ray.origin.y) * ray.inv_dir.y;
    let t1 = (CLOUD_TOP - ray.origin.y) * ray.inv_dir.y;
    let t_enter = max(min(t0, t1), 0.0);
    let t_exit = min(max(t0, t1), min(max_t, CLOUD_VIEW_DISTANCE));
    if t_enter >= t_exit {
        return vec4f(vec3(0.0), 1.0);
    }

    let lo = vec3i(-1 << 30, i32(CLOUD_BOTTOM / CLOUD_CELL), -1 << 30);
    let hi = vec3i(1 << 30, i32(CLOUD_TOP / CLOUD_CELL), 1 << 30);
    let t_delta = abs(ray.inv_dir) * CLOUD_CELL;
    var dda = dda_begin(ray, t_enter, CLOUD_CELL, lo, hi, vec3(0.0));

    var transmittance = 1.0;
    var scatter = vec3f(0.0);

    var cached_xz = dda.cell.xz;
    var coverage = cloud_coverage(vec2f(cached_xz));

    loop {
        let cell_exit = min(min(dda.t_max.x, min(dda.t_max.y, dda.t_max.z)), t_exit);
        if any(dda.cell.xz != cached_xz) {
            cached_xz = dda.cell.xz;
            coverage = cloud_coverage(vec2f(cached_xz));
        }

        let h = cell_h(dda.cell.y);
        if coverage > cloud_threshold(h) {
            let seg = cell_exit - dda.t;

            let od = sun_od(dda.cell, coverage);
            let sky_color = vec3<f32>(0.75, 1.0, 1.0) * 0.7;
            let sun_color = vec3<f32>(1.0, 0.95, 0.85);

            let cos_t = dot(ray.direction, normalize(SUN_DIR));

            var sun_light = 0.0;
            var contribution = 1.0;
            var extinction = 1.0;
            var g = 0.8;
            for(var i = 0; i < 4; i++) {
                let phase = mix(
                        henyey_greenstein_phase(cos_t, g),
                        henyey_greenstein_phase(cos_t, g - 0.5),
                        0.4,
                    );
                sun_light += contribution * phase * exp(-od * extinction);
                contribution *= 0.5;
                extinction *= 0.5;
                g *= 0.5;
            }

            let total_light = sun_color * sun_light + sky_color;
            let fade = 1.0 - smoothstep(CLOUD_FADE_START, CLOUD_VIEW_DISTANCE, dda.t);
            let step_t = exp(-CLOUD_SIGMA * fade * seg);

            scatter += transmittance * total_light * (1.0 - step_t);
            transmittance *= step_t;

            if transmittance < 0.01 {
                transmittance = 0.0;
                break;
            }
        }

        if cell_exit >= t_exit {
            break;
        }

        dda = dda_step(dda, ray, t_delta);
    }

    return vec4f(scatter, transmittance);
}

fn march_volumes(ray: Ray, max_t: f32, background_color: vec3f) -> vec3f {
    var light = vec3(0.0);
    let scatter_transmittance = march_clouds(ray, max_t);
    return background_color * scatter_transmittance.w + scatter_transmittance.rgb;
}
