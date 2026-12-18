import package::constants::INFINITY;
import package::bindings::output;
import package::ray::camera_ray;
import package::trace::trace_ray;
import package::pbr::{sky, voxel_color};
import package::volume::march_volumes;

@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let size = textureDimensions(output);

    if id.x >= size.x || id.y >= size.y {
        return;
    }

    let ray = camera_ray(vec2<f32>(id.xy), size);
    let info = trace_ray(ray);

    var color: vec4<f32>;
    if info.t != INFINITY {
        color = voxel_color(info);
    } else {
        color = sky(ray);
    }
    color = vec4f(march_volumes(ray, info.t, color.rgb), 1.0);
    textureStore(output, vec2<i32>(id.xy), color);
}
