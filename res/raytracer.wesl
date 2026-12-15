import package::constants::INFINITY;
import package::bindings::output;
import package::ray::camera_ray;
import package::trace::trace_ray;
import package::pbr::{sky, voxel_color};

@compute @workgroup_size(16, 16)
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
    textureStore(output, vec2<i32>(id.xy), color);
}
