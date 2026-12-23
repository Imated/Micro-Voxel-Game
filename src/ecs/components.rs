use std::collections::HashSet;

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec2, Vec3, Vec4};
use rapier3d::{
    control::KinematicCharacterController, dynamics::RigidBodyHandle, geometry::ColliderHandle,
};
use winit::keyboard::KeyCode;

use crate::world::ChunkPos;

#[repr(C)]
#[derive(Debug, Copy, Clone, Default, Pod, Zeroable)]
pub struct TransformUniform {
    pub position: Vec4,
    pub rotation: Mat4,
}

#[derive(Debug, Clone, Copy)]
pub struct Transform {
    pub position: Vec3,
    pub rotation: Vec3,
}

impl Transform {
    pub fn forward(&self) -> Vec3 {
        -self
            .rotation_matrix()
            .z_axis
            .truncate()
            .with_y(0.0)
            .normalize_or_zero()
    }

    pub fn right(&self) -> Vec3 {
        self.rotation_matrix()
            .x_axis
            .truncate()
            .with_y(0.0)
            .normalize_or_zero()
    }

    #[allow(clippy::unused_self)]
    pub const fn up(&self) -> Vec3 {
        Vec3::Y
    }

    #[must_use]
    pub fn rotation_matrix(&self) -> Mat4 {
        Mat4::from_rotation_y(self.rotation.y) * Mat4::from_rotation_x(self.rotation.x)
    }

    #[must_use]
    pub fn transformation_uniform(&self) -> TransformUniform {
        TransformUniform {
            position: self.position.extend(0.0),
            rotation: self.rotation_matrix(),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Camera {
    pub fov: f32,
}

#[derive(Debug, Default, Clone)]
pub struct InputHandler {
    pub pressed_keys: HashSet<KeyCode>,
    pub mouse_delta: Vec2,
}

impl InputHandler {
    #[must_use]
    pub fn is_key_down(&self, key_code: KeyCode) -> bool {
        self.pressed_keys.contains(&key_code)
    }

    pub fn movement(&self) -> Vec3 {
        let axis = |pos: bool, neg: bool| f32::from(i8::from(pos) - i8::from(neg));
        let horizontal = Vec2::new(
            axis(
                self.is_key_down(KeyCode::KeyD) || self.is_key_down(KeyCode::ArrowRight),
                self.is_key_down(KeyCode::KeyA) || self.is_key_down(KeyCode::ArrowLeft),
            ),
            axis(
                self.is_key_down(KeyCode::KeyW) || self.is_key_down(KeyCode::ArrowUp),
                self.is_key_down(KeyCode::KeyS) || self.is_key_down(KeyCode::ArrowDown),
            ),
        )
        .normalize_or_zero();
        let vertical = axis(
            self.is_key_down(KeyCode::Space),
            self.is_key_down(KeyCode::ShiftLeft),
        );

        Vec3::new(horizontal.x, vertical, horizontal.y)
    }
}

pub struct ChunkLoader {
    pub radius: u16,
    pub previous_chunk: ChunkPos,
}

#[derive(Debug)]
pub struct PhysicsBody {
    pub body: RigidBodyHandle,
    pub collider: ColliderHandle,
}

#[derive(Debug)]
pub struct CharacterController {
    pub controller: KinematicCharacterController,
}

pub struct PointLight {
    pub color: Vec3,
    pub intensity: f32,
    pub radius: f32,
}
