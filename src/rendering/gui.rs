use std::sync::Arc;

use dear_imgui_reflect::ReflectSession;
use dear_imgui_rs::{ConfigFlags, Context, FontConfig, FontSource, Ui};
use dear_imgui_wgpu::{FramebufferExtent, WgpuInitInfo, WgpuRenderer};
use dear_imgui_winit::{WinitEventOutcome, WinitPlatform};
use wgpu::{
    LoadOp, Operations, RenderPassColorAttachment, RenderPassDescriptor, StoreOp, TextureFormat,
};
use wgpu_profiler::GpuProfiler;
use winit::{event::WindowEvent, window::Window};

use crate::rendering::{context::RenderContext, display::Frame};

pub struct GuiRenderer {
    imgui: Context,
    renderer: WgpuRenderer,
    session: ReflectSession,
    platform: WinitPlatform,
    window: Arc<Window>,
}

impl GuiRenderer {
    pub fn new(
        context: &RenderContext,
        window: Arc<Window>,
        format: TextureFormat,
    ) -> anyhow::Result<Self> {
        let mut imgui = Context::create();
        let mut platform = WinitPlatform::new(&mut imgui)?;
        platform.attach_window(
            window.clone(),
            dear_imgui_winit::HiDpiMode::Default,
            &mut imgui,
        )?;

        imgui
            .font_atlas()
            .try_add_font(&[FontSource::ttf_bytes(include_bytes!(
                "../../res/fonts/NotoSans-Bold.ttf"
            ))
            .with_config(FontConfig::new().size_pixels(15.0))])?;
        imgui.style_mut().set_font_size_base(15.0);
        imgui.style_mut().set_window_rounding(8.0);

        let init_info = WgpuInitInfo::new(context.device.clone(), context.queue.clone(), format);
        let renderer = WgpuRenderer::new(init_info, &mut imgui)?;

        let reflect_session = ReflectSession::default();

        Ok(Self {
            imgui,
            renderer,
            session: reflect_session,
            window,
            platform,
        })
    }

    pub fn on_event(&mut self, event: &WindowEvent) -> anyhow::Result<WinitEventOutcome> {
        anyhow::Context::context(
            self.platform
                .handle_window_event(&mut self.imgui, self.window.id(), event),
            "Winit Platform Error!",
        )
    }

    pub fn set_mouse_enabled(&mut self, enabled: bool) {
        let io = self.imgui.io_mut();
        let mut flags = io.config_flags();
        flags.set(ConfigFlags::NO_MOUSE, !enabled);
        io.set_config_flags(flags);
    }

    pub fn draw(
        &mut self,
        frame: &mut Frame,
        profiler: &GpuProfiler,
        mut ui_functions: impl FnMut(&Ui, &mut ReflectSession),
    ) -> anyhow::Result<()> {
        let window = self.window.clone();
        self.platform.prepare_frame(&mut self.imgui, &window)?;
        let ui = self.imgui.frame();
        ui_functions(ui, &mut self.session);
        self.platform.prepare_render(ui, &window)?;

        let draw_data = self.imgui.render(self.renderer.renderer_consumer()?);
        let extent = FramebufferExtent::from_texture(&frame.surface_texture.texture);

        let mut render_pass = frame
            .encoder
            .begin_render_pass(&RenderPassDescriptor {
                label: Some("Dear ImGUI Pass"),
                color_attachments: &[Some(RenderPassColorAttachment {
                    view: &frame.surface_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: Operations {
                        load: LoadOp::Load,
                        store: StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            })
            .forget_lifetime();

        let mut render_pass = profiler.scope("UI", &mut render_pass);
        self.renderer.render(draw_data, &mut render_pass, extent)?;

        Ok(())
    }
}
