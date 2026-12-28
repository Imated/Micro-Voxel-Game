use crate::{
    rendering::{
        bind::SceneBindings,
        blit::Blitter,
        camera_manager::CameraManager,
        cloud_manager::CloudManager,
        context::RenderContext,
        display::{Display, Frame},
        gui::GuiRenderer,
        lighting::LightingManager,
        raytracer::Raytracer,
        taa::TaaDispatcher,
    },
    world::{World, WorldEvent, render::world_renderer::WorldRenderer},
};
use dear_imgui_reflect::ReflectSession;
use dear_imgui_rs::Ui;
use std::{num::NonZeroU32, sync::Arc};
use wgpu_profiler::GpuProfiler;
use winit::window::Window;

pub mod bind;
pub mod blit;
pub mod buffer;
pub mod camera_manager;
pub mod cloud_manager;
pub mod context;
pub mod display;
pub mod gui;
pub mod lighting;
pub mod pipeline;
pub mod raytracer;
pub mod render_texture;
pub mod taa;

pub struct Renderer {
    context: RenderContext,
    display: Display,
    lighting: LightingManager,
    raytracer: Raytracer,
    world: WorldRenderer,
    camera_manager: CameraManager,
    blitter: Blitter,
    gui: GuiRenderer,
    window: Arc<Window>,
    cloud_manager: CloudManager,
    taa_dispatcher: TaaDispatcher,
}

impl Renderer {
    pub fn new(context: RenderContext, window: Arc<Window>) -> anyhow::Result<Self> {
        let display = Display::new(context.clone(), &window)?;
        let lighting = LightingManager::new(context.clone());
        let world = WorldRenderer::new(context.clone());
        let camera_manager = CameraManager::new(&context);
        let cloud_manager = CloudManager::new(&context);

        let (width, height) = (window.inner_size().width, window.inner_size().height);
        let raytracer = Raytracer::new(
            context.clone(),
            &SceneBindings {
                world: &world,
                camera: &camera_manager,
                lighting: &lighting,
                clouds: &cloud_manager,
            },
            width,
            height,
        )?;
        let taa_dispatcher = TaaDispatcher::new(context.clone(), width, height)?;
        let blitter = Blitter::new(context.clone(), display.surface_format())?;
        let gui = GuiRenderer::new(&context, window.clone(), display.surface_format())?;

        Ok(Self {
            context,
            display,
            lighting,
            raytracer,
            world,
            camera_manager,
            blitter,
            gui,
            window,
            cloud_manager,
            taa_dispatcher,
        })
    }

    pub fn begin_frame(&self) -> Option<Frame> {
        self.display.acquire_frame()
    }

    pub fn update(&mut self, entity_world: &hecs::World, world: &World, events: &[WorldEvent]) {
        self.camera_manager.update(entity_world);
        self.lighting.update_light_sources(entity_world);
        self.world.set_center(world.center());
        self.world.update_world_events(events);
        self.world.update();
    }

    pub fn draw(
        &mut self,
        frame: &mut Frame,
        profiler: &GpuProfiler,
        mut extra_ui: impl FnMut(&Ui, &mut ReflectSession),
    ) -> anyhow::Result<()> {
        let (rt_output, motion_vectors) = self.raytracer.raytrace_pass(
            frame,
            &SceneBindings {
                world: &self.world,
                camera: &self.camera_manager,
                lighting: &self.lighting,
                clouds: &self.cloud_manager,
            },
            profiler,
        );
        let taa_output = self
            .taa_dispatcher
            .dispatch(frame, rt_output, motion_vectors, profiler);
        self.blitter.blit(frame, profiler, taa_output);
        self.gui.draw(frame, profiler, |ui, session| {
            extra_ui(ui, session);
            self.lighting.build(ui, session);
        })?;

        Ok(())
    }

    pub fn present(&self, frame: Frame) {
        self.window.pre_present_notify();
        self.context.queue.submit([frame.encoder.finish()]);
        self.context.queue.present(frame.surface_texture);
    }

    pub fn resize(&mut self, width: NonZeroU32, height: NonZeroU32) {
        self.display.resize(width, height);
        self.raytracer.resize(width, height);
        self.taa_dispatcher.resize(width, height);
    }

    pub const fn gui(&mut self) -> &mut GuiRenderer {
        &mut self.gui
    }

    pub const fn context(&self) -> &RenderContext {
        &self.context
    }
}
