use wgpu::{BindGroup, BindGroupLayout, ShaderStages};

use crate::{
    ecs::components::TransformUniform,
    rendering::{
        bind::{group, layout},
        buffer::TypedBuffer,
        context::RenderContext,
    },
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
        let layout = layout(
            context,
            "Camera",
            ShaderStages::COMPUTE,
            [buffer.binding_type()],
        );
        let bind_group = group(context, "Camera", &layout, [buffer.binding()]);

        Self {
            buffer,
            layout,
            bind_group,
        }
    }

    #[must_use]
    pub const fn layout(&self) -> &BindGroupLayout {
        &self.layout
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
