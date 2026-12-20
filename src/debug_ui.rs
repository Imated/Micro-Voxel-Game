use anyhow::anyhow;
use ash::vk::{
    MemoryHeapFlags, PhysicalDevice, PhysicalDeviceMemoryBudgetPropertiesEXT,
    PhysicalDeviceMemoryProperties2,
};
use dear_imgui_reflect::ImGuiReflectExt;
use dear_imgui_rs::{Condition, ImColor32, StyleVar, WindowFlags};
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

    pub const fn update(&mut self, delta_time: f32) {
        self.delta_time = delta_time;
    }

    pub fn draw(
        &mut self,
        frame: &mut Frame,
        gui: &mut GuiRenderer,
        speed: &mut f32,
    ) -> anyhow::Result<()> {
        self.update_vram_stats()?;
        self.render_gui(self.delta_time, frame, gui, speed)?;
        self.profiler.resolve_queries(&mut frame.encoder);
        Ok(())
    }

    fn render_gui(
        &self,
        delta_time: f32,
        frame: &mut Frame,
        gui: &mut GuiRenderer,
        speed: &mut f32,
    ) -> anyhow::Result<()> {
        gui.draw(frame, &self.profiler, |ui, _session| {
            ui.window("Debug")
                .position([8.0, 8.0], Condition::FirstUseEver)
                .flags(
                    WindowFlags::NO_TITLE_BAR
                        | WindowFlags::NO_RESIZE
                        | WindowFlags::NO_COLLAPSE
                        | WindowFlags::ALWAYS_AUTO_RESIZE,
                )
                .build(|| {
                    let total: f32 = self.profiled_passes.iter().map(|(_, t)| *t).sum();
                    let bar_width = 240.0;

                    ui.text(format!("FPS: {:.2}", 1.0 / delta_time));
                    ui.text(format!("GPU FPS: {:.2}", 1.0 / (total / 1000.0)));
                    ui.text(format!("Frame time: {:?}ms", delta_time * 1000.0));
                    ui.separator();

                    let spacing_token = ui.push_style_var(StyleVar::ItemSpacing([
                        2.0,
                        ui.clone_style().item_spacing()[1],
                    ]));
                    let height = 40.0;
                    for (i, (name, time)) in self.profiled_passes.iter().enumerate() {
                        if i > 0 {
                            ui.same_line();
                        }

                        let fraction = if total > 0.0 { *time / total } else { 0.0 };
                        let box_width = (bar_width * fraction).max(40.0);

                        let min = ui.cursor_screen_pos();
                        let max = [min[0] + box_width, min[1] + height];
                        ui.dummy([box_width, height]);

                        let center = [min[0].midpoint(max[0]), min[1].midpoint(max[1])];
                        let time_text = format!("{time:.2} ms");
                        let label_size = ui.calc_text_size(name);
                        let time_font_size = ui.current_font_size() * 0.75;
                        let time_size = ui.with_font_and_size(None, time_font_size, || {
                            ui.calc_text_size(&time_text)
                        });

                        ui.with_window_draw_list(|draw_list| {
                            draw_list
                                .add_rect(min, max, ImColor32::from_rgb(220, 90, 90))
                                .filled(true)
                                .rounding(3.0)
                                .build();
                            draw_list.add_text(
                                [
                                    label_size[0].mul_add(-0.5, center[0]),
                                    label_size[1].mul_add(-0.5, center[1] - 7.0),
                                ],
                                ImColor32::BLACK,
                                name,
                            );
                            draw_list.add_text_with_font(
                                ui.current_font(),
                                time_font_size,
                                [
                                    time_size[0].mul_add(-0.5, center[0]),
                                    time_size[1].mul_add(-0.5, center[1] + 7.0),
                                ],
                                ImColor32::BLACK,
                                &time_text,
                                0.0,
                                None,
                            );
                        });
                    }
                    spacing_token.pop();
                    ui.separator();

                    ui.text("VRAM usage:");
                    let (usage, budget) = self.vram_stats;
                    let max_width = 340.0;
                    let bar_height = 30.0;
                    let filled_width = (max_width * (usage as f32 / budget as f32)).max(10.0);

                    let min = ui.cursor_screen_pos();
                    let filled_max = [min[0] + filled_width, min[1] + bar_height];
                    let background_max = [min[0] + max_width, min[1] + bar_height];
                    ui.dummy([max_width, bar_height]);

                    let vram_text = format!(
                        "{} / {}",
                        humanize_bytes_binary!(usage),
                        humanize_bytes_binary!(budget),
                    );
                    let text_size = ui.calc_text_size(&vram_text);
                    let text_pos = [
                        (min[0] + background_max[0] - text_size[0]) * 0.5,
                        (min[1] + background_max[1] - text_size[1]) * 0.5,
                    ];

                    ui.with_window_draw_list(|draw_list| {
                        draw_list
                            .add_rect(min, background_max, ImColor32::from_rgba(0, 0, 0, 125))
                            .filled(true)
                            .rounding(3.0)
                            .build();
                        draw_list
                            .add_rect(min, filled_max, ImColor32::from_rgb(220, 90, 90))
                            .filled(true)
                            .rounding(3.0)
                            .build();
                        draw_list.add_text(text_pos, ImColor32::WHITE, &vram_text);
                    });
                    ui.slider("Speeeed", speed, 0.0, 500.0);
                });
        })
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
