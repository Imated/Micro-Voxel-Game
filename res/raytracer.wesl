enable wgpu_ray_query;

var<private> a: u32;
var<private> b: u32;
var<private> c: u32;
var<private> d: u32;

// https://indico.cern.ch/event/93877/contributions/2118070/attachments/1104200/1575343/acat3_revised_final.pdf
fn rand() -> f32 {
    let e = a - rotate(b, 27);
    a = b ^ rotate(c, 17);
    b = c + d;
    c = d + e;
    d = e + a;
    return f32(d) / 0xFFFFFFFF;
}

fn rand_init(seed: u32) {
    a = 0xF1EA5EED;
    b = seed;
    c = seed;
    d = seed;

    for (var i = 0; i < 4; i++) {
        rand();
    }
}

fn rotate(x: u32, k: u32) -> u32 {
    return ((x << k) | (x >> (32 - k)));
}

fn rand_unit_vector() -> vec3<f32> {
    loop {
        let v = vec3<f32>(rand() * 2 - 1, rand() * 2 - 1, rand() * 2 - 1);
        let len_sq = dot(v, v);
        if len_sq > EPSILON && len_sq <= 1.0 {
            return v / sqrt(len_sq);
        }
    }
    return vec3<f32>(1);
}

fn rand_on_hemisphere(normal: vec3<f32>) -> vec3<f32> {
    let u1 = rand();
    let u2 = rand();

    let r = sqrt(u1);
    let theta = 2.0 * 3.14159265 * u2;

    let x = r * cos(theta);
    let y = r * sin(theta);
    let z = sqrt(1.0 - u1);

    if abs(normal.x) > 0.5 {
        return vec3<f32>(sign(normal.x) * z, x, y);
    } else if abs(normal.y) > 0.5 {
        return vec3<f32>(x, sign(normal.y) * z, y);
    } else {
        return vec3<f32>(x, y, sign(normal.z) * z);
    }
}

struct Ray {
    origin: vec3<f32>,
    direction: vec3<f32>,
    inv_dir: vec3<f32>,
    step: vec3<i32>,
};

struct HitInfo {
    hit_point: vec3<f32>,
    hit_normal: vec3<f32>,
    t: f32,
    front_face: bool,
    voxel: vec3<i32>,
    voxel_index: u32,
}

struct BrickHit {
    t: f32,
    normal: vec3<f32>,
    voxel: vec3<i32>,
    voxel_index: u32,
    hit: bool,
}

struct Camera {
    position: vec4<f32>,
    rotation: mat4x4<f32>,
}

struct Chunk {
    brick_mask: array<u32, 16>, // CHUNK_SIZE^3 / 32
    nonempty: u32,
    _pad: array<u32, 3>,
    brick_indices: array<u32, 512>, // CHUNK_SIZE^3
}

struct WorldWindow {
    center: vec4<i32>,
}

struct Brick {
    //voxels: array<u32, 512>, allocate in separate buffer latore
    occupancy_mask: array<u32, 16>, // BRICK_SIZE^3 / 32
}

const INFINITY: f32 = 3.402823466e+38;
const WORLD_SIZE: vec3<i32> = vec3<i32>(64, 1, 64);
const CHUNK_SIZE: i32 = 8;
const BRICK_SIZE: i32 = 8;
const WORLD_VOXELS: vec3<i32> = WORLD_SIZE * CHUNK_SIZE * BRICK_SIZE;
const EPSILON: f32 = 0.000001;
const PI: f32 = 3.14159265;
const RAY_MASK_TERRAIN: u32 = 0x01;

// Debug views. DEBUG_NORMALS paints the surface normal of every hit; DEBUG_VALIDATE
// re-traces each ray without the acceleration structure and flags any disagreement.
const DEBUG_NORMALS: bool = false;
const DEBUG_VALIDATE: bool = false;

const SUN_DIR: vec3<f32> = vec3<f32>(0.3, 1.0, 0.5);
const SUN_ANGULAR_RADIUS: f32 = 0.0093;

@group(0) @binding(0)
var<storage, read> chunks: array<Chunk, 4096>; // 64 * 1 * 64
@group(0) @binding(1)
var<storage, read> brick_pool: array<Brick>;
@group(0) @binding(2)
var<uniform> window: WorldWindow;
@group(0) @binding(3)
var<storage, read> brick_entries: array<u32>;
@group(0) @binding(4)
var world_tlas: acceleration_structure;

