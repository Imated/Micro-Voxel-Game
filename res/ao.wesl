import package::types::HitInfo;
import package::world::{get_voxel, grid_offset};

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

fn ao_corner(s1: bool, s2: bool, cd: bool) -> f32 {
    // Full occlusion if both side voxels are solid (corner case).
    if (s1 && s2) { return 0.35; }
    let cnt = i32(s1) + i32(s2) + i32(cd);
    return 1.0 - f32(cnt) * 0.22;
}
