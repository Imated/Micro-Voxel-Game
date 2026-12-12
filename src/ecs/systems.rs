use std::{f32::consts::FRAC_PI_2, time::Duration};

use glam::{Vec2, Vec3, Vec3Swizzles};
use rapier3d::pipeline::QueryFilter;
use winit::keyboard::KeyCode;

use crate::{
    camera::Camera,
    ecs::components::{CharacterController, ChunkLoader, InputHandler, PhysicsBody, Transform},
    physics::PhysicsManager,
    util::get_chunks_in_radius,
    world::{ChunkPos, World, chunk::CHUNK_SIZE_IN_VOXELS, render::world_renderer::WorldRenderer},
};

pub fn update_player_movement(
    entity_world: &mut hecs::World,
    physics_world: &mut PhysicsManager,
    delta_time: Duration,
    speed: f32,
) {
    let delta_time = delta_time.as_secs_f32();
    for (transform, input, physics_body, controller) in entity_world.query_mut::<(
        &mut Transform,
        &mut InputHandler,
        &mut PhysicsBody,
        &mut CharacterController,
    )>() {
        let direction = Vec2::new(
            f32::from(
                i8::from(
                    input.is_key_down(KeyCode::KeyD) || input.is_key_down(KeyCode::ArrowRight),
                ) - i8::from(
                    input.is_key_down(KeyCode::KeyA) || input.is_key_down(KeyCode::ArrowLeft),
                ),
            ),
            f32::from(
                i8::from(input.is_key_down(KeyCode::KeyW) || input.is_key_down(KeyCode::ArrowUp))
                    - i8::from(
                        input.is_key_down(KeyCode::KeyS) || input.is_key_down(KeyCode::ArrowDown),
                    ),
            ),
        )
        .normalize_or_zero();
        let rotation = transform.rotation_matrix();
        let forward = -rotation.z_axis.truncate().with_y(0.0).normalize_or_zero();
        let right = rotation.x_axis.truncate().with_y(0.0).normalize_or_zero();
        let mut desired = (forward * direction.y + right * direction.x) * speed;
        desired.y = f32::from(
            i8::from(input.is_key_down(KeyCode::Space))
                - i8::from(input.is_key_down(KeyCode::ShiftLeft)),
        ) * speed;
        desired *= delta_time;

        //controller.vertical_velocity += physics_world.world.gravity.y * delta_time;

        let world = &mut physics_world.world;
        let collider = &world.colliders[physics_body.collider];
        let shape = &*collider.shared_shape().clone();
        let filter = QueryFilter::default().exclude_rigid_body(physics_body.body); // don't hit yourself

        let mut collisions = vec![];
        let movement = controller.controller.move_shape(
            delta_time,
            &world.query_pipeline_with_filter(filter),
            shape,
            collider.position(),
            desired,
            |c| collisions.push(c),
        );

        {
            // resolve collisions
            let mut qp = world.broad_phase.as_query_pipeline_mut(
                world.narrow_phase.query_dispatcher(),
                &mut world.bodies,
                &mut world.colliders,
                filter,
            );
            controller.controller.solve_character_collision_impulses(
                delta_time,
                &mut qp,
                shape,
                80.0,
                &collisions,
            );
        }

        // actually move the rigid body and update transform
        let body = &mut world.bodies[physics_body.body];
        let new_pos = body.translation() + movement.translation;
        body.set_next_kinematic_translation(new_pos);
        transform.position = new_pos;
    }
}

pub fn update_camera(entity_world: &mut hecs::World) {
    const SENSITIVITY: f32 = 0.001;
    for (transform, camera, input) in
        entity_world.query_mut::<(&mut Transform, &mut Camera, &mut InputHandler)>()
    {
        transform.rotation.y = input
            .mouse_delta
            .x
            .mul_add(-SENSITIVITY, transform.rotation.y);
        transform.rotation.x = input
            .mouse_delta
            .y
            .mul_add(-SENSITIVITY, transform.rotation.x);

        input.mouse_delta = Vec2::ZERO;

        // -/+ 0.001 so when u look all the way down or all the way up it doesn't invert forward vector
        transform.rotation.x = transform
            .rotation
            .x
            .clamp(-FRAC_PI_2 + 0.001, FRAC_PI_2 - 0.001);

        camera.buffer.update(transform.transformation_uniform());
    }
}

pub fn update_chunks(
    entity_world: &mut hecs::World,
    world: &mut World,
    world_renderer: &WorldRenderer,
) {
    for (transform, loader) in entity_world.query_mut::<(&Transform, &mut ChunkLoader)>() {
        let mut current_chunk = ChunkPos(
            (transform.position / CHUNK_SIZE_IN_VOXELS.as_vec3())
                .floor()
                .as_ivec3(),
        );
        current_chunk.0.y = 0;
        if current_chunk.0.xz() == loader.previous_chunk.0.xz() {
            continue;
        }

        let load = get_chunks_in_radius(current_chunk, i32::from(loader.radius));
        let unload = get_chunks_in_radius(loader.previous_chunk, i32::from(loader.radius));

        for &pos in load.difference(&unload) {
            world.load_chunk(pos);
        }

        for &pos in unload.difference(&load) {
            world.unload_chunk(pos);
        }

        loader.previous_chunk = current_chunk;
        // TODO: set center ONLY for actual player
        world_renderer.set_center(current_chunk);
        world.set_center(current_chunk);
    }
}
