import package::types::{HitInfo, PointLight, Ray};
import package::constants::{
    BRICK_SIZE,
    CHUNK_SIZE,
    EPSILON,
    INFINITY,
    PI,
    sun_dir,
    WORLD_SIZE,
    WORLD_VOXELS,
    sky_color,
    sun_color
};
import package::bindings::{brick_pool, camera, chunks, clouds, lighting, lights, voxel_data};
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
const CLOUD_SIGMA: f32 = 0.07;
const CLOUD_BOTTOM_CELL: i32 = i32(CLOUD_BOTTOM / CLOUD_CELL);
const CLOUD_LAYERS: i32 = 20;
const CLOUD_FADE_START: f32 = CLOUD_VIEW_DISTANCE * 0.6;

fn column_top_y(xz: vec2f) -> f32 {
    let c = vec2i(floor(xz / CLOUD_CELL)) & vec2i(4096 - 1);
    let top = i32(textureLoad(clouds, vec2u(c), 0).r);
    if top == 255 {
        return -INFINITY;
    }
    return CLOUD_BOTTOM + f32(top + 1) * CLOUD_CELL;
}

fn sun_od(p: vec3f) -> f32 {
    var depth = max(column_top_y(p.xz) - p.y, 0.0);

    let dir_xz = sun_dir().xz / max(sun_dir().y, 0.15);
    for(var i = 1; i <= 3; i++) {
        let d = f32(i) * CLOUD_CELL;
        let q = p.xz + dir_xz * d;
        let sun_ray_y = p.y + d;
        depth = max(depth, column_top_y(q) - sun_ray_y);
    }

    return depth / max(sun_dir().y, 0.15) * CLOUD_SIGMA;
}

fn henyey_greenstein_phase(in_cos: f32, in_g: f32) -> f32 {
    let num = 1.0 - in_g * in_g;
    let denom = 1.0 + in_g * in_g - 2.0 * in_g * in_cos;
    let rsqrt_denom = inverseSqrt(denom);
    return num * rsqrt_denom * rsqrt_denom * rsqrt_denom / (4.0 * PI);
}

fn dual_lobe_phase(cos_t: f32, g: f32) -> f32 {
    return mix(henyey_greenstein_phase(cos_t, g), henyey_greenstein_phase(cos_t, g - 0.2), 0.4);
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

    let cos_t = dot(ray.direction, sun_dir());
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

            let mid = ray.origin + ray.direction * (dda.t + cell_exit) * 0.5;
            let od = sun_od(mid);
            let e1 = exp(-od * 0.125);
            let es = vec4f(pow(e1, 8), pow(e1, 4), pow(e1, 2), e1);
            let sun_light = dot(phases, es) * 2.0;

            let h = saturate(f32(layer) / f32(max(top_layer, 1)));
            let cloud_ambient = mix(sky_color() * 0.8, sky_color() * 1.6, h) * 1.75;
            let total_light = sun_color() * sun_light + cloud_ambient;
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