@group(1) @binding(0)
var<uniform> camera: Camera;

@group(2) @binding(0)
var atlas: texture_2d<f32>;

@group(3) @binding(0)
var output: texture_storage_2d<rgba16float, write>;

fn flatten(coord: vec3<u32>, size: vec3<u32>) -> u32 {
    return coord.z * size.y * size.x + coord.y * size.x + coord.x;
}

fn grid_offset() -> vec3<f32> {
    return vec3<f32>((WORLD_SIZE / 2 - window.center.xyz) * CHUNK_SIZE * BRICK_SIZE);
}

fn chunk_slot(cell: vec3<i32>) -> u32 {
    let wrapped = ((cell + window.center.xyz) % WORLD_SIZE + WORLD_SIZE) % WORLD_SIZE;
    return flatten(vec3<u32>(wrapped), vec3<u32>(WORLD_SIZE));
}

fn chunk_loaded(slot: u32) -> bool {
    return chunks[slot].nonempty != 0;

}

fn create_ray(origin: vec3<f32>, direction: vec3<f32>) -> Ray {
    let step = vec3<i32>(sign(direction));
    let inv_dir = select(vec3<f32>(INFINITY), 1 / direction, step != vec3<i32>(0));
    return Ray(origin, direction, inv_dir, step);
}

fn D(alpha: f32, N: vec3<f32>, H: vec3<f32>) -> f32 {
    let numerator = alpha * alpha;
    let N_dot_H = max(dot(N, H), 0.0);
    let inner = N_dot_H * N_dot_H * (numerator - 1.0) + 1.0;
    let denominator = max(PI * inner * inner, EPSILON);
    return numerator / denominator;
}

fn G1(alpha: f32, N: vec3<f32>, X: vec3<f32>) -> f32 {
    let numerator = max(dot(N, X), 0.0);

    let k = alpha / 2.0;
    let denominator = max(numerator * (1.0 - k) + k, EPSILON);
    return numerator / denominator;
}

fn G(alpha: f32, N: vec3<f32>, V: vec3<f32>, L: vec3<f32>) -> f32 {
    return G1(alpha, N, V) * G1(alpha, N, L);
}

fn F(F0: vec3<f32>, V: vec3<f32>, H: vec3<f32>) -> vec3<f32> {
    let m = 1.0 - max(dot(V, H), 0.0);
    let m2 = m * m;
    return F0 + (vec3<f32>(1.0) - F0) * (m2 * m2 * m);
}

fn shadow_color(p: vec3<f32>, n: vec3<f32>, l: vec3<f32>) -> f32 {
    let hit = trace_ray(create_ray(p + n * 0.01, l));
    return select(0.0, 1.0, hit.t == INFINITY);
}

fn compute_ao(info: HitInfo) -> f32 {
    let n = info.hit_normal;
    let n_off = vec3<i32>(n);

    let local_frac = info.hit_point + grid_offset() - vec3<f32>(info.voxel);

    var da_pos: vec3<i32>;
    var db_pos: vec3<i32>;
    var fa: f32;
    var fb: f32;
    if abs(n.x) > 0.5 {
        da_pos = vec3<i32>(0, 1, 0); db_pos = vec3<i32>(0, 0, 1);
        fa = local_frac.y; fb = local_frac.z;
    } else if abs(n.y) > 0.5 {
        da_pos = vec3<i32>(1, 0, 0); db_pos = vec3<i32>(0, 0, 1);
        fa = local_frac.x; fb = local_frac.z;
    } else {
        da_pos = vec3<i32>(1, 0, 0); db_pos = vec3<i32>(0, 1, 0);
        fa = local_frac.x; fb = local_frac.y;
    }
    let da_neg = -da_pos;
    let db_neg = -db_pos;
    let base = info.voxel + n_off;

    let left1 = get_voxel(base + da_neg);
    let right1 = get_voxel(base + da_pos);
    let left2 = get_voxel(base + db_neg);
    let right2 = get_voxel(base + db_pos);
    let diag1 = get_voxel(base + da_neg + db_neg);
    let diag2 = get_voxel(base + da_pos + db_neg);
    let diag3 = get_voxel(base + da_neg + db_pos);
    let diag4 = get_voxel(base + da_pos + db_pos);

    let ao00 = ao_corner(left1, left2, diag1);
    let ao10 = ao_corner(right1, left2, diag2);
    let ao01 = ao_corner(left1, right2, diag3);
    let ao11 = ao_corner(right1, right2, diag4);

    let fa_c = clamp(fa, 0.0, 1.0);
    let fb_c = clamp(fb, 0.0, 1.0);
    let ao_x0 = mix(ao00, ao10, fa_c);
    let ao_x1 = mix(ao01, ao11, fa_c);
    return mix(ao_x0, ao_x1, fb_c);
}

