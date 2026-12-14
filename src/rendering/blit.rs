use wgpu::{
    BindGroup, BindGroupLayout, BindingResource, FilterMode, LoadOp, LoadOpDontCare, Operations,
    PipelineLayoutDescriptor, RenderPassColorAttachment, RenderPassDescriptor, RenderPipeline,
    Sampler, SamplerDescriptor, ShaderStages, StoreOp, TextureView,
};
use wgpu_profiler::GpuProfiler;

use crate::rendering::{
    bind::{group, layout, sampler, texture_2d},
    context::RenderContext,
    display::{Display, Frame},
    pipeline::HotReloadPipeline,
    render_texture::RenderTexture,
};

pub struct Blitter {
    context: RenderContext,
    pipeline: HotReloadPipeline<RenderPipeline>,
    sampler: Sampler,
    bind_group_layout: BindGroupLayout,
    bind_group: BindGroup,
}

impl Blitter {
    pub fn new(
        context: RenderContext,
        source: &RenderTexture,
        display: &Display,
    ) -> anyhow::Result<Self> {
        let bind_group_layout = layout(
            &context,
            "Blit",
            ShaderStages::FRAGMENT,
            [texture_2d(), sampler()],
        );

        let sampler = context.device.create_sampler(&SamplerDescriptor {
            label: Some("Blit Sampler"),
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            ..Default::default()
        });

        let bind_group = group(
            &context,
            "Blit",
            &bind_group_layout,
            [
                BindingResource::TextureView(&source.output_view),
                BindingResource::Sampler(&sampler),
            ],
        );

        let pipeline = HotReloadPipeline::new(
            &context,
            "blit",
            &[&bind_group_layout],
            display.surface_format(),
        )?;

        Ok(Self {
            context,
            pipeline,
            sampler,
            bind_group_layout,
            bind_group,
        })
    }

    pub fn resize(&mut self, source_view: &TextureView) {
        self.bind_group = group(
            &self.context,
            "Blit",
            &self.bind_group_layout,
            [
                BindingResource::TextureView(source_view),
                BindingResource::Sampler(&self.sampler),
            ],
        );
    }

    pub fn blit(&self, frame: &mut Frame, profiler: &GpuProfiler) -> anyhow::Result<()> {
        let mut render_pass = frame.encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("Blit Pass"),
            color_attachments: &[Some(RenderPassColorAttachment {
                view: &frame.surface_view,
                resolve_target: None,
                depth_slice: None,
                ops: Operations {
                    load: LoadOp::DontCare(unsafe { LoadOpDontCare::enabled() }),
                    store: StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            occlusion_query_set: None,
            timestamp_writes: None,
            multiview_mask: None,
        });

        let mut render_pass = profiler.scope("Blit", &mut render_pass);

        render_pass.set_pipeline(&*self.pipeline.acquire()?);
        render_pass.set_bind_group(0, &self.bind_group, &[]);
        render_pass.draw(0..3, 0..1);

        Ok(())
    }
}
