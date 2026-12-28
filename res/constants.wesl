import package::bindings::lighting;

const INFINITY: f32 = 3.402823466e+38;
const WORLD_SIZE: vec3<i32> = vec3<i32>(64, 1, 64);
const WORLD_VOXELS: vec3<i32> = WORLD_SIZE * CHUNK_SIZE * BRICK_SIZE;
const EPSILON: f32 = 0.000001;
const PI: f32 = 3.14159265;

const SKY_DEPTH: f32 = 60000.0;
const MAX_GEOMETRY_DEPTH: f32 = 50000.0;

const SUN_ANGULAR_RADIUS: f32 = 0.0093;

const BRICK_SHIFT: u32 = 3u; // 2^3 = 8
const CHUNK_SHIFT: u32 = 3u;
const BRICK_SIZE: i32 = 1 << BRICK_SHIFT;
const CHUNK_SIZE: i32 = 1 << CHUNK_SHIFT;
const BRICK_MASK: i32 = BRICK_SIZE - 1;
const CHUNK_VOXEL_SHIFT: u32 = BRICK_SHIFT + CHUNK_SHIFT;

fn sky_color() -> vec3f {
    return lighting.sky_color.xyz * lighting.sky_color.w;
}

fn sun_color() -> vec3f {
    return lighting.sun_color.xyz * lighting.sun_color.w;
}

fn sun_dir() -> vec3f {
    return normalize(lighting.sun_direction.xyz);
}
