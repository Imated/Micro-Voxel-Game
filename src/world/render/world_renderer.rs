use crate::rendering::buffer::{TypedArrayBuffer, TypedBuffer};
use crate::rendering::context::RenderContext;
use crate::util::constants::{BRICK_SIZE, RAY_MASK_TERRAIN, WORLD_SIZE};
use crate::util::thread::ThreadPool;
use crate::util::torodial_pos;
use crate::world::chunk::CHUNK_SIZE_IN_VOXELS;
use crate::world::render::brick::Brick;
use crate::world::render::brick_pool::BrickPool;
use crate::world::render::gpu_chunk::{Aabb, BRICKS_PER_CHUNK, GpuChunk};
use crate::world::{ChunkPos, WorldEvent};
use bytemuck::cast;
use bytemuck::checked::cast_slice;
use glam::{IVec3, Mat4, UVec3};
use std::iter;
use std::sync::Arc;
use wgpu::util::{BufferInitDescriptor, DeviceExt};
use wgpu::{
    AccelerationStructureFlags, AccelerationStructureGeometryFlags,
    AccelerationStructureUpdateMode, BindGroupEntry, BindGroupLayoutEntry, BindingResource,
    BindingType, BlasAABBGeometrySizeDescriptor, BlasAabbGeometry, BlasBuildEntry, BufferAddress,
    CreateTlasDescriptor, Tlas, TlasInstance,
};
use wgpu::{
    BindGroup, BindGroupDescriptor, BindGroupLayout, BindGroupLayoutDescriptor, Blas,
    BlasGeometries, BlasGeometrySizeDescriptors, BufferUsages, CommandEncoderDescriptor,
    CreateBlasDescriptor, ShaderStages,
};

pub struct WorldRenderer {
    context: RenderContext,
    thread_pool: ThreadPool<ChunkPos, Vec<(usize, Brick)>>,

    pub brick_pool: BrickPool,
    chunk_grid: Box<[GpuChunk]>,
    chunks: TypedArrayBuffer<GpuChunk>,
    world_tlas: Tlas,
    brick_entries: TypedArrayBuffer<u32>,

    window: TypedBuffer<[i32; 4]>,
    center: ChunkPos,
    chunks_layout: BindGroupLayout,
    chunks_bind_group: BindGroup,
    dirty_slots: Vec<usize>,
    tlas_dirty: bool,
}

impl WorldRenderer {
    #[must_use]
    pub fn new(context: RenderContext) -> Self {
        let chunk_grid =
            vec![GpuChunk::default(); (WORLD_SIZE.x * WORLD_SIZE.y * WORLD_SIZE.z) as usize]
                .into_boxed_slice();

        let buffer = TypedArrayBuffer::new_storage(context.clone(), &chunk_grid);
        let brick_pool = BrickPool::new(&context);
        let window = TypedBuffer::new_uniform(context.clone(), [0; 4]);
        let brick_entries = TypedArrayBuffer::with_capacity_storage(
            context.clone(),
            WORLD_SIZE.element_product() as usize * BRICKS_PER_CHUNK,
        );

        let layout = context
            .device
            .create_bind_group_layout(&BindGroupLayoutDescriptor {
                label: Some("World Renderer Bind Group Layout"),
                entries: &[
                    buffer.as_layout_entry(0, ShaderStages::COMPUTE),
                    brick_pool.as_layout_entry(1, ShaderStages::COMPUTE),
                    window.as_layout_entry(2, ShaderStages::COMPUTE),
                    brick_entries.as_layout_entry(3, ShaderStages::COMPUTE),
                    BindGroupLayoutEntry {
                        binding: 4,
                        visibility: ShaderStages::COMPUTE,
                        ty: BindingType::AccelerationStructure {
                            vertex_return: false,
                        },
                        count: None,
                    },
                ],
            });

        let world_tlas = context.device.create_tlas(&CreateTlasDescriptor {
            label: Some("World TLAS"),
            max_instances: WORLD_SIZE.element_product(),
            flags: AccelerationStructureFlags::PREFER_FAST_TRACE,
            update_mode: AccelerationStructureUpdateMode::Build,
        });

        let mut encoder = context
            .device
            .create_command_encoder(&CommandEncoderDescriptor::default());
        encoder.build_acceleration_structures(iter::empty(), [&world_tlas]);
        context.queue.submit([encoder.finish()]);

        let bind_group = context.device.create_bind_group(&BindGroupDescriptor {
            label: Some("World Renderer Bind Group"),
            layout: &layout,
            entries: &[
                buffer.as_bind_group_entry(0),
                brick_pool.as_bind_group_entry(1),
                window.as_bind_group_entry(2),
                brick_entries.as_bind_group_entry(3),
                BindGroupEntry {
                    binding: 4,
                    resource: BindingResource::AccelerationStructure(&world_tlas),
                },
            ],
        });

        Self {
            brick_pool,
            chunks: buffer,
            chunks_layout: layout,
            chunks_bind_group: bind_group,
            chunk_grid,
            window,
            context,
            thread_pool: ThreadPool::default(),
            center: ChunkPos(IVec3::ZERO),
            dirty_slots: vec![],
            world_tlas,
            tlas_dirty: true,
            brick_entries,
        }
    }

