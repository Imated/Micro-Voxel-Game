use std::{num::NonZeroU32, sync::Arc};

use wgpu::{BindGroup, BindGroupLayout};
use wgpu_profiler::GpuProfiler;
use winit::window::Window;

use crate::{
    rendering::{
        blit::Blitter,
        context::RenderContext,
        display::{Display, Frame},
        gui::GuiRenderer,
        lighting::LightingManager,
        raytracer::Raytracer,
        render_texture::RenderTexture,
    },
    world::render::world_renderer::WorldRenderer,
};
pub mod bind;
pub mod blit;
pub mod buffer;
pub mod context;
pub mod display;
pub mod gui;
pub mod lighting;
pub mod pipeline;
pub mod raytracer;
pub mod render_texture;

pub struct Renderer {
    context: RenderContext,
    display: Display,
    lighting: LightingManager,
    raytracer: Raytracer,
    blitter: Blitter,
    output: RenderTexture,
    gui: GuiRenderer,
    window: Arc<Window>,
}

impl Renderer {
    pub fn new(
        context: RenderContext,
        window: Arc<Window>,
        camera_layout: &BindGroupLayout,
        world_layout: &BindGroupLayout,
    ) -> anyhow::Result<Self> {
        let display = Display::new(context.clone(), &window)?;
        let output = RenderTexture::new(
            &context,
            window.inner_size().width,
            window.inner_size().height,
        );
        let lighting = LightingManager::new(context.clone());
        let raytracer = Raytracer::new(
            context.clone(),
            &output,
            camera_layout,
            world_layout,
            lighting.bind_group_layout(),
        )?;
        let blitter = Blitter::new(context.clone(), &output, display.surface_format())?;
        let gui = GuiRenderer::new(context.clone(), window.clone(), display.surface_format());

        Ok(Self {
            context,
            display,
            lighting,
            raytracer,
            blitter,
            output,
            gui,
            window,
        })
    }

    pub fn begin_frame(&self) -> Option<Frame> {
        self.display.acquire_frame()
    }

    pub fn update(&mut self, entity_world: &hecs::World) {
        self.lighting.update_light_sources(entity_world);
    }

    pub fn draw(
        &self,
        frame: &mut Frame,
        world_renderer: &WorldRenderer,
        camera: &BindGroup,
        profiler: &GpuProfiler,
    ) -> anyhow::Result<()> {
        self.raytracer.raytrace_pass(
            frame,
            camera,
            world_renderer,
            self.lighting.bind_group(),
            profiler,
        )?;
        self.blitter.blit(frame, profiler)?;
        Ok(())
    }

    pub fn present(&self, frame: Frame) {
        self.gui.egui().request_repaint();
        self.window.pre_present_notify();
        self.context.queue.submit([frame.encoder.finish()]);
        self.context.queue.present(frame.surface_texture);
    }

    pub fn resize(&mut self, width: NonZeroU32, height: NonZeroU32) {
        self.output = RenderTexture::new(&self.context, width.get(), height.get());
        self.display.resize(width, height);
        self.raytracer.resize(&self.output);
        self.blitter.resize(&self.output.output_view);
    }

    pub const fn gui(&mut self) -> &mut GuiRenderer {
        &mut self.gui
    }

    pub const fn context(&self) -> &RenderContext {
        &self.context
    }
}
