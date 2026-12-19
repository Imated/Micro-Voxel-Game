import package::types::{HitInfo, PointLight, Ray};
import package::constants::{
    BRICK_SIZE,
    CHUNK_SIZE,
    EPSILON,
    INFINITY,
    PI,
    SKY_COLOR,
    SUN_COLOR,
    SUN_DIR,
    WORLD_SIZE,
    WORLD_VOXELS
};
import package::bindings::{brick_pool, camera, chunks, clouds, lights, voxel_data};
import package::ray::{create_ray, ray_aabb};
import package::trace::{dda_begin, dda_step, trace_ray};
import package::ao::compute_ao;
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

fn sun_od(cell: vec3<i32>, top: i32) -> f32 {
    let layer = cell.y - CLOUD_BOTTOM_CELL;
    let depth_cells = f32(top - layer) + 0.5;
    let path = depth_cells * CLOUD_CELL / max(SUN_DIR.y, 0.15);
    return path * CLOUD_SIGMA;
}

fn henyey_greenstein_phase(in_cos: f32, in_g: f32) -> f32 {
    let num = 1.0 - in_g * in_g;
    let denom = 1.0 + in_g * in_g - 2.0 * in_g * in_cos;
    let rsqrt_denom = inverseSqrt(denom);
    return num * rsqrt_denom * rsqrt_denom * rsqrt_denom;
}

fn dual_lobe_phase(cos_t: f32, g: f32) -> f32 {
    return mix(henyey_greenstein_phase(cos_t, g), henyey_greenstein_phase(cos_t, g - 0.5), 0.4);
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
    var top_layer = i32(textureLoad(clouds, vec2u(cached_xz & vec2i(4096 - 1)), 0).r);

    let cos_t = dot(ray.direction, SUN_DIR);
    let phases = vec4f(
            dual_lobe_phase(cos_t, 0.8),
            dual_lobe_phase(cos_t, 0.4) * 0.5,
            dual_lobe_phase(cos_t, 0.2) * 0.25,
            dual_lobe_phase(cos_t, 0.1) * 0.125,
        );
    loop {
        let cell_exit = min(min(dda.t_max.x, min(dda.t_max.y, dda.t_max.z)), t_exit);
        if any(dda.cell.xz != cached_xz) {
            cached_xz = dda.cell.xz;
            top_layer = i32(textureLoad(clouds, vec2u(cached_xz & vec2i(4096 - 1)), 0).r);
        }

        let layer = dda.cell.y - CLOUD_BOTTOM_CELL;
        if top_layer != 255 && layer <= top_layer {
            let seg = cell_exit - dda.t;

            let od = sun_od(dda.cell, top_layer);
            let e1 = exp(-od * 0.125);
            let es = vec4f(pow(e1, 8), pow(e1, 4), pow(e1, 2), e1);
            let sun_light = dot(phases, es);

            let total_light = SUN_COLOR * sun_light + SKY_COLOR;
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
    let scatter_transmittance = march_clouds(ray, max_t);
    return background_color * scatter_transmittance.w + scatter_transmittance.rgb;
}
