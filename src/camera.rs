use wgpu::{
    BindGroup, BindGroupDescriptor, BindGroupLayout, BindGroupLayoutDescriptor, ShaderStages,
};

use crate::{
    ecs::components::TransformUniform,
    rendering::{buffer::TypedBuffer, context::RenderContext},
};

#[derive(Debug)]
pub struct Camera {
    pub buffer: TypedBuffer<TransformUniform>,
    pub layout: BindGroupLayout,
    pub bind_group: BindGroup,
}

impl Camera {
    #[must_use]
    pub fn new(context: &RenderContext) -> Self {
        let buffer = TypedBuffer::new_uniform(context.clone(), TransformUniform::default());
        let layout = context
            .device
            .create_bind_group_layout(&BindGroupLayoutDescriptor {
                label: Some("Camera Bind Group Layout"),
                entries: &[buffer.as_layout_entry(0, ShaderStages::COMPUTE)],
            });
        let bind_group = context.device.create_bind_group(&BindGroupDescriptor {
            label: Some("Camera Bind Group"),
            layout: &layout,
            entries: &[buffer.as_bind_group_entry(0)],
        });

        Self {
            buffer,
            layout,
            bind_group,
        }
    }

    #[must_use]
    pub fn get_layout(&self) -> BindGroupLayout {
        self.layout.clone()
    }

    #[must_use]
    pub const fn get_bind_group(&self) -> &BindGroup {
        &self.bind_group
    }
}

pub fn player_camera_binding(entity_world: &hecs::World) -> Option<BindGroup> {
    if let Some(camera) = entity_world.query::<&Camera>().iter().next() {
        return Some(camera.get_bind_group().clone()); // there shgould only be one
    }
    None
}
