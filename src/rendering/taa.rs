use std::num::NonZeroU32;

use wgpu::{
    BindGroup, BindGroupLayout, BindingResource, ComputePassDescriptor, ComputePipeline,
    FilterMode, Sampler, SamplerDescriptor, ShaderStages, StorageTextureAccess, TextureView,
};
use wgpu_profiler::GpuProfiler;

use crate::rendering::{
    bind::{group, layout, sampler, storage_texture_2d, texture_2d},
    context::RenderContext,
    display::Frame,
    pipeline::HotReloadPipeline,
    render_texture::RenderTexture,
};

pub struct TaaDispatcher {
    context: RenderContext,
    pipeline: HotReloadPipeline<ComputePipeline>,
    bind_group_layout: BindGroupLayout,
    sampler: Sampler,
    history_a: RenderTexture,
    history_b: RenderTexture,
    write_b: bool,
}

impl TaaDispatcher {
    pub fn new(context: RenderContext, width: u32, height: u32) -> anyhow::Result<Self> {
        let history_a = RenderTexture::new(&context, width, height);
        let history_b = RenderTexture::new(&context, width, height);

        let bind_group_layout = layout(
            &context,
            "Taa",
            ShaderStages::COMPUTE,
            [
                storage_texture_2d(RenderTexture::FORMAT, StorageTextureAccess::ReadOnly),
                storage_texture_2d(RenderTexture::FORMAT, StorageTextureAccess::ReadOnly),
                texture_2d(),
                storage_texture_2d(RenderTexture::FORMAT, StorageTextureAccess::WriteOnly),
                sampler(),
            ],
        );

        let sampler = context.device.create_sampler(&SamplerDescriptor {
            label: Some("Taa Sampler"),
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            ..Default::default()
        });

        let pipeline = HotReloadPipeline::new(&context, "taa", &[&bind_group_layout], ())?;

        Ok(Self {
            context,
            pipeline,
            bind_group_layout,
            sampler,
            history_a,
            history_b,
            write_b: false,
        })
    }

    pub fn resize(&mut self, width: NonZeroU32, height: NonZeroU32) {
        let (width, height) = (width.get(), height.get());
        self.history_a = RenderTexture::new(&self.context, width, height);
        self.history_b = RenderTexture::new(&self.context, width, height);
    }

    pub fn dispatch(
        &mut self,
        frame: &mut Frame,
        source: &TextureView,
        motion_vectors: &TextureView,
        profiler: &GpuProfiler,
    ) -> &TextureView {
        let bind_group = self.swap_bind_group(source, motion_vectors);
        let compute_x = frame.width().div_ceil(8);
        let compute_y = frame.height().div_ceil(8);

        let mut compute_pass = frame.encoder.begin_compute_pass(&ComputePassDescriptor {
            label: Some("Taa Resolve Pass"),
            timestamp_writes: None,
        });

        let mut compute_pass = profiler.scope("Taa Resolve Pass", &mut compute_pass);
        compute_pass.set_pipeline(&self.pipeline.acquire());
        compute_pass.set_bind_group(0, &bind_group, &[]);
        compute_pass.dispatch_workgroups(compute_x, compute_y, 1);

        if self.write_b {
            &self.history_b.output_view
        } else {
            &self.history_a.output_view
        }
    }

    fn swap_bind_group(&mut self, source: &TextureView, motion_vectors: &TextureView) -> BindGroup {
        self.write_b = !self.write_b;
        let (read_view, write_view) = if self.write_b {
            (&self.history_a.output_view, &self.history_b.output_view)
        } else {
            (&self.history_b.output_view, &self.history_a.output_view)
        };

        group(
            &self.context,
            "Taa",
            &self.bind_group_layout,
            [
                BindingResource::TextureView(source),
                BindingResource::TextureView(motion_vectors),
                BindingResource::TextureView(read_view),
                BindingResource::TextureView(write_view),
                BindingResource::Sampler(&self.sampler),
            ],
        )
    }
}
