use bytemuck::{Pod, Zeroable};
use glam::Vec4;
use wgpu::{BindGroup, BindGroupLayout, ShaderStages};

use crate::{
    ecs::components::{PointLight, Transform},
    rendering::{
        bind::{ShaderResource, group, layout},
        buffer::TypedArrayBuffer,
        context::RenderContext,
    },
};

#[repr(C)]
#[derive(Debug, Copy, Clone, Default, Pod, Zeroable)]
pub struct LightUniform {
    pub position_radius: Vec4,
    pub color_intensity: Vec4,
}

pub struct LightingManager {
    layout: BindGroupLayout,
    bind_group: BindGroup,
    light_buffer: TypedArrayBuffer<LightUniform>,
    context: RenderContext,
    dirty: bool,
}

impl LightingManager {
    pub fn new(context: RenderContext) -> Self {
        let light_buffer = TypedArrayBuffer::with_capacity_storage(context.clone(), 1 << 2);

        let bind_group_layout = layout(
            &context,
            "Lighting",
            ShaderStages::COMPUTE,
            [light_buffer.binding_type()],
        );

        let bind_group = group(
            &context,
            "Lighting",
            &bind_group_layout,
            [light_buffer.binding()],
        );

        Self {
            layout: bind_group_layout,
            bind_group,
            light_buffer,
            context,
            dirty: true,
        }
    }

    pub fn update_light_sources(&mut self, entity_world: &hecs::World) {
        if !self.dirty {
            return;
        }
        self.dirty = false;

        let mut lights: Vec<LightUniform> = entity_world
            .query::<(&Transform, &PointLight)>()
            .iter()
            .map(|(transform, light)| LightUniform {
                position_radius: transform.position.extend(light.radius),
                color_intensity: light.color.extend(light.intensity),
            })
            .collect();

        let cap = self.light_buffer.capacity().max(lights.len());
        lights.resize(cap, LightUniform::default());

        if self.light_buffer.update(&lights) {
            self.bind_group = group(
                &self.context,
                "Lighting",
                &self.layout,
                [self.light_buffer.binding()],
            );
        }
    }
}

impl ShaderResource for LightingManager {
    fn layout(&self) -> &BindGroupLayout {
        &self.layout
    }

    fn bind_group(&self) -> &BindGroup {
        &self.bind_group
    }
}
