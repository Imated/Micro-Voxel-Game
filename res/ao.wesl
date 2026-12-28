import package::types::HitInfo;
import package::world::{
    chunk_loaded,
    chunk_slot,
    flatten,
    get_voxel,
    get_voxel_in_brick,
    grid_offset
};
import package::bindings::{brick_pool, chunks};
import package::constants::{
    BRICK_MASK,
    BRICK_SHIFT,
    BRICK_SIZE,
    CHUNK_SIZE,
    CHUNK_VOXEL_SHIFT,
    WORLD_SIZE,
    WORLD_VOXELS
};

fn get_ao_voxel(
    offset: vec3<i32>,
    brick_index: u32,
    base: vec3<i32>,
    base_local: vec3<i32>,
    exists: bool,
    lod: u32,
) -> bool {
    let local = base_local + offset;
    if any(local < vec3(0)) || any(local >= vec3(BRICK_SIZE)) {
        return get_voxel(base + offset, lod);
    }

    return exists && get_voxel_in_brick(local, brick_index, lod).x != 0u;
}

fn compute_ao(info: HitInfo) -> f32 {
    let n = info.hit_normal;
    let s = 1 << info.lod;
    let n_off = vec3i(n) * s;

    let lod = info.lod;
    let cell = info.voxel >> vec3<u32>(lod);

    let local_frac = (info.hit_point + grid_offset() - vec3f(info.voxel)) / f32(s);

    var da_pos: vec3<i32>;
    var db_pos: vec3<i32>;
    var fa: f32;
    var fb: f32;
    if abs(n.x) > 0.5 {
        da_pos = vec3<i32>(0, s, 0);
        db_pos = vec3<i32>(0, 0, s);
        fa = local_frac.y;
        fb = local_frac.z;
    } else if abs(n.y) > 0.5 {
        da_pos = vec3<i32>(s, 0, 0);
        db_pos = vec3<i32>(0, 0, s);
        fa = local_frac.x;
        fb = local_frac.z;
    } else {
        da_pos = vec3<i32>(s, 0, 0);
        db_pos = vec3<i32>(0, s, 0);
        fa = local_frac.x;
        fb = local_frac.y;
    }
    let da_neg = -da_pos;
    let db_neg = -db_pos;
    let base = info.voxel + n_off;
    let base_local = base & vec3i(BRICK_MASK);

    var exists = all(base >= vec3(0)) && all(base < WORLD_VOXELS);
    let chunk_index = chunk_slot(vec3<i32>(vec3<u32>(base) >> vec3<u32>(CHUNK_VOXEL_SHIFT)));
    if !chunk_loaded(chunk_index) {
        exists = false; // chunk doesnt exist/isnt loaded
    }

    let brick_cell = (vec3<u32>(base) >> vec3<u32>(BRICK_SHIFT)) & vec3<u32>(u32(CHUNK_SIZE - 1));
    let brick_slot = flatten(brick_cell, vec3<u32>(u32(CHUNK_SIZE)));
    if ((chunks[chunk_index].brick_mask[brick_slot >> 5u] >> (brick_slot & 31u)) & 1u) == 0u {
        exists = false; // brick doesnt exist/isnt loaded
    }

    let brick_index = chunks[chunk_index].brick_indices[brick_slot];

    let left1 = get_ao_voxel(da_neg, brick_index, base, base_local, exists, lod);
    let right1 = get_ao_voxel(da_pos, brick_index, base, base_local, exists, lod);
    let left2 = get_ao_voxel(db_neg, brick_index, base, base_local, exists, lod);
    let right2 = get_ao_voxel(db_pos, brick_index, base, base_local, exists, lod);
    let diag1 = get_ao_voxel(da_neg + db_neg, brick_index, base, base_local, exists, lod);
    let diag2 = get_ao_voxel(da_pos + db_neg, brick_index, base, base_local, exists, lod);
    let diag3 = get_ao_voxel(da_neg + db_pos, brick_index, base, base_local, exists, lod);
    let diag4 = get_ao_voxel(da_pos + db_pos, brick_index, base, base_local, exists, lod);

    let ao00 = ao_corner(left1, left2, diag1);
    let ao10 = ao_corner(right1, left2, diag2);
    let ao01 = ao_corner(left1, right2, diag3);
    let ao11 = ao_corner(right1, right2, diag4);

    let fa_c = clamp(fa, 0.0, 1.0);
    let fb_c = clamp(fb, 0.0, 1.0);
    let ao_x0 = mix(ao00, ao10, fa_c);
    let ao_x1 = mix(ao01, ao11, fa_c);
    var ao = mix(ao_x0, ao_x1, fb_c);

    if n.y > 0.5 {
        ao = pow(ao, 1.5);
    }
    return ao;
}

fn ao_corner(s1: bool, s2: bool, cd: bool) -> f32 {
    // Full occlusion if both side voxels are solid (corner case).
    if s1 && s2 {
        return 0.35;
    }
    let cnt = i32(s1) + i32(s2) + i32(cd);
    return 1.0 - f32(cnt) * 0.22;
}
