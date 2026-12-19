const INFINITY: f32 = 3.402823466e+38;
const WORLD_SIZE: vec3<i32> = vec3<i32>(64, 1, 64);
const WORLD_VOXELS: vec3<i32> = WORLD_SIZE * CHUNK_SIZE * BRICK_SIZE;
const EPSILON: f32 = 0.000001;
const PI: f32 = 3.14159265;

const SUN_COLOR = vec3f(1.0, 0.82, 0.6) * 9.0;
const SUN_DIR: vec3f = normalize(vec3f(0.6, 0.4, 0.3));
const SUN_ANGULAR_RADIUS: f32 = 0.0093;

const BRICK_SHIFT: u32 = 3u; // 2^3 = 8
const CHUNK_SHIFT: u32 = 3u;
const BRICK_SIZE: i32 = 1 << BRICK_SHIFT;
const CHUNK_SIZE: i32 = 1 << CHUNK_SHIFT;
const BRICK_MASK: i32 = BRICK_SIZE - 1;
const CHUNK_VOXEL_SHIFT: u32 = BRICK_SHIFT + CHUNK_SHIFT;

const SKY_COLOR = vec3f(0.45, 0.65, 1.0) * 1.25;
const GROUND_COLOR = vec3f(0.35, 0.45, 0.2) * 0.4;
