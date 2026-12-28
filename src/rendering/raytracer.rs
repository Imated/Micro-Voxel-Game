use std::num::NonZeroU32;

use crate::rendering::bind::{SceneBindings, group, layout, storage_texture_2d};
use crate::rendering::context::RenderContext;
use crate::rendering::display::Frame;
use crate::rendering::pipeline::HotReloadPipeline;
use crate::rendering::render_texture::RenderTexture;
use wgpu::{
    BindGroup, BindGroupLayout, BindingResource, ComputePassDescriptor, ComputePipeline,
    ShaderStages, StorageTextureAccess, TextureView,
};
use wgpu_profiler::GpuProfiler;

pub struct Raytracer {
    context: RenderContext,
    pipeline: HotReloadPipeline<ComputePipeline>,
    bind_group_layout: BindGroupLayout,
    bind_group: BindGroup,
    output: RenderTexture,
    motion_vectors: RenderTexture,
}

impl Raytracer {
    pub fn new(
        context: RenderContext,
        scene: &SceneBindings<'_>,
        width: u32,
        height: u32,
    ) -> anyhow::Result<Self> {
        let motion_vectors = RenderTexture::new(&context, width, height);
        let output = RenderTexture::new(&context, width, height);

        let bind_group_layout = layout(
            &context,
            "Raytracer",
            ShaderStages::COMPUTE,
            [
                storage_texture_2d(RenderTexture::FORMAT, StorageTextureAccess::WriteOnly),
                storage_texture_2d(RenderTexture::FORMAT, StorageTextureAccess::WriteOnly),
            ],
        );

        let bind_group = group(
            &context,
            "Raytracer",
            &bind_group_layout,
            [
                BindingResource::TextureView(&output.output_view),
                BindingResource::TextureView(&motion_vectors.output_view),
            ],
        );

        let mut layouts = scene.layouts();
        layouts.push(&bind_group_layout);
        let pipeline = HotReloadPipeline::new(&context, "raytracer", &layouts, ())?;

        Ok(Self {
            context,
            pipeline,
            bind_group_layout,
            bind_group,
            motion_vectors,
            output,
        })
    }

    pub fn resize(&mut self, width: NonZeroU32, height: NonZeroU32) {
        let (width, height) = (width.get(), height.get());
        self.motion_vectors = RenderTexture::new(&self.context, width, height);
        self.output = RenderTexture::new(&self.context, width, height);
        self.bind_group = group(
            &self.context,
            "Raytracer",
            &self.bind_group_layout,
            [
                BindingResource::TextureView(&self.output.output_view),
                BindingResource::TextureView(&self.motion_vectors.output_view),
            ],
        );
    }

    pub fn raytrace_pass(
        &self,
        frame: &mut Frame,
        scene: &SceneBindings<'_>,
        profiler: &GpuProfiler,
    ) -> (&TextureView, &TextureView) {
        let compute_x = frame.width().div_ceil(8);
        let compute_y = frame.height().div_ceil(8);
        let mut compute_pass = frame.encoder.begin_compute_pass(&ComputePassDescriptor {
            label: Some("Raytracer Compute Pass"),
            timestamp_writes: None,
        });

        let mut compute_pass = profiler.scope("Raytracing", &mut compute_pass);
        compute_pass.set_pipeline(&self.pipeline.acquire());
        scene.bind(&mut compute_pass);
        compute_pass.set_bind_group(SceneBindings::COUNT, &self.bind_group, &[]);
        compute_pass.dispatch_workgroups(compute_x, compute_y, 1);

        (&self.output.output_view, &self.motion_vectors.output_view)
    }
}
