import package::constants::{
    BRICK_SHIFT,
    BRICK_SIZE,
    CHUNK_SIZE,
    CHUNK_VOXEL_SHIFT,
    PI,
    WORLD_SIZE,
    WORLD_VOXELS,
    sky_color,
    sun_color,
    sun_dir
};
import package::bindings::{brick_pool, chunks, window};

fn flatten(coord: vec3<u32>, size: vec3<u32>) -> u32 {
    return coord.z * size.y * size.x + coord.y * size.x + coord.x;
}

fn grid_offset() -> vec3<f32> {
    return vec3<f32>((WORLD_SIZE / 2 - window.center.xyz) * CHUNK_SIZE * BRICK_SIZE);
}

fn chunk_slot(cell: vec3<i32>) -> u32 {
    let wrapped = (cell + window.center.xyz) & (WORLD_SIZE - 1);
    return flatten(vec3<u32>(wrapped), vec3<u32>(WORLD_SIZE));
}

fn chunk_loaded(slot: u32) -> bool {
    return chunks[slot].nonempty != 0;
}

fn get_brick_in_chunk(pos: vec3<i32>, chunk_index: u32) -> vec2u {
    let brick_slot = flatten(
            vec3<u32>(pos & vec3<i32>(CHUNK_SIZE - 1)),
            vec3<u32>(u32(CHUNK_SIZE)),
        );
    return vec2u(
            (chunks[chunk_index].brick_mask[brick_slot >> 5] >> (brick_slot & 31)) & 1,
            brick_slot,
        );
}

fn get_voxel_in_brick(pos: vec3i, brick_index: u32, lod: u32) -> vec2u {
    let size = 1 << lod;
    let voxel = (pos & vec3i(~(size - 1))) + vec3i(size >> 1);
    let bit = flatten(vec3u(voxel & vec3i(BRICK_SIZE - 1)), vec3u(u32(BRICK_SIZE)));
    return vec2u((brick_pool[brick_index].occupancy_mask[bit >> 5u] >> (bit & 31u)) & 1u, bit);
}

fn get_voxel(up: vec3<i32>, lod: u32) -> bool {
    if any(up < vec3<i32>(0)) || any(up >= WORLD_VOXELS) {
        return false;
    }

    let chunk_index = chunk_slot(vec3<i32>(vec3<u32>(up) >> vec3<u32>(CHUNK_VOXEL_SHIFT)));
    if !chunk_loaded(chunk_index) {
        return false;
    }

    let brick_cell = (vec3<u32>(up) >> vec3<u32>(BRICK_SHIFT)) & vec3<u32>(u32(CHUNK_SIZE - 1));
    let brick_slot = flatten(brick_cell, vec3<u32>(u32(CHUNK_SIZE)));
    if ((chunks[chunk_index].brick_mask[brick_slot >> 5u] >> (brick_slot & 31u)) & 1u) == 0u {
        return false;
    }

    let brick_index = chunks[chunk_index].brick_indices[brick_slot];
    return get_voxel_in_brick(up, brick_index, lod).x != 0u;
}

fn get_voxel_world(pos: vec3<f32>, lod: u32) -> bool {
    return get_voxel(vec3<i32>(floor(pos + grid_offset())), lod);
}

const BOUNCE_ALBEDO = vec3f(0.15, 0.25, 0.10);
const BOUNCE_STRENGTH: f32 = 1.0;

fn world_ambient(N: vec3f) -> vec3f {
    let bounce = BOUNCE_ALBEDO * sun_color() * max(sun_dir().y, 0.0) / PI;
    let ground = bounce * BOUNCE_STRENGTH;
    let sky_weight = 0.5 + 0.5 * N.y;
    return mix(ground, sky_color(), sky_weight);
}
