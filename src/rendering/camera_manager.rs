use bytemuck::{Pod, Zeroable};
use glam::{Vec4, vec4};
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

#[repr(C)]
#[derive(Debug, Copy, Clone, Default, Pod, Zeroable)]
pub struct CameraUniform {
    pub transform: TransformUniform,
    pub fov: Vec4,
}

pub struct CameraManager {
    layout: BindGroupLayout,
    bind_group: BindGroup,
    camera_buffer: TypedBuffer<CameraUniform>,
}

impl CameraManager {
    pub fn new(context: &RenderContext) -> Self {
        let camera_buffer = TypedBuffer::new_uniform(context.clone(), CameraUniform::default());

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
        let Some((camera_transform, camera)) = entity_world
            .query::<(&Transform, &Camera)>()
            .iter()
            .next()
            .map(|(t, c)| (t.transformation_uniform(), *c))
        else {
            warn!("No camera found!");
            return;
        };

        self.camera_buffer.update(CameraUniform {
            transform: camera_transform,
            fov: vec4(camera.fov, 0.0, 0.0, 0.0),
        });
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