    pub fn set_center(&mut self, center: ChunkPos) {
        self.center = center;
        self.window.update(center.0.extend(0).to_array());
    }

    // can get ts by packets if i do multiplayer
    pub fn update_world_events(&mut self, events: &[WorldEvent]) {
        for event in events {
            match event {
                WorldEvent::ChunkLoaded { pos, chunk } => {
                    let chunk = Arc::clone(chunk);
                    self.thread_pool
                        .queue(*pos, move |_| GpuChunk::build_bricks(&chunk));
                }
                &WorldEvent::ChunkUnloaded(pos) => {
                    self.thread_pool.deque(pos);
                    let slot_index = torodial_pos(pos);
                    let slot = &mut self.chunk_grid[slot_index];
                    for &brick in &slot.bricks {
                        if brick != Brick::EMPTY as u32 {
                            self.brick_pool.free(brick as usize);
                        }
                    }

                    *slot = GpuChunk::default();
                    self.dirty_slots.push(slot_index);

                    self.world_tlas[slot_index] = None;
                    self.tlas_dirty = true;
                }
            }
        }
    }

    pub fn update(&mut self) {
        self.thread_pool.create_data_threads(self.center);
        let finished_chunks = self.thread_pool.poll_data_threads();
        if !finished_chunks.is_empty() || self.tlas_dirty {
            let mut encoder = self
                .context
                .device
                .create_command_encoder(&CommandEncoderDescriptor::default());
            let mut aabbs: Vec<Aabb> = Vec::new();
            let mut pending: Vec<(usize, ChunkPos, Blas, BlasAABBGeometrySizeDescriptor, u32)> =
                Vec::with_capacity(finished_chunks.len());

            for (&pos, bricks) in &finished_chunks {
                let slot_index = torodial_pos(pos);
                let new_chunk = GpuChunk::from_bricks(bricks, &mut self.brick_pool);

                let (coords, entries) = Self::chunk_brick_lists(&new_chunk);
                if coords.is_empty() {
                    self.world_tlas[slot_index] = None;
                } else {
                    let offset = (aabbs.len() * size_of::<Aabb>()) as u32;
                    aabbs.extend(coords.iter().map(|brick| {
                        let min = (brick * BRICK_SIZE).as_vec3();
                        Aabb {
                            min,
                            max: min + BRICK_SIZE.as_vec3(),
                        }
                    }));
                    let (blas, size) = self.create_chunk_blas(coords.len() as u32);
                    pending.push((slot_index, pos, blas, size, offset));
                }
                if !entries.is_empty() {
                    self.brick_entries
                        .update_range(slot_index * BRICKS_PER_CHUNK, &entries);
                }

                let slot = &mut self.chunk_grid[slot_index];
                for &brick in &slot.bricks {
                    if brick != Brick::EMPTY as u32 {
                        self.brick_pool.free(brick as usize);
                    }
                }

                *slot = new_chunk;
                self.dirty_slots.push(slot_index);
                self.tlas_dirty = true;
            }

            for (slot_index, pos, blas, _, _) in &pending {
                self.world_tlas[*slot_index] = Some(TlasInstance::new(
                    blas,
                    to_instance_transform(Mat4::from_translation(
                        pos.0.as_vec3() * CHUNK_SIZE_IN_VOXELS.as_vec3(),
                    )),
                    *slot_index as u32,
                    RAY_MASK_TERRAIN,
                ));
            }

            let aabb_buffer = self
                .context
                .device
                .create_buffer_init(&BufferInitDescriptor {
                    label: Some("Brick aabbs"),
                    contents: cast_slice(&aabbs),
                    usage: BufferUsages::BLAS_INPUT,
                });

            let blas_entries: Vec<BlasBuildEntry> = pending
                .iter()
                .map(|(_, _, blas, size, offset)| BlasBuildEntry {
                    blas,
                    geometry: BlasGeometries::AabbGeometries(vec![BlasAabbGeometry {
                        size,
                        stride: size_of::<Aabb>() as BufferAddress,
                        aabb_buffer: &aabb_buffer,
                        primitive_offset: *offset,
                    }]),
                })
                .collect();

            encoder.build_acceleration_structures(
                blas_entries.iter(),
                self.tlas_dirty.then_some(&self.world_tlas),
            );
            self.tlas_dirty = false;

            self.context.queue.submit([encoder.finish()]);
        }

        if !self.dirty_slots.is_empty() {
            for slot in self.dirty_slots.drain(..) {
                self.chunks
                    .update_range(slot, &self.chunk_grid[slot..=slot]);
            }
            self.dirty_slots.clear();
        }

        if self.brick_pool.update() {
            self.chunks_bind_group = self.context.device.create_bind_group(&BindGroupDescriptor {
                label: Some("World Renderer Bind Group"),
                layout: self.layout(),
                entries: &[
                    self.chunks.as_bind_group_entry(0),
                    self.brick_pool.as_bind_group_entry(1),
                    self.window.as_bind_group_entry(2),
                    self.brick_entries.as_bind_group_entry(3),
                    BindGroupEntry {
                        binding: 4,
                        resource: BindingResource::AccelerationStructure(&self.world_tlas),
                    },
                ],
            });
        }
    }

