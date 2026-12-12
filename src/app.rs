use crate::camera::Camera;
use crate::debug_ui::DebugUI;
use crate::ecs::components::{CharacterController, ChunkLoader, InputHandler, Transform};
use crate::ecs::systems::{update_camera, update_chunks, update_player_movement};
use crate::physics::PhysicsManager;
use crate::rendering::blit::Blitter;
use crate::rendering::context::RenderContext;
use crate::rendering::display::Display;
use crate::rendering::gui::GuiRenderer;
use crate::rendering::render_texture::RenderTexture;
use crate::rendering::renderer::Renderer;
use crate::util::constants::VOXELS_PER_METER;
use crate::world::WorldEvent::{ChunkLoaded, ChunkUnloaded};
use crate::world::chunk::CHUNK_SIZE_IN_VOXELS;
use crate::world::render::world_renderer::WorldRenderer;
use crate::world::{ChunkPos, World};
use glam::{Vec2, Vec3, ivec3};
use rapier3d::control::{CharacterAutostep, CharacterLength, KinematicCharacterController};
use rapier3d::dynamics::RigidBodyBuilder;
use rapier3d::geometry::{ColliderBuilder, ColliderHandle};
use std::collections::HashMap;
use std::num::NonZeroU32;
use std::sync::Arc;
use std::time::Duration;
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::keyboard::KeyCode;
use winit::window::{CursorGrabMode, Fullscreen, Window};

pub struct App {
    window: Arc<Window>,
    context: RenderContext,
    display: Display,
    renderer: Renderer,
    blitter: Blitter,
    output: RenderTexture,
    world: World,
    entity_world: hecs::World,
    world_renderer: WorldRenderer,
    gui_renderer: GuiRenderer,
    debug_ui: DebugUI,
    physics_world: PhysicsManager,

    speed: f32,
}

impl App {
    pub fn new(window: Arc<Window>) -> anyhow::Result<Self> {
        let context = pollster::block_on(RenderContext::new())?;
        let display = Display::new(context.clone(), &window)?;
        let output = RenderTexture::new(
            &context,
            window.inner_size().width,
            window.inner_size().height,
        );
        let eye_height = 1.8 * VOXELS_PER_METER;
        let start_y = CHUNK_SIZE_IN_VOXELS.y as f32 + eye_height;
        let world = World::default();
        let camera = Camera::new(&context);
        let world_renderer = WorldRenderer::new(context.clone());
        let renderer = Renderer::new(context.clone(), &output, &camera, &world_renderer)?;
        let blitter = Blitter::new(context.clone(), &output)?;
        let gui_renderer =
            GuiRenderer::new(context.clone(), window.clone(), display.surface_format());
        let debug_ui = DebugUI::new(&context)?;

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
            camera,
            physics_world.add_body(
                RigidBodyBuilder::kinematic_position_based()
                    .translation(player_spawn_pos)
                    .lock_rotations()
                    .build(),
                ColliderBuilder::capsule_y(1.0 * VOXELS_PER_METER, 0.3 * VOXELS_PER_METER).build(),
            ),
            CharacterController {
                controller: KinematicCharacterController {
                    up: Vec3::Y,
                    offset: CharacterLength::Relative(0.01),
                    autostep: Some(CharacterAutostep {
                        max_height: CharacterLength::Relative(0.5),
                        min_width: CharacterLength::Relative(0.2),
                        include_dynamic_bodies: false,
                    }),
                    max_slope_climb_angle: 45f32.to_radians(),
                    min_slope_slide_angle: 30f32.to_radians(),
                    snap_to_ground: Some(CharacterLength::Relative(0.2)),
                    ..Default::default()
                },
            },
        ));

        // ig also dont rebuild entire world on chunk change
        // and dont pass enitre world like only pass part of buffer that changed
        // oh yea lods wen

        Ok(Self {
            window,
            context,
            display,
            renderer,
            blitter,
            output,
            world_renderer,
            gui_renderer,
            world,
            speed: 3.0 * VOXELS_PER_METER,
            entity_world,
            debug_ui,
            physics_world,
        })
    }

    pub fn render(&mut self, delta_time: Duration) -> anyhow::Result<()> {
        update_camera(&mut self.entity_world);
        update_player_movement(
            &mut self.entity_world,
            &mut self.physics_world,
            delta_time,
            self.speed,
        );
        update_chunks(
            &mut self.entity_world,
            &mut self.world,
            &self.world_renderer,
        );

        let events = self.world.update();
        self.world_renderer.update_world_events(&events);
        self.physics_world.update_world_events(&events);
        self.world_renderer.update();
        self.physics_world.update(delta_time);

        // acquire frame and skip if smth happened and hope it works next frame
        let Some(mut frame) = self.display.acquire_frame() else {
            return Ok(());
        };

        self.renderer.raytrace_pass(
            &mut frame,
            &self.output,
            &self.entity_world,
            &self.world_renderer,
            self.debug_ui.profiler(),
        )?;
        self.blitter.blit(&mut frame, self.debug_ui.profiler())?;
        self.debug_ui.draw(
            &mut frame,
            delta_time,
            &mut self.gui_renderer,
            &mut self.speed,
        )?;

        self.gui_renderer.egui().request_repaint();
        self.window.pre_present_notify();
        self.context.queue.submit([frame.encoder.finish()]);
        self.context.queue.present(frame.surface_texture);

        self.debug_ui.end_frame(&self.context)?;

        Ok(())
    }

    pub fn on_resize(&mut self, width: NonZeroU32, height: NonZeroU32) {
        self.output = RenderTexture::new(&self.context, width.get(), height.get());
        self.display.resize(width, height);
        self.renderer.resize(&self.output.output_view);
        self.blitter.resize(&self.output.output_view);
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
            (KeyCode::Escape, true) => {
                self.window
                    .set_cursor_grab(CursorGrabMode::None)
                    .expect("theres like no way ts will fail and if it does i quit rust");
                self.window.set_cursor_visible(true);
            }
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

    pub fn on_window_event(&mut self, event: &WindowEvent) {
        let response = self.gui_renderer.on_event(event);
        if response.consumed {
            return;
        }

        if let WindowEvent::MouseInput {
            state: ElementState::Pressed,
            button: MouseButton::Left,
            ..
        } = event
        {
            self.window
                .set_cursor_grab(CursorGrabMode::Locked)
                .or_else(|_| self.window.set_cursor_grab(CursorGrabMode::Confined))
                .expect("theres like no way ts will fail and if it does i quit rust");
            self.window.set_cursor_visible(false);
        }
    }
}
