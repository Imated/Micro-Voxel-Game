use glam::vec2;
use rayon::iter::{IntoParallelIterator, ParallelIterator};
use wgpu::{
    BindGroup, BindGroupLayout, BindingResource, Extent3d, ShaderStages, TexelCopyBufferLayout,
    TextureDescriptor, TextureDimension, TextureFormat, TextureUsages, TextureViewDescriptor,
};

use crate::{
    rendering::{
        bind::{ShaderResource, group, layout, texture_2d_uint},
        context::RenderContext,
    },
    util::math::cloud_top_layer,
};

pub struct CloudManager {
    layout: BindGroupLayout,
    bind_group: BindGroup,
}

impl CloudManager {
    pub const CLOUD_TEXTURE_SIZE: u32 = 4096;

    pub fn new(context: &RenderContext) -> Self {
        let layout = layout(
            context,
            "Clouds",
            ShaderStages::COMPUTE,
            [texture_2d_uint()],
        );

        let size = Extent3d {
            width: Self::CLOUD_TEXTURE_SIZE,
            height: Self::CLOUD_TEXTURE_SIZE,
            depth_or_array_layers: 1,
        };

        let cloud_texture = context.device.create_texture(&TextureDescriptor {
            label: Some("Cloud Top Layers"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: TextureFormat::R8Uint,
            usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
            view_formats: &[],
        });

        let n = Self::CLOUD_TEXTURE_SIZE;
        let top_layers: Vec<u8> = (0..n * n)
            .into_par_iter()
            .map(|i| cloud_top_layer(vec2((i % n) as f32, (i / n) as f32), n))
            .collect();

        context.queue.write_texture(
            cloud_texture.as_image_copy(),
            &top_layers,
            TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(n),
                rows_per_image: Some(n),
            },
            size,
        );
        let cloud_texture_view = cloud_texture.create_view(&TextureViewDescriptor::default());

        let bind_group = group(
            context,
            "Clouds",
            &layout,
            [BindingResource::TextureView(&cloud_texture_view)],
        );

        Self { layout, bind_group }
    }
}

impl ShaderResource for CloudManager {
    fn layout(&self) -> &BindGroupLayout {
        &self.layout
    }

    fn bind_group(&self) -> &BindGroup {
        &self.bind_group
    }
}
