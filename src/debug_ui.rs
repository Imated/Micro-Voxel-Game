use anyhow::anyhow;
use ash::vk::{
    MemoryHeapFlags, PhysicalDevice, PhysicalDeviceMemoryBudgetPropertiesEXT,
    PhysicalDeviceMemoryProperties2,
};
use egui::{Align2, Color32, FontId, RichText, Sense};
use egui::{Slider, vec2};
use humanize_bytes::humanize_bytes_binary;
use std::time::{Duration, Instant};
use wgpu::wgc::api::Vulkan;
use wgpu_profiler::{GpuProfiler, GpuProfilerSettings};

use crate::rendering::gui::GuiRenderer;
use crate::rendering::{context::RenderContext, display::Frame};

const VRAM_QUERY_INTERVAL: Duration = Duration::from_millis(250);

pub struct DebugUI {
    profiler: GpuProfiler,

    profiled_passes: [(&'static str, f32); 3],

    vk_physical_device: PhysicalDevice,
    vk_instance: ash::Instance,
    vram_stats: (u64, u64),
    vram_last_query: Instant,

    delta_time: f32,
}

impl DebugUI {
    pub fn new(context: &RenderContext) -> anyhow::Result<Self> {
        let profiler = GpuProfiler::new(
            &context.device,
            GpuProfilerSettings {
                enable_timer_queries: true,
                enable_debug_groups: false,
                max_num_pending_frames: 2,
            },
        )?;

        let vk_instance = unsafe {
            context
                .instance
                .as_hal::<Vulkan>()
                .ok_or_else(|| {
                    anyhow!("Vulkan is not in use! Temporarily can only run in vulkan due to vram stats.")
                })?
                .shared_instance()
                .raw_instance()
                .clone()
        };

        let vk_physical_device = unsafe {
            context
                .adapter
                .as_hal::<Vulkan>()
                .ok_or_else(|| anyhow!("Adapter is not a Vulkan adapter"))?
                .raw_physical_device()
        };

        Ok(Self {
            profiler,
            profiled_passes: [("Raytracing", 0.0), ("Blit", 0.0), ("UI", 0.0)],
            vk_physical_device,
            vram_stats: (1, 1),
            vram_last_query: Instant::now(),
            vk_instance,
            delta_time: 0.0,
        })
    }

    pub fn update(&mut self, delta_time: f32) {
        self.delta_time = delta_time;
    }

    pub fn draw(
        &mut self,
        frame: &mut Frame,
        gui: &mut GuiRenderer,
        speed: &mut f32,
    ) -> anyhow::Result<()> {
        self.update_vram_stats()?;
        self.render_gui(self.delta_time, frame, gui, speed);
        self.profiler.resolve_queries(&mut frame.encoder);
        Ok(())
    }

    fn render_gui(
        &self,
        delta_time: f32,
        frame: &mut Frame,
        gui: &mut GuiRenderer,
        speed: &mut f32,
    ) {
        gui.run(frame, &self.profiler, |ui| {
            ui.style_mut().animation_time = 0.0;

            egui::Window::new("Debug")
                .anchor(Align2::LEFT_TOP, vec2(8.0, 8.0))
                .resizable(false)
                .collapsible(false)
                .title_bar(false)
                .show(ui, |ui| {
                    let total: f32 = self.profiled_passes.iter().map(|(_, t)| *t).sum();
                    let bar_width = 240.0;

                    ui.label(
                        RichText::new(format!("FPS: {}", 1.0 / delta_time))
                            .heading()
                            .strong()
                            .monospace(),
                    );
                    ui.label(
                        RichText::new(format!("GPU FPS: {}", 1.0 / (total / 1000.0)))
                            .heading()
                            .strong()
                            .monospace(),
                    );
                    ui.label(
                        RichText::new(format!("Frame time: {:?}ms", delta_time * 1000.0))
                            .heading()
                            .strong()
                            .monospace(),
                    );
                    ui.separator();

                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        for (name, time) in self.profiled_passes {
                            let fraction = if total > 0.0 { time / total } else { 0.0 };
                            let box_width = (bar_width * fraction).max(40.0);
                            let (rect, _) =
                                ui.allocate_exact_size(vec2(box_width, 40.0), Sense::empty());
                            ui.painter()
                                .rect_filled(rect, 3.0, Color32::from_rgb(220, 90, 90));
                            ui.painter().text(
                                rect.center() - vec2(0.0, 7.0),
                                Align2::CENTER_CENTER,
                                name,
                                FontId::proportional(11.0),
                                Color32::BLACK,
                            );
                            ui.painter().text(
                                rect.center() + vec2(0.0, 7.0),
                                Align2::CENTER_CENTER,
                                format!("{time:.2} ms"),
                                FontId::proportional(10.0),
                                Color32::BLACK,
                            );
                        }
                    });
                    ui.separator();
                    ui.label(RichText::new("VRAM usage:").heading().strong().monospace());
                    ui.indent(67, |ui| {
                        let (usage, budget) = self.vram_stats;
                        let max_width = 340.0;
                        let (filled_rect, _) = ui.allocate_exact_size(
                            vec2((max_width * (usage as f32 / budget as f32)).max(10.0), 30.0),
                            Sense::empty(),
                        );
                        let background_rect = filled_rect.with_max_x(max_width);
                        ui.painter().rect_filled(
                            background_rect,
                            3.0,
                            Color32::from_black_alpha(125),
                        );
                        ui.painter()
                            .rect_filled(filled_rect, 3.0, Color32::from_rgb(220, 90, 90));
                        let vram_text = &format!(
                            "{} / {}",
                            humanize_bytes_binary!(usage),
                            humanize_bytes_binary!(budget),
                        );
                        ui.painter().text(
                            background_rect.center(),
                            Align2::CENTER_CENTER,
                            vram_text,
                            FontId::monospace(13.0),
                            Color32::WHITE,
                        );
                    });
                    ui.add(Slider::new(speed, 0.0..=500.0).text("Speeeed"));
                });
        });
    }

