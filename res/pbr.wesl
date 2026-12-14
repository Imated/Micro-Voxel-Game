import package::types::{Ray, HitInfo};
import package::constants::{INFINITY, EPSILON, PI, SUN_DIR};
import package::bindings::{atlas, camera, voxel_data};
import package::ray::create_ray;
import package::trace::trace_ray;
import package::brdf::{D, G, F};
import package::ao::compute_ao;

fn shadow_color(p: vec3<f32>, n: vec3<f32>, l: vec3<f32>) -> f32 {
    let hit = trace_ray(create_ray(p + n * 0.01, l));
    return select(0.0, 1.0, hit.t == INFINITY);
}

fn voxel_color(info: HitInfo) -> vec4<f32> {
    let voxel_type = (voxel_data[info.voxel_index / 4u] >> ((info.voxel_index % 4u) * 8u)) & 0xFFu;

    let n = info.hit_normal;
    var plane: vec2<i32>;
    if abs(n.x) > 0.5 {
        plane = vec2<i32>(info.voxel.z, 15 - info.voxel.y % 16);
    } else if abs(n.y) > 0.5 {
        plane = info.voxel.xz;
    } else {
        plane = vec2<i32>(info.voxel.x, 15 - info.voxel.y % 16);
    }

    const TILE: u32 = 16;
    let tiles_per_row = textureDimensions(atlas).x / TILE;
    let tile = vec2<u32>(voxel_type % tiles_per_row, voxel_type / tiles_per_row) * TILE;

    let texel = tile + vec2<u32>(plane) % TILE;
    let albedo = textureLoad(atlas, texel, 0).rgb;

    let roughness = 0.85;
    let F0 = vec3<f32>(0.04);

    let light_color = vec3<f32>(1.0, 0.95, 0.85) * 2.5;
    let sky_color = vec3<f32>(0.75, 1.0, 1.0) * 0.7;
    let ground_color = vec3<f32>(0.25, 0.22, 0.18) * 0.4;

    let N = normalize(info.hit_normal);
    let L = normalize(SUN_DIR);
    let V = normalize(camera.position.xyz - info.hit_point);
    let H = normalize(V + L);
    let N_dot_L = dot(L, N);

    const AO_DIRECT: f32 = 1.0;
    let ao = compute_ao(info);
    let sky_weight = 0.5 + 0.5 * N.y;
    let ambient = albedo * mix(ground_color, sky_color, sky_weight) * ao;

    if N_dot_L <= 0.0 {
        return vec4<f32>(ambient, 1.0);
    }

    let alpha = roughness * roughness;

    let Ks = F(F0, V, H);
    let Kd = vec3<f32>(1.0) - Ks;
    let lambert = albedo / PI;

    let cook_torrance_numerator = D(alpha, N, H) * G(alpha, N, V, L) * Ks;
    let cook_torrance_denominator = max(4.0 * max(dot(V, N), 0.0) * N_dot_L, EPSILON);
    let cook_torrance = cook_torrance_numerator / cook_torrance_denominator;

    let BRDF = Kd * lambert + cook_torrance;
    let shadow = shadow_color(info.hit_point, N, L);
    let outgoing_light = BRDF * light_color * N_dot_L * shadow * mix(1.0, ao, AO_DIRECT);
    return vec4<f32>(outgoing_light + ambient, 1.0);
}

fn sky(ray: Ray) -> vec4<f32> {
    let t = 0.5 * (normalize(ray.direction).y + 1.0);
    return mix(vec4<f32>(1), vec4<f32>(0.5, 0.7, 1.0, 1.0), t);
}
