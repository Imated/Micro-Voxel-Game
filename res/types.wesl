struct Dda {
    cell: vec3<i32>,
    t_max: vec3<f32>,
    t: f32,
    normal: vec3<f32>,
}

struct Ray {
    origin: vec3<f32>,
    direction: vec3<f32>,
    inv_dir: vec3<f32>,
    step: vec3<i32>,
}

struct HitInfo {
    hit_point: vec3<f32>,
    hit_normal: vec3<f32>,
    t: f32,
    front_face: bool,
    voxel: vec3<i32>,
    voxel_index: u32,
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

struct PointLight {
    position: vec3<f32>,
    radius: f32,
    color: vec3<f32>,
    intensity: f32,
}
