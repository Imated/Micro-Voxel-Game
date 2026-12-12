use bytemuck::{Pod, Zeroable, cast_slice};
use std::any::type_name;
use std::marker::PhantomData;
use wgpu::util::{BufferInitDescriptor, DeviceExt};
use wgpu::{
    BindGroupEntry, BindGroupLayoutEntry, BindingType, Buffer, BufferBindingType, BufferDescriptor,
    BufferUsages, ShaderStages,
};

use crate::rendering::context::RenderContext;

#[derive(Debug)]
pub struct TypedBuffer<T: Pod + Zeroable> {
    inner: Buffer,
    buffer_type: BufferBindingType,
    context: RenderContext,
    _t: PhantomData<T>,
}

impl<T: Pod + Zeroable> TypedBuffer<T> {
    pub fn new_uniform(context: RenderContext, data: T) -> Self {
        Self {
            inner: Self::create_buffer(
                &context,
                data,
                BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            ),
            buffer_type: BufferBindingType::Uniform,
            _t: PhantomData,
            context,
        }
    }

    pub fn new_storage(context: RenderContext, data: T) -> Self {
        Self {
            inner: Self::create_buffer(
                &context,
                data,
                BufferUsages::STORAGE | BufferUsages::COPY_DST,
            ),
            buffer_type: BufferBindingType::Storage { read_only: true },
            _t: PhantomData,
            context,
        }
    }

    #[must_use]
    pub const fn as_layout_entry(
        &self,
        binding: u32,
        visibility: ShaderStages,
    ) -> BindGroupLayoutEntry {
        BindGroupLayoutEntry {
            binding,
            visibility,
            ty: BindingType::Buffer {
                ty: self.buffer_type,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        }
    }

    #[must_use]
    pub fn as_bind_group_entry(&self, binding: u32) -> BindGroupEntry<'_> {
        BindGroupEntry {
            binding,
            resource: self.inner.as_entire_binding(),
        }
    }

    pub fn update(&self, data: T) {
        self.context
            .queue
            .write_buffer(&self.inner, 0, cast_slice(&[data]));
    }

    fn create_buffer(context: &RenderContext, data: T, usage: BufferUsages) -> Buffer {
        context.device.create_buffer_init(&BufferInitDescriptor {
            label: Some(type_name::<T>()),
            usage,
            contents: cast_slice(&[data]),
        })
    }
}

#[derive(Debug)]
pub struct TypedArrayBuffer<T: Pod + Zeroable> {
    inner: Buffer,
    buffer_type: BufferBindingType,
    len: usize,
    _t: PhantomData<T>,
    context: RenderContext,
}

impl<T: Pod + Zeroable> TypedArrayBuffer<T> {
    pub fn new_uniform(context: RenderContext, data: &[T]) -> Self {
        Self {
            inner: Self::create_buffer(
                &context,
                data,
                BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            ),
            buffer_type: BufferBindingType::Uniform,
            _t: PhantomData,
            len: data.len().next_power_of_two(),
            context,
        }
    }

    pub fn new_storage(context: RenderContext, data: &[T]) -> Self {
        Self {
            inner: Self::create_buffer(
                &context,
                data,
                BufferUsages::STORAGE | BufferUsages::COPY_DST,
            ),
            buffer_type: BufferBindingType::Storage { read_only: true },
            _t: PhantomData,
            len: data.len().next_power_of_two(),
            context,
        }
    }

    pub fn with_capacity_storage(context: RenderContext, capacity: usize) -> Self {
        let capacity = capacity.next_power_of_two();
        let inner = context.device.create_buffer(&BufferDescriptor {
            label: Some(type_name::<T>()),
            size: (capacity * size_of::<T>()) as u64,
            usage: BufferUsages::STORAGE | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        Self {
            inner,
            buffer_type: BufferBindingType::Storage { read_only: true },
            len: capacity,
            _t: PhantomData,
            context,
        }
    }

    #[must_use]
    pub const fn as_layout_entry(
        &self,
        binding: u32,
        visibility: ShaderStages,
    ) -> BindGroupLayoutEntry {
        BindGroupLayoutEntry {
            binding,
            visibility,
            ty: BindingType::Buffer {
                ty: self.buffer_type,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        }
    }

    #[must_use]
    pub fn as_bind_group_entry(&self, binding: u32) -> BindGroupEntry<'_> {
        BindGroupEntry {
            binding,
            resource: self.inner.as_entire_binding(),
        }
    }

    pub fn update(&mut self, data: &[T]) -> bool {
        if data.len() > self.len {
            self.inner = Self::create_buffer(&self.context, data, self.inner.usage());
            self.len = data.len().next_power_of_two();
            return true;
        }
        self.context
            .queue
            .write_buffer(&self.inner, 0, cast_slice(data));
        false
    }

    pub fn update_range(&self, start: usize, data: &[T]) {
        self.context.queue.write_buffer(
            &self.inner,
            (start * size_of::<T>()) as u64,
            cast_slice(data),
        );
    }

    #[must_use]
    pub const fn capacity(&self) -> usize {
        self.len
    }

    fn create_buffer(context: &RenderContext, data: &[T], usage: BufferUsages) -> Buffer {
        let buffer = context.device.create_buffer(&BufferDescriptor {
            label: Some(type_name::<T>()),
            size: (data.len().next_power_of_two() * size_of::<T>()) as u64,
            usage,
            mapped_at_creation: false,
        });
        context.queue.write_buffer(&buffer, 0, cast_slice(data));
        buffer
    }
}
