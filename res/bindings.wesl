import package::types::{Brick, Camera, Chunk, Lighting, PointLight, WorldWindow};

@group(0) @binding(0)
var<storage, read> chunks: array<Chunk, 4096>; // 64 * 1 * 64
@group(0) @binding(1)
var<storage, read> brick_pool: array<Brick>;
@group(0) @binding(2)
var<storage, read> voxel_data: array<u32>; // u8 voxel types, packed 4 per u32
@group(0) @binding(3)
var<uniform> window: WorldWindow;

@group(1) @binding(0)
var<uniform> camera: Camera;

@group(2) @binding(0)
var<storage, read> lights: array<PointLight>;
@group(2) @binding(1)
var<uniform> lighting: Lighting;

@group(3) @binding(0)
var clouds: texture_2d<u32>;

@group(4) @binding(0)
var output: texture_storage_2d<rgba16float, write>;
@group(4) @binding(1)
var motion_vectors: texture_storage_2d<rgba16float, write>;
