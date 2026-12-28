import package::types::{HitInfo, LodParams, PointLight, Ray};
import package::constants::{EPSILON, INFINITY, PI, WORLD_VOXELS, sun_color, sun_dir};
import package::bindings::{camera, lights, voxel_data};
import package::ray::create_ray;
import package::trace::{trace_ray};
import package::ao::compute_ao;
import package::world::{grid_offset, world_ambient};
import lygia::color::space::{
    lab2lch::lab2lch,
    lch2lab::lch2lab,
    oklab2rgb::oklab2rgb,
    srgb2oklab::srgb2oklab
};
import lygia::lighting::specular::cookTorrance::specularCookTorrance;
import lygia::generative::random::random33;
import lygia::lighting::fresnel::fresnel;

fn shadow_color(
    p: vec3<f32>,
    n: vec3<f32>,
    l: vec3<f32>,
    dist_to_light: f32,
    info: HitInfo,
    lod_params: LodParams,
) -> f32 {
    let ray = create_ray(p + n * 0.01, l);
    let offset = grid_offset();
    let inside = all(ray.origin >= -offset) && all(ray.origin < vec3<f32>(WORLD_VOXELS) - offset);
    var hit = trace_ray(ray, LodParams(0.0, info.t, lod_params.bias, lod_params.noise, info.lod));
    return select(0.0, 1.0, hit.t >= dist_to_light - 0.01);
}

fn voxel_color(info: HitInfo, lod_params: LodParams) -> vec4<f32> {
    let voxel_type = (voxel_data[info.voxel_index / 4u] >> ((info.voxel_index % 4u) * 8u)) & 0xFFu;

    let roughness = 0.85;
    let F0 = vec3<f32>(0.04);

    let N = normalize(info.hit_normal);
    let V = normalize(camera.transform.position.xyz - info.hit_point);

    var albedo = vec3<f32>(106.0, 136.0, 91.0) / 255.0;
    let noise = random33(vec3<f32>(info.voxel) - grid_offset()) * 2.0 - 1.0;
    var lch = lab2lch(srgb2oklab(albedo));

    let lightness_strength = 0.04;
    let chroma_strength = 0.15;
    let hue_strength_degrees = 4.5;

    lch.x = clamp(lch.x + noise.z * lightness_strength, 0.0, 1.0);
    lch.y = max(lch.y * (1.0 + noise.y * chroma_strength), 0.0);
    lch.z += noise.x * hue_strength_degrees;

    albedo = max(oklab2rgb(lch2lab(lch)), vec3(0.0));

    var outgoing_light = shade(
            info,
            N,
            V,
            sun_dir(),
            sun_color(),
            albedo,
            roughness,
            F0,
            INFINITY,
            lod_params,
        );
    for(var i = 0u; i < arrayLength(&lights); i++) {
        let light = lights[i];
        let Lvec = light.position - info.hit_point;
        let dist = length(Lvec);
        if dist > light.radius {
            continue;
        }

        let atten = pow(saturate(1 - pow(dist / light.radius, 4)), 2) / (dist * dist + 1);
        let radiance = light.color * light.intensity * atten;
        outgoing_light += shade(
                info,
                N,
                V,
                Lvec / dist,
                radiance,
                albedo,
                roughness,
                F0,
                dist,
                lod_params,
            );
    }

    let ao = compute_ao(info);
    let ambient = albedo * world_ambient(N) * ao;
    return vec4<f32>(outgoing_light * pow(ao, 1.5) + ambient, 0.0);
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
    lod_params: LodParams,
) -> vec3<f32> {
    let H = normalize(V + L);
    let NoL = dot(L, N);
    if NoL <= 0.0 {
        return vec3(0.0);
    }
    let NoV = max(dot(N, V), EPSILON);
    let NoH = saturate(dot(N, H));
    let LoH = saturate(dot(L, H));

    let alpha = roughness * roughness;

    let specular = specularCookTorrance(L, N, H, NoV, NoL, NoH, alpha, F0);
    let Kd = vec3f(1.0) - fresnel(F0, LoH);
    let diffuse = Kd * albedo / PI;

    let shadow = shadow_color(info.hit_point, N, L, distance, info, lod_params);
    return (diffuse + specular) * radiance * NoL * shadow;
}

fn sky(ray: Ray) -> vec4<f32> {
    let y = saturate(normalize(ray.direction).y);
    let t = pow(y, 0.5);
    let horizon = vec3f(0.8, 0.87, 1.0) * 1.6;
    let zenith = vec3f(0.3, 0.5, 1.0) * 1.4;
    return vec4f(mix(horizon, zenith, t), 1.0);
}
