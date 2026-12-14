use wgpu::{
    BindGroup, BindGroupLayout, BindingResource, Extent3d, ShaderStages, TexelCopyBufferLayout,
    TextureDescriptor, TextureDimension, TextureFormat, TextureUsages, TextureViewDescriptor,
};

use crate::rendering::{
    bind::{group, layout, texture_2d},
    context::RenderContext,
};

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
            atlas.as_image_copy(),
            &atlas_buffer,
            TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4 * width),
                rows_per_image: Some(height),
            },
            size,
        );
        let atlas_view = atlas.create_view(&TextureViewDescriptor::default());

        let layout = layout(context, "Atlas", ShaderStages::COMPUTE, [texture_2d()]);
        let bind_group = group(
            context,
            "Atlas",
            &layout,
            [BindingResource::TextureView(&atlas_view)],
        );

        Ok(Self { layout, bind_group })
    }

    pub const fn layout(&self) -> &BindGroupLayout {
        &self.layout
    }

    pub const fn bind_group(&self) -> &BindGroup {
        &self.bind_group
    }
}
