use hecs::With;
use tracing::warn;
use wgpu::{BindGroup, BindGroupLayout, ShaderStages};

use crate::{
    ecs::components::{Camera, Transform, TransformUniform},
    rendering::{
        bind::{ShaderResource, group, layout},
        buffer::TypedBuffer,
        context::RenderContext,
    },
};

pub struct CameraManager {
    layout: BindGroupLayout,
    bind_group: BindGroup,
    camera_buffer: TypedBuffer<TransformUniform>,
}

impl CameraManager {
    pub fn new(context: &RenderContext) -> Self {
        let camera_buffer = TypedBuffer::new_uniform(context.clone(), TransformUniform::default());

        let layout = layout(
            context,
            "Camera",
            ShaderStages::COMPUTE,
            [camera_buffer.binding_type()],
        );

        let bind_group = group(context, "Camera", &layout, [camera_buffer.binding()]);

        Self {
            layout,
            bind_group,
            camera_buffer,
        }
    }

    pub fn update(&self, entity_world: &hecs::World) {
        let Some(camera_transform) = entity_world
            .query::<With<&Transform, &Camera>>()
            .iter()
            .next()
            .map(Transform::transformation_uniform)
        else {
            warn!("No camera found!");
            return;
        };

        self.camera_buffer.update(camera_transform);
    }
}

impl ShaderResource for CameraManager {
    fn layout(&self) -> &BindGroupLayout {
        &self.layout
    }

    fn bind_group(&self) -> &BindGroup {
        &self.bind_group
    }
}
