use bytemuck::{Pod, Zeroable};
use glam::{Vec2, vec2};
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
    pub prev_transform: TransformUniform,
    pub fov: f32,
    pub prev_fov: f32,
    pub jitter: Vec2,
}

pub struct CameraManager {
    layout: BindGroupLayout,
    bind_group: BindGroup,
    camera_buffer: TypedBuffer<CameraUniform>,
    prev: Option<CameraUniform>,
    frame_index: u32,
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
            prev: None,
            frame_index: 0,
        }
    }

    pub fn update(&mut self, entity_world: &hecs::World) {
        let Some((camera_transform, camera)) = entity_world
            .query::<(&Transform, &Camera)>()
            .iter()
            .next()
            .map(|(t, c)| (t.transformation_uniform(), *c))
        else {
            warn!("No camera found!");
            return;
        };

        self.frame_index = self.frame_index.wrapping_add(1);
        let i = (self.frame_index % 16) + 1;
        let jitter = vec2(halton(i, 2), halton(i, 3)) - 0.5;

        let prev = self.prev.unwrap_or_else(|| CameraUniform {
            transform: camera_transform,
            fov: camera.fov,
            ..Default::default()
        });
        let uniform = CameraUniform {
            transform: camera_transform,
            prev_transform: prev.transform,
            fov: camera.fov,
            prev_fov: prev.fov,
            jitter,
        };

        self.camera_buffer.update(uniform);
        self.prev = Some(uniform);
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

fn halton(mut i: u32, base: u32) -> f32 {
    let mut f = 1.0;
    let mut r = 0.0;
    while i > 0 {
        f /= base as f32;
        r = f.mul_add((i % base) as f32, r);
        i /= base;
    }
    r
}