fn get_voxel(up: vec3<i32>) -> bool {
    if any(up < vec3<i32>(0)) || any(up >= WORLD_VOXELS) {
        return false;
    }

    let chunk_index = chunk_slot(vec3<i32>(vec3<u32>(up) >> vec3<u32>(6)));
    if !chunk_loaded(chunk_index) {
        return false;
    }

    let brick_cell = (vec3<u32>(up) >> vec3<u32>(3)) & vec3<u32>(u32(CHUNK_SIZE - 1));
    let brick_slot = flatten(brick_cell, vec3<u32>(u32(CHUNK_SIZE)));
    if ((chunks[chunk_index].brick_mask[brick_slot >> 5u] >> (brick_slot & 31u)) & 1u) == 0u {
        return false;
    }

    let brick_index = chunks[chunk_index].brick_indices[brick_slot];
    let bit = flatten(vec3<u32>(up) & vec3<u32>(u32(BRICK_SIZE - 1)), vec3<u32>(u32(BRICK_SIZE)));
    return ((brick_pool[brick_index].occupancy_mask[bit >> 5u] >> (bit & 31u)) & 1u) != 0u;
}

fn get_voxel_world(pos: vec3<f32>) -> bool {
    return get_voxel(vec3<i32>(floor(pos + grid_offset())));
}

fn ao_corner(s1: bool, s2: bool, cd: bool) -> f32 {
    // Full occlusion if both side voxels are solid (corner case).
    if (s1 && s2) { return 0.35; }
    let cnt = i32(s1) + i32(s2) + i32(cd);
    return 1.0 - f32(cnt) * 0.22;
}

