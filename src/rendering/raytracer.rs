use crate::rendering::atlas::Atlas;
use crate::rendering::bind::{group, layout, storage_texture_2d};
use crate::rendering::context::RenderContext;
use crate::rendering::display::Frame;
use crate::rendering::pipeline::HotReloadPipeline;
use crate::rendering::render_texture::RenderTexture;
use crate::world::render::world_renderer::WorldRenderer;
use wgpu::{
    BindGroup, BindGroupLayout, BindingResource, ComputePassDescriptor, ComputePipeline,
    ShaderStages, StorageTextureAccess,
};
use wgpu_profiler::GpuProfiler;

pub struct Raytracer {
    context: RenderContext,
    pipeline: HotReloadPipeline<ComputePipeline>,
    bind_group_layout: BindGroupLayout,
    bind_group: BindGroup,
    output_width: u32,
    output_height: u32,
}

impl Raytracer {
    pub fn new(
        context: RenderContext,
        output: &RenderTexture,
        camera_layout: &BindGroupLayout,
        world_layout: &BindGroupLayout,
        atlas: &Atlas,
    ) -> anyhow::Result<Self> {
        let bind_group_layout = layout(
            &context,
            "Raytracer",
            ShaderStages::COMPUTE,
            [storage_texture_2d(
                RenderTexture::FORMAT,
                StorageTextureAccess::WriteOnly,
            )],
        );

        let bind_group = group(
            &context,
            "Raytracer",
            &bind_group_layout,
            [BindingResource::TextureView(&output.output_view)],
        );
        let pipeline = HotReloadPipeline::new(
            &context,
            "raytracer",
            &[
                world_layout,
                camera_layout,
                atlas.layout(),
                &bind_group_layout,
            ],
            (),
        )?;

        Ok(Self {
            context,
            pipeline,
            bind_group_layout,
            bind_group,
            output_width: output.width,
            output_height: output.height,
        })
    }

    pub fn resize(&mut self, output: &RenderTexture) {
        self.bind_group = group(
            &self.context,
            "Raytracer",
            &self.bind_group_layout,
            [BindingResource::TextureView(&output.output_view)],
        );
        self.output_width = output.width;
        self.output_height = output.height;
    }

    pub fn raytrace_pass(
        &self,
        frame: &mut Frame,
        camera: &BindGroup,
        world_renderer: &WorldRenderer,
        atlas: &Atlas,
        profiler: &GpuProfiler,
    ) -> anyhow::Result<()> {
        let mut compute_pass = frame.encoder.begin_compute_pass(&ComputePassDescriptor {
            label: Some("Raytracer Compute Pass"),
            timestamp_writes: None,
        });

        let mut compute_pass = profiler.scope("Raytracing", &mut compute_pass);
        compute_pass.set_pipeline(&*self.pipeline.acquire()?);
        compute_pass.set_bind_group(0, world_renderer.bind_group(), &[]);
        compute_pass.set_bind_group(1, camera, &[]);
        compute_pass.set_bind_group(2, atlas.bind_group(), &[]);
        compute_pass.set_bind_group(3, &self.bind_group, &[]);
        compute_pass.dispatch_workgroups(
            self.output_width.div_ceil(16),
            self.output_height.div_ceil(16),
            1,
        );

        Ok(())
    }
}
