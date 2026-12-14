use wgpu::{
    BindGroup, BindGroupDescriptor, BindGroupEntry, BindGroupLayout, BindGroupLayoutDescriptor,
    BindGroupLayoutEntry, BindingResource, BindingType, BufferBindingType, SamplerBindingType,
    ShaderStages, StorageTextureAccess, TextureFormat, TextureSampleType, TextureViewDimension,
};

use crate::rendering::context::RenderContext;

pub fn layout(
    context: &RenderContext,
    label: &str,
    visibility: ShaderStages,
    types: impl IntoIterator<Item = BindingType>,
) -> BindGroupLayout {
    let entries: Vec<_> = types
        .into_iter()
        .zip(0..)
        .map(|(ty, binding)| BindGroupLayoutEntry {
            binding,
            visibility,
            ty,
            count: None,
        })
        .collect();

    context
        .device
        .create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: Some(label),
            entries: &entries,
        })
}

pub fn group<'a>(
    context: &RenderContext,
    label: &str,
    layout: &BindGroupLayout,
    resources: impl IntoIterator<Item = BindingResource<'a>>,
) -> BindGroup {
    let entries: Vec<_> = resources
        .into_iter()
        .zip(0..)
        .map(|(resource, binding)| BindGroupEntry { binding, resource })
        .collect();

    context.device.create_bind_group(&BindGroupDescriptor {
        label: Some(label),
        layout,
        entries: &entries,
    })
}

pub const fn texture_2d() -> BindingType {
    BindingType::Texture {
        sample_type: TextureSampleType::Float { filterable: true },
        view_dimension: TextureViewDimension::D2,
        multisampled: false,
    }
}

pub const fn storage_texture_2d(
    format: TextureFormat,
    access: StorageTextureAccess,
) -> BindingType {
    BindingType::StorageTexture {
        access,
        format,
        view_dimension: TextureViewDimension::D2,
    }
}

pub const fn sampler() -> BindingType {
    BindingType::Sampler(SamplerBindingType::Filtering)
}

pub const fn buffer(ty: BufferBindingType) -> BindingType {
    BindingType::Buffer {
        ty,
        has_dynamic_offset: false,
        min_binding_size: None,
    }
}
