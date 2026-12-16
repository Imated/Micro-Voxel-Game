import package::types::{HitInfo, PointLight, Ray};
import package::constants::{EPSILON, INFINITY, PI, SUN_DIR, WORLD_VOXELS};
import package::bindings::{camera, lights, voxel_data};
import package::ray::create_ray;
import package::trace::{trace_ray, trace_shadow_ray};
import package::brdf::{D, F, G};
import package::ao::compute_ao;
import package::helpers::{hash33, hsv_to_rgb, rgb_to_hsv};
import package::world::grid_offset;
import lygia::color::space::{
    lab2lch::lab2lch,
    lch2lab::lch2lab,
    oklab2rgb::oklab2rgb,
    srgb2oklab::srgb2oklab
};

fn shadow_color(p: vec3<f32>, n: vec3<f32>, l: vec3<f32>, dist_to_light: f32) -> f32 {
    let ray = create_ray(p + n * 0.01, l);
    let offset = grid_offset();
    let inside = all(ray.origin >= -offset) && all(ray.origin < vec3<f32>(WORLD_VOXELS) - offset);
    var hit = trace_ray(ray);
    return select(0.0, 1.0, hit.t >= dist_to_light - 0.01);
    //return select(0.0, 1.0, hit);
}

fn voxel_color(info: HitInfo) -> vec4<f32> {
    let voxel_type = (voxel_data[info.voxel_index / 4u] >> ((info.voxel_index % 4u) * 8u)) & 0xFFu;

    var albedo = vec3<f32>(106.0, 136.0, 91.0) / 255.0;
    let noise = hash33(vec3<f32>(info.voxel) - grid_offset()) * 2.0 - 1.0;
    var lch = lab2lch(srgb2oklab(albedo));

    let lightness_strength = 0.03;
    let chroma_strength = 0.15;
    let hue_strength_degrees = 4.5;

    lch.x = clamp(lch.x + noise.z * lightness_strength, 0.0, 1.0);
    lch.y = max(lch.y * (1.0 + noise.y * chroma_strength), 0.0);
    lch.z += noise.x * hue_strength_degrees;

    albedo = max(oklab2rgb(lch2lab(lch)), vec3(0.0));

    let roughness = 0.85;
    let F0 = vec3<f32>(0.04);

    let N = normalize(info.hit_normal);
    let V = normalize(camera.position.xyz - info.hit_point);

    let sky_color = vec3<f32>(0.75, 1.0, 1.0) * 0.7;
    let ground_color = vec3<f32>(0.25, 0.22, 0.18) * 0.4;
    let sky_weight = 0.5 + 0.5 * N.y;
    let world_ambient = mix(ground_color, sky_color, sky_weight);

    let sun_color = vec3<f32>(1.0, 0.95, 0.85) * 2.5;
    let sun_dir = normalize(SUN_DIR);
    var outgoing_light = shade(info, N, V, sun_dir, sun_color, albedo, roughness, F0, INFINITY);
    for(var i = 0u; i < arrayLength(&lights); i++) {
        let light = lights[i];
        let Lvec = light.position - info.hit_point;
        let dist = length(Lvec);
        if dist > light.radius {
            continue;
        }

        let atten = pow(saturate(1 - pow(dist / light.radius, 4)), 2) / (dist * dist + 1);
        let radiance = light.color * light.intensity * atten;
        outgoing_light += shade(info, N, V, Lvec / dist, radiance, albedo, roughness, F0, dist);
    }

    let ao = compute_ao(info);
    let ambient = albedo * world_ambient * ao;
    return vec4<f32>(outgoing_light * ao + ambient, 0.0);
}

fn shade(
    info: HitInfo,
    N: vec3<f32>,
    V: vec3<f32>,
    L: vec3<f32>,
    radiance: vec3<f32>,
    albedo: vec3<f32>,
    roughness: f32,
    F0: vec3<f32>,
    distance: f32,
) -> vec3<f32> {
    let H = normalize(V + L);
    let N_dot_L = dot(L, N);
    if N_dot_L <= 0.0 {
        return vec3(0.0);
    }

    let alpha = roughness * roughness;

    let Ks = F(F0, V, H);
    let Kd = vec3<f32>(1.0) - Ks;
    let lambert = albedo / PI;

    let cook_torrance_numerator = D(alpha, N, H) * G(alpha, N, V, L) * Ks;
    let cook_torrance_denominator = max(4.0 * max(dot(V, N), 0.0) * N_dot_L, EPSILON);
    let cook_torrance = cook_torrance_numerator / cook_torrance_denominator;

    let BRDF = Kd * lambert + cook_torrance;
    let shadow = shadow_color(info.hit_point, N, L, distance);
    return BRDF * radiance * N_dot_L * shadow;
}

fn sky(ray: Ray) -> vec4<f32> {
    let t = 0.5 * (normalize(ray.direction).y + 1.0);
    return mix(vec4<f32>(1), vec4<f32>(0.5, 0.7, 1.0, 1.0), t);
}