    fn update_vram_stats(&mut self) -> anyhow::Result<()> {
        if self.vram_last_query.elapsed() < VRAM_QUERY_INTERVAL {
            return Ok(());
        }
        self.vram_last_query = Instant::now();

        let mut memory_budget_properties = PhysicalDeviceMemoryBudgetPropertiesEXT::default();
        let mut memory_properties =
            PhysicalDeviceMemoryProperties2::default().push_next(&mut memory_budget_properties);

        unsafe {
            self.vk_instance.get_physical_device_memory_properties2(
                self.vk_physical_device,
                &mut memory_properties,
            );
        };

        self.vram_stats = memory_properties
            .memory_properties
            .memory_heaps
            .iter()
            .enumerate()
            .find(|(_, heap)| heap.flags.contains(MemoryHeapFlags::DEVICE_LOCAL))
            .map(|(i, _)| {
                (
                    memory_budget_properties.heap_usage[i],
                    memory_budget_properties.heap_budget[i],
                )
            })
            .ok_or_else(|| anyhow!("No device local memory heap found"))?;

        Ok(())
    }

    pub fn end_frame(&mut self, context: &RenderContext) -> anyhow::Result<()> {
        self.profiler.end_frame()?;

        if let Some(profiling_data) = self
            .profiler
            .process_finished_frame(context.queue.get_timestamp_period())
        {
            for (i, profiling_pass) in profiling_data.iter().enumerate() {
                let time = profiling_pass.time.as_ref().unwrap_or(&(0.0..0.0));
                self.profiled_passes[i].1 = ((time.end - time.start) * 1000.0) as f32;
            }
        }

        Ok(())
    }

    pub const fn profiler(&mut self) -> &mut GpuProfiler {
        &mut self.profiler
    }
}
