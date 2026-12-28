import package::constants::{INFINITY, MAX_GEOMETRY_DEPTH, SKY_DEPTH};
import package::bindings::{camera, motion_vectors, output};
import package::ray::{aspect, base_uv, camera_ray, jittered_uv, project_local};
import package::trace::trace_ray;
import package::pbr::{sky, voxel_color};
import package::volume::march_volumes;
import package::types::LodParams;
import lygia::generative::random::random2;

@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3u) {
    let size = textureDimensions(output);
    if any(id.xy >= size) {
        return;
    }

    let uv = jittered_uv(vec2f(id.xy), size);
    let base_uv = base_uv(vec2f(id.xy), size);
    let aspect = aspect(size);
    let ray = camera_ray(uv, aspect);

    let lod_params = LodParams(
            2.0 * tan(radians(camera.fov) * 0.5) / f32(size.y),
            0.0,
            0.2,
            random2(vec2f(id.xy) + camera.jitter),
            0u,
        );
    let info = trace_ray(ray, lod_params);

    var color: vec4f;
    var mv = vec2f(10.0);
    var local: vec3f;

    let prev_rot = mat3x3f(
            camera.prev_transform.rotation[0].xyz,
            camera.prev_transform.rotation[1].xyz,
            camera.prev_transform.rotation[2].xyz,
        );

    if info.t != INFINITY {
        color = voxel_color(info, lod_params);
        local = transpose(prev_rot) * (info.hit_point - camera.prev_transform.position.xyz);
    } else {
        color = sky(ray);
        local = transpose(prev_rot) * camera_ray(base_uv * 2.0 - 1.0, aspect).direction;
    }

    color = vec4f(march_volumes(ray, info.t, color.rgb), 1.0);
    if local.z < 0.0 {
        let f_prev = 1.0 / tan(radians(camera.prev_fov) / 2.0);
        let jittered_uv01 = uv * 0.5 + 0.5;
        let current_uv = select(base_uv, jittered_uv01, info.t != INFINITY);
        mv = current_uv - project_local(local, f_prev, aspect);
    }

    var prev_depth = SKY_DEPTH;
    var cur_depth = SKY_DEPTH;
    if info.t != INFINITY {
        let cur_rot = mat3x3f(
                camera.transform.rotation[0].xyz,
                camera.transform.rotation[1].xyz,
                camera.transform.rotation[2].xyz,
            );
        let cur_local = transpose(cur_rot) * (info.hit_point - camera.transform.position.xyz);
        prev_depth = min(-local.z, MAX_GEOMETRY_DEPTH);
        cur_depth = min(-cur_local.z, MAX_GEOMETRY_DEPTH);
    }

    textureStore(output, vec2i(id.xy), color);
    textureStore(motion_vectors, vec2i(id.xy), vec4(mv, prev_depth, cur_depth));
}
