import package::types::{HitInfo, Ray};
import package::constants::{EPSILON, INFINITY};
import package::bindings::camera;

fn create_ray(origin: vec3f, direction: vec3f) -> Ray {
    let step = vec3i(sign(direction));
    let inv_dir = select(vec3f(INFINITY), 1 / direction, step != vec3i(0));
    return Ray(origin, direction, inv_dir, step);
}

fn base_uv(pixel: vec2f, size: vec2u) -> vec2f {
    return (pixel + 0.5) / vec2f(size);
}

fn jittered_uv(pixel: vec2f, size: vec2u) -> vec2f {
    let jitter = camera.jitter;
    let uv = (pixel + 0.5 + jitter) / vec2f(size);
    return uv * 2.0 - 1.0;
}

fn aspect(size: vec2u) -> f32 {
    return f32(size.x) / f32(size.y);
}

fn camera_ray(uv: vec2f, aspect: f32) -> Ray {
    let focal_length = 1 / tan(radians(camera.fov) / 2);
    let direction = vec3f(uv.x * aspect, -uv.y, -focal_length);
    let rotation = mat3x3f(
            camera.transform.rotation[0].xyz,
            camera.transform.rotation[1].xyz,
            camera.transform.rotation[2].xyz,
        );

    return create_ray(camera.transform.position.xyz, normalize(rotation * direction));
}

fn project_local(local: vec3f, f: f32, aspect: f32) -> vec2f {
    let t = f / -local.z;
    let c = vec2f(local.x * t / aspect, -local.y * t);
    return (c + 1.0) * 0.5;
}

fn ray_aabb(box_min: vec3f, box_max: vec3f, ray: Ray) -> HitInfo {
    let dir_sign = select(vec3f(1.0), vec3f(-1.0), ray.direction < vec3f(0.0));
    let safe_dir = select(dir_sign * EPSILON, ray.direction, abs(ray.direction) > vec3f(EPSILON));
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
        return HitInfo(vec3f(0), vec3f(0), t, false, vec3i(0), 0, 0);
    }

    let hit_point = ray.origin + ray.direction * t;
    let center = (box_min + box_max) * 0.5;
    let half_size = (box_max - box_min) * 0.5;
    let local = (hit_point - center) / half_size;
    let abs_local = abs(local);
    var outward_normal = vec3f(sign(local.x), 0.0, 0.0);
    if abs_local.y > abs_local.x && abs_local.y > abs_local.z {
        outward_normal = vec3f(0.0, sign(local.y), 0.0);
    } else if abs_local.z > abs_local.x && abs_local.z > abs_local.y {
        outward_normal = vec3f(0.0, 0.0, sign(local.z));
    }
    let front_face = dot(ray.direction, outward_normal) < 0;
    var normal = outward_normal;
    if !front_face {
        normal = -outward_normal;
    }

    return HitInfo(hit_point, normal, t, front_face, vec3i(0), 0, 0);
}