fn voxel_color(info: HitInfo) -> vec4<f32> {
    //let voxel_type = get_voxel(info.voxel);
    let voxel_type = 1; // hardcode to 1 aka grass for now

    let n = info.hit_normal;
    var plane: vec2<i32>;
    if abs(n.x) > 0.5 {
        plane = vec2<i32>(info.voxel.z, 15 - info.voxel.y % 16);
    } else if abs(n.y) > 0.5 {
        plane = info.voxel.xz;
    } else {
        plane = vec2<i32>(info.voxel.x, 15 - info.voxel.y % 16);
    }

    const TILE: i32 = 16;
    let tiles_per_row = i32(textureDimensions(atlas).x) / TILE;
    let tile = vec2<i32>(voxel_type % tiles_per_row, voxel_type / tiles_per_row) * TILE;

    let texel = tile + plane % TILE;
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
    let outgoing_light = BRDF * light_color * N_dot_L * shadow * ao;
    return vec4<f32>(outgoing_light + ambient, 1.0);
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

@compute
@workgroup_size(16, 16)
fn main(@builtin(global_invocation_id)id: vec3<u32>) {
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

struct Dda {
    cell: vec3<i32>,
    t_max: vec3<f32>,
    t: f32,
    normal: vec3<f32>,
}

fn dda_begin(ray: Ray, t: f32, cell_size: f32, lo: vec3<i32>, hi: vec3<i32>, normal: vec3<f32>) -> Dda {
    let grid_pos = (ray.origin + ray.direction * t) / cell_size;
    let gp_floor = floor(grid_pos);
    let leaving = (grid_pos == gp_floor) & (ray.step < vec3<i32>(0));
    let cell = clamp(vec3<i32>(gp_floor) - vec3<i32>(leaving), lo, hi - vec3<i32>(1));
    let cb = select(vec3<f32>(cell), vec3<f32>(cell) + 1, ray.direction > vec3<f32>(0));
    let t_max = select(vec3<f32>(INFINITY), t + (cb - grid_pos) * ray.inv_dir * cell_size, ray.step != vec3<i32>(0));
    return Dda(cell, t_max, t, normal);
}

fn dda_step(dda: Dda, ray: Ray, t_delta: vec3<f32>) -> Dda {
    let t = min(dda.t_max.x, min(dda.t_max.y, dda.t_max.z));
    let x = dda.t_max.x <= t;
    let y = !x && dda.t_max.y <= t;
    let crossed = vec3<bool>(x, y, !x && !y);
    return Dda(
        dda.cell + vec3<i32>(crossed) * ray.step,
        select(dda.t_max, dda.t_max + t_delta, crossed),
        min(dda.t_max.x, min(dda.t_max.y, dda.t_max.z)),
        -vec3<f32>(crossed) * vec3<f32>(ray.step),
    );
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

fn trace_brick(grid_ray: Ray, voxel_lo: vec3<i32>, pool_index: u32, t_limit: f32) -> BrickHit {
    var res = BrickHit(INFINITY, vec3<f32>(0.0), vec3<i32>(0), 0u, false);

    let lo = vec3<f32>(voxel_lo);
    let ta = (lo - grid_ray.origin) * grid_ray.inv_dir;
    let tb = (lo + f32(BRICK_SIZE) - grid_ray.origin) * grid_ray.inv_dir;
    let t1 = min(ta, tb);
    let t2 = max(ta, tb);
    let t_near = max(max(t1.x, t1.y), t1.z);
    let t_far = min(min(t2.x, t2.y), t2.z);
    if t_near > t_far || t_far < 0.0 || t_near > t_limit {
        return res;
    }

    var axis = vec3<f32>(0.0, 0.0, 1.0);
    if t1.x >= t1.y && t1.x >= t1.z {
        axis = vec3<f32>(1.0, 0.0, 0.0);
    } else if t1.y >= t1.z {
        axis = vec3<f32>(0.0, 1.0, 0.0);
    }
    let normal = -axis * vec3<f32>(grid_ray.step);

    let voxel_hi = voxel_lo + vec3<i32>(BRICK_SIZE);
    var voxel = dda_begin(grid_ray, max(t_near, 0.0), 1.0, voxel_lo, voxel_hi, normal);
    loop {
        if voxel.t > t_limit {
            break;
        }
        let bit = flatten(vec3<u32>(voxel.cell & vec3<i32>(BRICK_SIZE - 1)), vec3<u32>(u32(BRICK_SIZE)));
        if ((brick_pool[pool_index].occupancy_mask[bit >> 5u] >> (bit & 31u)) & 1u) != 0u {
            return BrickHit(voxel.t, voxel.normal, voxel.cell, pool_index * 512u + bit, true);
        }
        voxel = dda_step(voxel, grid_ray, abs(grid_ray.inv_dir));
        if any(voxel.cell < voxel_lo) || any(voxel.cell >= voxel_hi) {
            break;
        }
    }
    return res;
}

fn trace_ray(ray: Ray) -> HitInfo {
    let miss = HitInfo(vec3<f32>(0.0), vec3<f32>(0.0), INFINITY, false, vec3<i32>(0), 0);
    let offset = grid_offset();
    let grid_ray = Ray(ray.origin + offset, ray.direction, ray.inv_dir, ray.step);

    var rq: ray_query;
    rayQueryInitialize(&rq, world_tlas, RayDesc(0u, RAY_MASK_TERRAIN, 0.0, INFINITY, ray.origin, ray.direction));

    var best = BrickHit(INFINITY, vec3<f32>(0.0), vec3<i32>(0), 0u, false);
    while rayQueryProceed(&rq) {
        let cand = rayQueryGetCandidateIntersection(&rq);
        if cand.kind != RAY_QUERY_INTERSECTION_AABB {
            continue;
        }

        let e = brick_entries[cand.instance_custom_data * 512u + cand.primitive_index];
        let pool_index = e & 0x7FFFFFu;
        let local_brick = (vec3<u32>(e) >> vec3<u32>(23u, 26u, 29u)) & vec3<u32>(7u);

        let chunk_min = cand.object_to_world[3];
        let voxel_lo = vec3<i32>(round(chunk_min + offset)) + vec3<i32>(local_brick) * BRICK_SIZE;

        let h = trace_brick(grid_ray, voxel_lo, pool_index, best.t);
        if h.hit {
            best = h;
            let hit_t = h.t;
            rayQueryGenerateIntersection(&rq, hit_t);
        }
    }

    if !best.hit {
        return miss;
    }
    return HitInfo(ray.origin + ray.direction * best.t, best.normal, best.t, true, best.voxel, best.voxel_index);
}

fn sky(ray: Ray) -> vec4<f32> {
    let t = 0.5 * (normalize(ray.direction).y + 1.0);
    return mix(vec4<f32>(1), vec4<f32>(0.5, 0.7, 1.0, 1.0), t);
}
