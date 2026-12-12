use wgpu::{
    Extent3d, Texture, TextureDescriptor, TextureDimension, TextureFormat, TextureUsages,
    TextureView, TextureViewDescriptor,
};

use crate::rendering::context::RenderContext;

pub struct RenderTexture {
    pub output: Texture,
    pub output_view: TextureView,
    pub width: u32,
    pub height: u32,
}

impl RenderTexture {
    pub const FORMAT: TextureFormat = TextureFormat::Rgba16Float;

    #[must_use]
    pub fn new(context: &RenderContext, width: u32, height: u32) -> Self {
        let output = context.device.create_texture(&TextureDescriptor {
            label: Some("Output Texture"),
            size: Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: Self::FORMAT,
            usage: TextureUsages::STORAGE_BINDING | TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let output_view = output.create_view(&TextureViewDescriptor::default());

        Self {
            output,
            output_view,
            width,
            height,
        }
    }
}
