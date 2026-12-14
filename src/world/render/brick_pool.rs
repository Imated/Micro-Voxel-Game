use wgpu::BindingResource;

use crate::{
    rendering::{buffer::TypedArrayBuffer, context::RenderContext},
    util::free_list::FreeList,
    world::{
        render::brick::{BRICK_VOLUME, Brick},
        voxel::VoxelData,
    },
};

pub struct BrickPool {
    pool: FreeList<Brick>,
    brick_buffer: TypedArrayBuffer<Brick>,
    voxels: Vec<[VoxelData; BRICK_VOLUME]>,
    voxel_buffer: TypedArrayBuffer<[VoxelData; BRICK_VOLUME]>,
    dirty: Vec<usize>,
}

impl BrickPool {
    #[must_use]
    pub fn new(context: &RenderContext) -> Self {
        let mut pool = FreeList::default();
        pool.push(Brick::default()); // index 0 always empty
        let voxels = vec![[VoxelData::EMPTY; BRICK_VOLUME]];

        let brick_buffer = TypedArrayBuffer::with_capacity_storage(context.clone(), 1 << 20);
        let voxel_buffer = TypedArrayBuffer::with_capacity_storage(context.clone(), 1 << 16);
        brick_buffer.update_range(0, &pool);
        voxel_buffer.update_range(0, &voxels);

        Self {
            pool,
            brick_buffer,
            dirty: vec![],
            voxels,
            voxel_buffer,
        }
    }

    pub fn push(&mut self, data: Brick, voxels: [VoxelData; BRICK_VOLUME]) -> usize {
        let slot = self.pool.push(data);
        if slot >= self.voxels.len() {
            self.voxels
                .resize(slot + 1, [VoxelData::EMPTY; BRICK_VOLUME]);
        }
        self.voxels[slot] = voxels;
        self.dirty.push(slot);
        slot
    }

    pub fn free(&mut self, index: usize) {
        self.pool.free(index);
    }

    /// Returns if the update did smth, false if it wasnt dirty.
    pub fn update(&mut self) -> bool {
        if self.dirty.is_empty() {
            return false;
        }

        let len = self.pool.len();
        if len > self.brick_buffer.capacity() || len > self.voxel_buffer.capacity() {
            self.dirty.clear();
            let a = self.brick_buffer.update(&self.pool);
            let b = self.voxel_buffer.update(&self.voxels[..len]);
            return a | b;
        }

        self.dirty.sort_unstable();
        self.dirty.dedup();

        let len = self.pool.len();
        let mut i = 0;
        while i < self.dirty.len() {
            let start = self.dirty[i];
            let mut end = start + 1;
            i += 1;
            while i < self.dirty.len() && self.dirty[i] == end {
                end += 1;
                i += 1;
            }
            let end = end.min(len);
            if start < end {
                self.brick_buffer
                    .update_range(start, &self.pool[start..end]);
                self.voxel_buffer
                    .update_range(start, &self.voxels[start..end]);
            }
        }

        self.dirty.clear();
        false
    }

    pub const fn brick_buffer(&self) -> &TypedArrayBuffer<Brick> {
        &self.brick_buffer
    }

    pub const fn voxel_buffer(&self) -> &TypedArrayBuffer<[VoxelData; BRICK_VOLUME]> {
        &self.voxel_buffer
    }

    pub fn brick_binding(&self) -> BindingResource<'_> {
        self.brick_buffer.binding()
    }

    pub fn voxel_binding(&self) -> BindingResource<'_> {
        self.voxel_buffer.binding()
    }
}
