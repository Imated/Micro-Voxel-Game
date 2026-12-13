use crate::camera::Camera;
use crate::camera::player_camera_binding;
use crate::rendering::atlas::Atlas;
use crate::rendering::context::RenderContext;
use crate::rendering::display::Frame;
use crate::rendering::pipeline::HotReloadPipeline;
use crate::rendering::render_texture::RenderTexture;
use crate::world::render::world_renderer::WorldRenderer;
use anyhow::Context;
use wgpu::{
    BindGroup, BindGroupDescriptor, BindGroupEntry, BindGroupLayout, BindGroupLayoutDescriptor,
    BindGroupLayoutEntry, BindingResource, BindingType, ComputePassDescriptor, ComputePipeline,
    PipelineLayoutDescriptor, ShaderStages, StorageTextureAccess, TextureView,
    TextureViewDimension,
};
use wgpu_profiler::GpuProfiler;

pub struct Renderer {
    context: RenderContext,
    pipeline: HotReloadPipeline<ComputePipeline>,
    bind_group_layout: BindGroupLayout,
    bind_group: BindGroup,
}

impl Renderer {
    pub fn new(
        context: RenderContext,
        output: &RenderTexture,
        camera: &Camera,
        world_renderer: &WorldRenderer,
        atlas: &Atlas,
    ) -> anyhow::Result<Self> {
        let bind_group_layout =
            context
                .device
                .create_bind_group_layout(&BindGroupLayoutDescriptor {
                    label: Some("Raytracer Bind Group Layout"),
                    entries: &[BindGroupLayoutEntry {
                        binding: 0,
                        visibility: ShaderStages::COMPUTE,
                        ty: BindingType::StorageTexture {
                            access: StorageTextureAccess::WriteOnly,
                            format: RenderTexture::FORMAT,
                            view_dimension: TextureViewDimension::D2,
                        },
                        count: None,
                    }],
                });

        let bind_group = Self::create_bind_group(&context, &bind_group_layout, &output.output_view);
        let layout = context
            .device
            .create_pipeline_layout(&PipelineLayoutDescriptor {
                label: Some("Raytracing Pipeline Layout"),
                bind_group_layouts: &[
                    Some(world_renderer.layout()),
                    Some(&camera.get_layout()),
                    Some(atlas.layout()),
                    Some(&bind_group_layout),
                ],
                immediate_size: 0,
            });
        let pipeline = HotReloadPipeline::new(&context, layout, "raytracer")?;

        Ok(Self {
            context,
            pipeline,
            bind_group_layout,
            bind_group,
        })
    }

    pub fn resize(&mut self, output_view: &TextureView) {
        self.bind_group =
            Self::create_bind_group(&self.context, &self.bind_group_layout, output_view);
    }

    pub fn raytrace_pass(
        &self,
        frame: &mut Frame,
        output: &RenderTexture,
        entity_world: &hecs::World,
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
        compute_pass.set_bind_group(
            1,
            &player_camera_binding(entity_world).context("No player exists :c")?,
            &[],
        );
        compute_pass.set_bind_group(2, atlas.bind_group(), &[]);
        compute_pass.set_bind_group(3, &self.bind_group, &[]);
        compute_pass.dispatch_workgroups(output.width.div_ceil(16), output.height.div_ceil(16), 1);

        Ok(())
    }

    fn create_bind_group(
        context: &RenderContext,
        layout: &BindGroupLayout,
        output_view: &TextureView,
    ) -> BindGroup {
        context.device.create_bind_group(&BindGroupDescriptor {
            label: Some("Raytracer Bind Group"),
            layout,
            entries: &[BindGroupEntry {
                binding: 0,
                resource: BindingResource::TextureView(output_view),
            }],
        })
    }
}
