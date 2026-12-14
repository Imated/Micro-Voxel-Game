import package::types::{Ray, HitInfo};
import package::constants::{INFINITY, EPSILON};
import package::bindings::camera;

fn create_ray(origin: vec3<f32>, direction: vec3<f32>) -> Ray {
    let step = vec3<i32>(sign(direction));
    let inv_dir = select(vec3<f32>(INFINITY), 1 / direction, step != vec3<i32>(0));
    return Ray(origin, direction, inv_dir, step);
}

fn camera_ray(pixel: vec2<f32>, size: vec2<u32>) -> Ray {
    let uv_centered = (pixel / vec2<f32>(size)) * 2.0 - 1.0;
    let aspect = f32(size.x) / f32(size.y);

    const fov = 67.0;
    const focal_length = 1 / tan(radians(fov) / 2);
    let direction = vec3<f32>(uv_centered.x * aspect, -uv_centered.y, -focal_length);
    let rotation = mat3x3<f32>(camera.rotation[0].xyz, camera.rotation[1].xyz, camera.rotation[2].xyz);

    return create_ray(camera.position.xyz, normalize(rotation * direction));
}

fn ray_aabb(box_min: vec3<f32>, box_max: vec3<f32>, ray: Ray) -> HitInfo {
    let dir_sign = select(vec3<f32>(1.0), vec3<f32>(-1.0), ray.direction < vec3<f32>(0.0));
    let safe_dir = select(dir_sign * EPSILON, ray.direction, abs(ray.direction) > vec3<f32>(EPSILON));
    let inv_dir = 1.0 / safe_dir;
    let t_min = (box_min - ray.origin) * inv_dir;
    let t_max = (box_max - ray.origin) * inv_dir;
    let t1 = min(t_min, t_max);
    let t2 = max(t_min, t_max);
    let t_near = max(max(t1.x, t1.y), t1.z);
    let t_far = min(min(t2.x, t2.y), t2.z);
    var t = INFINITY;
    if t_near <= t_far && t_far > 0.0 {
        if t_near > 0.0 {
            t = t_near;
        } else {
            t = t_far;
        }
    }

    // hit info stuff
    if t == INFINITY {
        return HitInfo(vec3<f32>(0), vec3<f32>(0), t, false, vec3<i32>(0), 0);
    }

    let hit_point = ray.origin + ray.direction * t;
    let center = (box_min + box_max) * 0.5;
    let half_size = (box_max - box_min) * 0.5;
    let local = (hit_point - center) / half_size;
    let abs_local = abs(local);
    var outward_normal = vec3<f32>(sign(local.x), 0.0, 0.0);
    if abs_local.y > abs_local.x && abs_local.y > abs_local.z {
        outward_normal = vec3<f32>(0.0, sign(local.y), 0.0);
    } else if abs_local.z > abs_local.x && abs_local.z > abs_local.y {
        outward_normal = vec3<f32>(0.0, 0.0, sign(local.z));
    }
    let front_face = dot(ray.direction, outward_normal) < 0;
    var normal = outward_normal;
    if !front_face {
        normal = -outward_normal;
    }

    return HitInfo(hit_point, normal, t, front_face, vec3<i32>(0), 0);
}
