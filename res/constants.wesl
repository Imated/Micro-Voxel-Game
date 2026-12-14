const INFINITY: f32 = 3.402823466e+38;
const WORLD_SIZE: vec3<i32> = vec3<i32>(64, 1, 64);
const CHUNK_SIZE: i32 = 8;
const BRICK_SIZE: i32 = 8;
const WORLD_VOXELS: vec3<i32> = WORLD_SIZE * CHUNK_SIZE * BRICK_SIZE;
const EPSILON: f32 = 0.000001;
const PI: f32 = 3.14159265;

const SUN_DIR: vec3<f32> = vec3<f32>(0.3, 1.0, 0.5);
const SUN_ANGULAR_RADIUS: f32 = 0.0093;
