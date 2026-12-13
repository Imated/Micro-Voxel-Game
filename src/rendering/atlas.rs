use wgpu::{
    BindGroup, BindGroupDescriptor, BindGroupEntry, BindGroupLayout, BindGroupLayoutDescriptor,
    BindGroupLayoutEntry, BindingResource, BindingType, Extent3d, Origin3d, ShaderStages,
    TexelCopyBufferLayout, TexelCopyTextureInfo, TextureAspect, TextureDescriptor,
    TextureDimension, TextureFormat, TextureSampleType, TextureUsages, TextureViewDescriptor,
    TextureViewDimension,
};

use crate::rendering::context::RenderContext;

pub struct Atlas {
    layout: BindGroupLayout,
    bind_group: BindGroup,
}

impl Atlas {
    pub fn new(context: &RenderContext) -> anyhow::Result<Self> {
        let atlas_buffer = image::open("res/atlas.png")?.to_rgba8();
        let (width, height) = atlas_buffer.dimensions();
        let size = Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        };
        let atlas = context.device.create_texture(&TextureDescriptor {
            label: Some("Atlas"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: TextureFormat::Rgba8UnormSrgb,
            usage: TextureUsages::COPY_DST | TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        context.queue.write_texture(
            TexelCopyTextureInfo {
                texture: &atlas,
                mip_level: 0,
                origin: Origin3d::ZERO,
                aspect: TextureAspect::All,
            },
            &atlas_buffer,
            TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4 * width),
                rows_per_image: Some(height),
            },
            size,
        );
        let atlas_view = atlas.create_view(&TextureViewDescriptor::default());

        let layout = context
            .device
            .create_bind_group_layout(&BindGroupLayoutDescriptor {
                label: Some("Atlas Bind Group Layout"),
                entries: &[BindGroupLayoutEntry {
                    binding: 0,
                    visibility: ShaderStages::COMPUTE,
                    ty: BindingType::Texture {
                        sample_type: TextureSampleType::Float { filterable: true },
                        view_dimension: TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                }],
            });

        let bind_group = context.device.create_bind_group(&BindGroupDescriptor {
            label: Some("Atlas Bind Group"),
            layout: &layout,
            entries: &[BindGroupEntry {
                binding: 0,
                resource: BindingResource::TextureView(&atlas_view),
            }],
        });

        Ok(Self { layout, bind_group })
    }

    pub const fn layout(&self) -> &BindGroupLayout {
        &self.layout
    }

    pub const fn bind_group(&self) -> &BindGroup {
        &self.bind_group
    }
}
