import package::types::{Camera, Chunk, WorldWindow, Brick};

@group(0) @binding(0)
var<storage, read> chunks: array<Chunk, 4096>; // 64 * 1 * 64
@group(0) @binding(1)
var<storage, read> brick_pool: array<Brick>;
@group(0) @binding(2)
var<uniform> window: WorldWindow;

@group(1) @binding(0)
var<uniform> camera: Camera;

@group(2) @binding(0)
var atlas: texture_2d<f32>;

@group(3) @binding(0)
var output: texture_storage_2d<rgba16float, write>;
