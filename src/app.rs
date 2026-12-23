use crate::debug_ui::DebugUI;
use crate::ecs::components::{
    Camera, CharacterController, ChunkLoader, InputHandler, PointLight, Transform,
};
use crate::ecs::systems::{update_camera, update_chunks, update_player_movement};
use crate::physics::PhysicsManager;
use crate::rendering::Renderer;
use crate::rendering::context::RenderContext;
use crate::util::constants::VOXELS_PER_METER;
use crate::world::chunk::CHUNK_SIZE_IN_VOXELS;
use crate::world::{ChunkPos, World};
use glam::{Vec2, Vec3, ivec3};
use rapier3d::control::{CharacterAutostep, CharacterLength, KinematicCharacterController};
use rapier3d::dynamics::RigidBodyBuilder;
use rapier3d::geometry::ColliderBuilder;
use std::num::NonZeroU32;
use std::sync::Arc;
use tracing::warn;
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::keyboard::KeyCode;
use winit::window::{CursorGrabMode, Fullscreen, Window};

pub struct App {
    window: Arc<Window>,
    renderer: Renderer,
    world: World,
    entity_world: hecs::World,
    debug_ui: DebugUI,
    physics_world: PhysicsManager,

    speed: f32,
    cursor_locked: bool,
}

impl App {
    pub fn new(window: Arc<Window>) -> anyhow::Result<Self> {
        let eye_height = 1.8 * VOXELS_PER_METER;
        let start_y = CHUNK_SIZE_IN_VOXELS.y as f32 + eye_height;
        let world = World::default();

        let context = pollster::block_on(RenderContext::new())?;
        let debug_ui = DebugUI::new(&context)?;
        let renderer = Renderer::new(context, Arc::clone(&window))?;

        let mut physics_world = PhysicsManager::new();

        let mut entity_world = hecs::World::new();
        let player_spawn_pos = Vec3::ZERO.with_y(start_y);
        entity_world.spawn((
            Transform {
                position: player_spawn_pos,
                rotation: Vec3::ZERO,
            },
            ChunkLoader {
                radius: 31,
                previous_chunk: ChunkPos(ivec3(9999, 9999, 9999)),
            },
            InputHandler::default(),
            Camera { fov: 67.0 },
            physics_world.add_body(
                RigidBodyBuilder::kinematic_position_based()
                    .translation(player_spawn_pos)
                    .lock_rotations()
                    .build(),
                ColliderBuilder::capsule_y(1.0 * VOXELS_PER_METER, 0.3 * VOXELS_PER_METER).build(),
            ),
            CharacterController {
                controller: KinematicCharacterController {
                    autostep: Some(CharacterAutostep {
                        max_height: CharacterLength::Relative(0.5),
                        min_width: CharacterLength::Relative(0.2),
                        include_dynamic_bodies: false,
                    }),
                    max_slope_climb_angle: 45f32.to_radians(),
                    min_slope_slide_angle: 30f32.to_radians(),
                    ..Default::default()
                },
            },
        ));

        entity_world.spawn((
            Transform {
                position: player_spawn_pos,
                rotation: Vec3::ZERO,
            },
            PointLight {
                color: Vec3::new(1.0, 0.78, 0.55),
                intensity: 350.0 * VOXELS_PER_METER * VOXELS_PER_METER,
                radius: 15.0 * VOXELS_PER_METER,
            },
        ));

        // oh yea lods wen

        Ok(Self {
            window,
            renderer,
            world,
            speed: 3.0 * VOXELS_PER_METER,
            entity_world,
            debug_ui,
            physics_world,
            cursor_locked: false,
        })
    }

    pub fn update(&mut self, delta_time: f32) {
        update_player_movement(
            &mut self.entity_world,
            &mut self.physics_world.world,
            delta_time,
            self.speed,
        );
        update_camera(&mut self.entity_world);
        update_chunks(&mut self.entity_world, &mut self.world);

        let events = self.world.update();
        self.renderer
            .update(&self.entity_world, &self.world, &events);
        self.physics_world.update_world_events(&events);

        self.debug_ui.update(delta_time);
    }

    pub fn fixed_update(&mut self, _fixed_delta_time: f32) {
        self.physics_world.update(self.world.center());
    }

    pub fn render(&mut self) -> anyhow::Result<()> {
        let Some(mut frame) = self.renderer.begin_frame() else {
            return Ok(());
        };
        self.debug_ui.prepare()?;
        let debug_ui = &self.debug_ui;
        let speed = &mut self.speed;
        self.renderer
            .draw(&mut frame, debug_ui.profiler(), |ui, _session| {
                debug_ui.build(ui, speed);
            })?;
        self.debug_ui.resolve_queries(&mut frame.encoder);
        self.renderer.present(frame);
        self.debug_ui.end_frame(self.renderer.context())?;

        Ok(())
    }

    pub fn on_resize(&mut self, width: NonZeroU32, height: NonZeroU32) {
        self.renderer.resize(width, height);
    }

    pub fn on_key_event(&mut self, key_code: KeyCode, is_pressed: bool) {
        match (key_code, is_pressed) {
            (KeyCode::F11, true) => {
                if self.window.fullscreen().is_some() {
                    self.window.set_fullscreen(None);
                } else {
                    self.window
                        .set_fullscreen(Some(Fullscreen::Borderless(None)));
                }
            }
            (KeyCode::Escape, true) => self.set_cursor_locked(false),
            (code, pressed) => {
                for input in self.entity_world.query_mut::<&mut InputHandler>() {
                    if pressed {
                        input.pressed_keys.insert(code);
                    } else {
                        input.pressed_keys.remove(&code);
                    }
                }
            }
        }
    }

    pub fn on_mouse_moved(&mut self, delta: Vec2) {
        for input in self.entity_world.query_mut::<&mut InputHandler>() {
            input.mouse_delta += delta;
        }
    }

    pub fn on_window_event(&mut self, event: &WindowEvent) -> anyhow::Result<()> {
        let response = self.renderer.gui().on_event(event)?;
        let gui_wants_pointer = response.capture.is_some_and(|c| c.pointer);

        if !self.cursor_locked
            && !gui_wants_pointer
            && let WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } = event
        {
            self.set_cursor_locked(true);
        }

        Ok(())
    }

    fn set_cursor_locked(&mut self, locked: bool) {
        let grab = if locked {
            self.window
                .set_cursor_grab(CursorGrabMode::Locked)
                .or_else(|_| self.window.set_cursor_grab(CursorGrabMode::Confined))
        } else {
            self.window.set_cursor_grab(CursorGrabMode::None)
        };
        if let Err(err) = grab {
            warn!("Failed to change cursor grab: {err}");
        }
        self.window.set_cursor_visible(!locked);
        self.renderer.gui().set_mouse_enabled(!locked);
        self.cursor_locked = locked;
    }
}
