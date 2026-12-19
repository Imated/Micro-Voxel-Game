use wgpu::{
    BindGroup, BindGroupDescriptor, BindGroupEntry, BindGroupLayout, BindGroupLayoutDescriptor,
    BindGroupLayoutEntry, BindingResource, BindingType, BufferBindingType, SamplerBindingType,
    ShaderStages, StorageTextureAccess, TextureFormat, TextureSampleType, TextureViewDimension,
};

use crate::{
    rendering::{
        camera_manager::CameraManager, cloud_manager::CloudManager, context::RenderContext,
        lighting::LightingManager,
    },
    world::render::world_renderer::WorldRenderer,
};

pub trait ShaderResource {
    fn layout(&self) -> &BindGroupLayout;
    fn bind_group(&self) -> &BindGroup;
}

pub struct SceneBindings<'a> {
    pub world: &'a WorldRenderer,
    pub camera: &'a CameraManager,
    pub lighting: &'a LightingManager,
    pub clouds: &'a CloudManager,
}

impl SceneBindings<'_> {
    pub const COUNT: u32 = 4;

    fn slots(&self) -> [&dyn ShaderResource; SceneBindings::COUNT as usize] {
        [self.world, self.camera, self.lighting, self.clouds]
    }

    pub fn layouts(&self) -> Vec<&BindGroupLayout> {
        self.slots()
            .into_iter()
            .map(ShaderResource::layout)
            .collect()
    }

    pub fn bind(&self, pass: &mut wgpu::ComputePass<'_>) {
        for (resource, i) in self.slots().into_iter().zip(0..Self::COUNT) {
            pass.set_bind_group(i, resource.bind_group(), &[]);
        }
    }
}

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

pub const fn texture_2d_uint() -> BindingType {
    BindingType::Texture {
        sample_type: TextureSampleType::Uint,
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
