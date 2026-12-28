use crate::rendering::context::RenderContext;
use anyhow::anyhow;
use ash::{
    Instance,
    vk::{
        MemoryHeapFlags, PhysicalDevice, PhysicalDeviceMemoryBudgetPropertiesEXT,
        PhysicalDeviceMemoryProperties2,
    },
};
use std::time::{Duration, Instant};
use wgpu::{Backend, wgc::api::Vulkan};

pub struct VulkanStats {
    vk_physical_device: PhysicalDevice,
    vk_instance: Instance,
}

impl VulkanStats {
    pub fn new(context: &RenderContext) -> anyhow::Result<Self> {
        let vk_instance = unsafe {
            context
                .instance
                .as_hal::<Vulkan>()
                .ok_or_else(|| anyhow!("Vulkan not in use!"))?
                .shared_instance()
                .raw_instance()
                .clone()
        };

        let vk_physical_device = unsafe {
            context
                .adapter
                .as_hal::<Vulkan>()
                .ok_or_else(|| anyhow!("Vulkan not in use!"))?
                .raw_physical_device()
        };

        Ok(Self {
            vk_physical_device,
            vk_instance,
        })
    }

    pub fn vram(&self) -> (f64, f64) {
        let mut memory_budget_properties = PhysicalDeviceMemoryBudgetPropertiesEXT::default();
        let mut memory_properties =
            PhysicalDeviceMemoryProperties2::default().push_next(&mut memory_budget_properties);

        unsafe {
            self.vk_instance.get_physical_device_memory_properties2(
                self.vk_physical_device,
                &mut memory_properties,
            );
        };

        memory_properties
            .memory_properties
            .memory_heaps
            .iter()
            .enumerate()
            .find(|(_, heap)| heap.flags.contains(MemoryHeapFlags::DEVICE_LOCAL))
            .map_or((f64::NAN, f64::NAN), |(i, _)| {
                (
                    memory_budget_properties.heap_usage[i] as f64,
                    memory_budget_properties.heap_budget[i] as f64,
                )
            })
    }
}

pub enum GraphicsStats {
    Vulkan(VulkanStats),
    Unsupported,
}

impl GraphicsStats {
    fn new(context: &RenderContext) -> Self {
        match context.adapter.get_info().backend {
            Backend::Vulkan => VulkanStats::new(context).map_or(Self::Unsupported, Self::Vulkan),
            _ => Self::Unsupported,
        }
    }

    pub fn vram(&self) -> (f64, f64) {
        match self {
            Self::Vulkan(v) => v.vram(),
            Self::Unsupported => (f64::NAN, f64::NAN),
        }
    }
}

pub struct VramStats {
    graphics_stats: GraphicsStats,
    vram_last_query: Instant,
    vram_last: (f64, f64),
}

impl VramStats {
    const VRAM_QUERY_INTERVAL: Duration = Duration::from_millis(250);

    pub fn new(context: &RenderContext) -> Self {
        let graphics_stats = GraphicsStats::new(context);
        Self {
            vram_last_query: Instant::now(),
            vram_last: (f64::NAN, f64::NAN),
            graphics_stats,
        }
    }

    pub fn vram(&mut self) -> (f64, f64) {
        if self.vram_last_query.elapsed() < Self::VRAM_QUERY_INTERVAL {
            return self.vram_last;
        }
        self.vram_last_query = Instant::now();

        let vram = self.graphics_stats.vram();
        self.vram_last = vram;
        vram
    }
}
