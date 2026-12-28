import package::types::{Dda, HitInfo, LodParams, Ray};
import package::constants::{BRICK_SIZE, CHUNK_SIZE, INFINITY, WORLD_SIZE, WORLD_VOXELS};
import package::bindings::{brick_pool, chunks};
import package::world::{
    chunk_loaded,
    chunk_slot,
    flatten,
    get_brick_in_chunk,
    get_voxel_in_brick,
    grid_offset
};
import package::ray::ray_aabb;
import package::lod::select_lod;

fn dda_begin(
    ray: Ray,
    t: f32,
    cell_size: f32,
    lo: vec3<i32>,
    hi: vec3<i32>,
    normal: vec3<f32>,
) -> Dda {
    let grid_pos = (ray.origin + ray.direction * t) / cell_size;
    let gp_floor = floor(grid_pos);
    let leaving = (grid_pos == gp_floor) & (ray.step < vec3<i32>(0));
    let cell = clamp(vec3<i32>(gp_floor) - vec3<i32>(leaving), lo, hi - vec3<i32>(1));
    let cb = select(vec3<f32>(cell), vec3<f32>(cell) + 1, ray.direction > vec3<f32>(0));
    let t_max = select(
            vec3<f32>(INFINITY),
            t + (cb - grid_pos) * ray.inv_dir * cell_size,
            ray.step != vec3<i32>(0),
        );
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

fn trace_ray(ray: Ray, lod_params: LodParams) -> HitInfo {
    let miss = HitInfo(vec3<f32>(0.0), vec3<f32>(0.0), INFINITY, false, vec3<i32>(0), 0, 0);
    let offset = grid_offset();
    let world_min = -offset;
    let world_max = vec3<f32>(WORLD_VOXELS) - offset;
    let world_hit = ray_aabb(world_min, world_max, ray);
    if world_hit.t == INFINITY {
        return miss;
    }

    // either the first point where the ray hits if we are outside of the world or the chunk we are in if we are inside
    let inside_world = all(ray.origin >= world_min) && all(ray.origin <= world_max);
    let t = select(world_hit.t + 0.0001, 0.0, inside_world);

    let chunk_t_delta = abs(ray.inv_dir) * f32(CHUNK_SIZE * BRICK_SIZE);
    let brick_t_delta = abs(ray.inv_dir) * f32(BRICK_SIZE);

    let grid_ray = Ray(ray.origin + offset, ray.direction, ray.inv_dir, ray.step);
    var chunk = dda_begin(
            grid_ray,
            t,
            f32(CHUNK_SIZE * BRICK_SIZE),
            vec3i(0),
            WORLD_SIZE,
            world_hit.hit_normal,
        );

    loop {
        let chunk_index = chunk_slot(chunk.cell);
        if chunk_loaded(chunk_index) {
            let brick_lo = chunk.cell * CHUNK_SIZE;
            let brick_hi = brick_lo + vec3i(CHUNK_SIZE);
            var brick = dda_begin(
                    grid_ray,
                    chunk.t,
                    f32(BRICK_SIZE),
                    brick_lo,
                    brick_hi,
                    chunk.normal,
                );
            loop {
                let brick_slot = get_brick_in_chunk(brick.cell, chunk_index);
                if brick_slot.x != 0u {
                    let brick_index = chunks[chunk_index].brick_indices[brick_slot.y];
                    let lod = select_lod(lod_params, brick.t);
                    let cells = BRICK_SIZE >> lod;
                    let cell_size = f32(1 << lod);
                    let voxel_lo = brick.cell * cells;
                    let voxel_hi = voxel_lo + vec3i(cells);
                    let voxel_t_delta = abs(ray.inv_dir) * cell_size;
                    var voxel = dda_begin(
                            grid_ray,
                            brick.t,
                            cell_size,
                            voxel_lo,
                            voxel_hi,
                            brick.normal,
                        );
                    loop {
                        let voxel_pos = voxel.cell << vec3u(lod);
                        let voxel_bit = get_voxel_in_brick(voxel_pos, brick_index, lod);
                        if voxel_bit.x != 0u {
                            let voxel_index = brick_index * 512u + voxel_bit.y;
                            return HitInfo(
                                    ray.origin + ray.direction * voxel.t,
                                    voxel.normal,
                                    voxel.t,
                                    true,
                                    voxel.cell << vec3u(lod),
                                    voxel_index,
                                    lod,
                                );
                        }

                        voxel = dda_step(voxel, grid_ray, voxel_t_delta);
                        if any(voxel.cell < voxel_lo) || any(voxel.cell >= voxel_hi) {
                            break;
                        }
                    }
                }

                brick = dda_step(brick, grid_ray, brick_t_delta);
                if any(brick.cell < brick_lo) || any(brick.cell >= brick_hi) {
                    break;
                }
            }
        }

        chunk = dda_step(chunk, grid_ray, chunk_t_delta);
        if any(chunk.cell < vec3i(0)) || any(chunk.cell >= WORLD_SIZE) {
            break;
        }
    }

    return miss;
}