    #[must_use]
    pub const fn layout(&self) -> &BindGroupLayout {
        &self.chunks_layout
    }

    #[must_use]
    pub const fn bind_group(&self) -> &BindGroup {
        &self.chunks_bind_group
    }

    fn create_chunk_blas(&self, primitive_count: u32) -> (Blas, BlasAABBGeometrySizeDescriptor) {
        let size = BlasAABBGeometrySizeDescriptor {
            primitive_count,
            flags: AccelerationStructureGeometryFlags::OPAQUE,
        };
        let blas = self.context.device.create_blas(
            &CreateBlasDescriptor {
                label: Some("Chunk BLAS"),
                flags: AccelerationStructureFlags::PREFER_FAST_TRACE,
                update_mode: AccelerationStructureUpdateMode::Build,
            },
            BlasGeometrySizeDescriptors::AABBs {
                descriptors: vec![size.clone()],
            },
        );
        (blas, size)
    }

    fn chunk_brick_lists(chunk: &GpuChunk) -> (Vec<UVec3>, Vec<u32>) {
        let mut coords = Vec::new();
        let mut entries = Vec::new();
        for (w, &word) in chunk.brick_mask.iter().enumerate() {
            let mut bits = word;
            while bits != 0 {
                let i = w * 32 + bits.trailing_zeros() as usize;
                bits &= bits - 1;

                let c = UVec3::from([(i % 8) as u32, ((i / 8) % 8) as u32, (i / 64) as u32]);
                coords.push(c);
                entries.push(pack_brick_entry(chunk.bricks[i], c.to_array()));
            }
        }
        (coords, entries)
    }
}

const fn pack_brick_entry(pool_index: u32, local: [u32; 3]) -> u32 {
    pool_index | (local[0] << 23) | (local[1] << 26) | (local[2] << 29)
}

fn to_instance_transform(m: Mat4) -> [f32; 12] {
    let [r0, r1, r2, _] = m.transpose().to_cols_array_2d();
    cast([r0, r1, r2])
}
