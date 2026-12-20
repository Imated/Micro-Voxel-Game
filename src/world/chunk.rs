use crate::{
    util::{
        constants::{BRICK_SIZE, CHUNK_SIZE},
        flatten,
    },
    world::{
        ChunkPos,
        voxel::{
            VoxelData, VoxelType,
            types::{AIR, GRASS},
        },
    },
};
use fastnoise2::{
    SafeNode,
    generator::{Generator, simplex::Simplex},
};
use glam::{IVec3, USizeVec3, Vec3};
use rapier3d::geometry::{Collider, ColliderBuilder};

pub const CHUNK_SIZE_IN_VOXELS: USizeVec3 = USizeVec3::new(
    (CHUNK_SIZE.x * BRICK_SIZE.x) as usize,
    (CHUNK_SIZE.y * BRICK_SIZE.y) as usize,
    (CHUNK_SIZE.z * BRICK_SIZE.z) as usize,
);

#[derive(Debug, Default, PartialEq, Eq, Hash)]
pub struct Chunk {
    pub voxels: Vec<VoxelData>,
}

impl Chunk {
    #[must_use]
    pub fn new(coords: ChunkPos) -> Self {
        thread_local! {
            pub static NODE: SafeNode = SafeNode::from_encoded_node_tree("KQkI@BSEMEGwAAgEIE")
                .unwrap_or_else(|_| Simplex::default().build().0);
        }

        let chunk_voxels_x = (CHUNK_SIZE.x * BRICK_SIZE.x) as usize;
        let chunk_voxels_z = (CHUNK_SIZE.z * BRICK_SIZE.z) as usize;

        let mut noise_out = vec![0.0; chunk_voxels_x * chunk_voxels_z];
        NODE.with(|node| {
            node.gen_uniform_grid_2d(
                &mut noise_out,
                (coords.0.x * CHUNK_SIZE.x.cast_signed() * BRICK_SIZE.x.cast_signed()) as f32,
                (coords.0.z * CHUNK_SIZE.z.cast_signed() * BRICK_SIZE.z.cast_signed()) as f32,
                chunk_voxels_x as i32,
                chunk_voxels_z as i32,
                1.0,
                1.0,
                67676,
            );
        });

        let mut voxels =
            vec![
                VoxelData::new(AIR);
                CHUNK_SIZE_IN_VOXELS.x * CHUNK_SIZE_IN_VOXELS.y * CHUNK_SIZE_IN_VOXELS.z
            ];

        for z in 0..CHUNK_SIZE_IN_VOXELS.z {
            for x in 0..CHUNK_SIZE_IN_VOXELS.x {
                let height =
                    (noise_out[z * chunk_voxels_x + x] as usize).min(CHUNK_SIZE_IN_VOXELS.y);
                for y in 0..height {
                    voxels[Self::index(x, y, z)] = VoxelData::new(GRASS);
                }
            }
        }

        Self { voxels }
    }

    #[inline]
    fn index(x: usize, y: usize, z: usize) -> usize {
        flatten(
            x as u32,
            y as u32,
            z as u32,
            CHUNK_SIZE_IN_VOXELS.as_uvec3(),
        ) as usize
    }

    #[inline]
    pub fn get(&self, x: usize, y: usize, z: usize) -> VoxelData {
        self.voxels[Self::index(x, y, z)]
    }

    #[inline]
    pub fn set(&mut self, x: usize, y: usize, z: usize, voxel: VoxelType) {
        self.voxels[Self::index(x, y, z)] = VoxelData::new(voxel);
    }

    pub fn build_collider(&self, pos: ChunkPos) -> Collider {
        let mut solid = Vec::new();
        for z in 0..CHUNK_SIZE_IN_VOXELS.z {
            for y in 0..CHUNK_SIZE_IN_VOXELS.y {
                for x in 0..CHUNK_SIZE_IN_VOXELS.x {
                    let idx = Self::index(x, y, z);
                    if self.voxels[idx].is_solid() {
                        solid.push(IVec3::new(x as i32, y as i32, z as i32));
                    }
                }
            }
        }

        let origin = pos.0.as_vec3() * CHUNK_SIZE_IN_VOXELS.as_vec3();
        ColliderBuilder::voxels(Vec3::splat(1.0), &solid)
            .translation(origin)
            .build()
    }
}
