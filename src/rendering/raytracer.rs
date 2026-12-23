use crate::rendering::bind::{SceneBindings, group, layout, storage_texture_2d};
use crate::rendering::context::RenderContext;
use crate::rendering::display::Frame;
use crate::rendering::pipeline::HotReloadPipeline;
use crate::rendering::render_texture::RenderTexture;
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
        scene: &SceneBindings<'_>,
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

        let mut layouts = scene.layouts();
        layouts.push(&bind_group_layout);
        let pipeline = HotReloadPipeline::new(&context, "raytracer", &layouts, ())?;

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
        scene: &SceneBindings<'_>,
        profiler: &GpuProfiler,
    ) -> anyhow::Result<()> {
        let mut compute_pass = frame.encoder.begin_compute_pass(&ComputePassDescriptor {
            label: Some("Raytracer Compute Pass"),
            timestamp_writes: None,
        });

        let mut compute_pass = profiler.scope("Raytracing", &mut compute_pass);
        compute_pass.set_pipeline(&*self.pipeline.acquire()?);
        scene.bind(&mut compute_pass);
        compute_pass.set_bind_group(SceneBindings::COUNT, &self.bind_group, &[]);
        compute_pass.dispatch_workgroups(
            self.output_width.div_ceil(8),
            self.output_height.div_ceil(8),
            1,
        );

        Ok(())
    }
}
