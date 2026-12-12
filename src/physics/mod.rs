use rapier3d::{
    dynamics::RigidBody,
    geometry::{Collider, ColliderHandle},
    pipeline::{PhysicsWorld, QueryFilter, QueryPipelineMut},
};
use std::{collections::HashMap, sync::Arc};

use crate::{
    ecs::components::PhysicsBody,
    util::{constants::VOXELS_PER_METER, thread::ThreadPool},
    world::{ChunkPos, WorldEvent},
};

pub trait PhysicsWorldExt {
    fn query_pipeline_mut_with_filter<'a>(
        &'a mut self,
        filter: QueryFilter<'a>,
    ) -> QueryPipelineMut<'a>;
}

impl PhysicsWorldExt for PhysicsWorld {
    fn query_pipeline_mut_with_filter<'a>(
        &'a mut self,
        filter: QueryFilter<'a>,
    ) -> QueryPipelineMut<'a> {
        self.broad_phase.as_query_pipeline_mut(
            self.narrow_phase.query_dispatcher(),
            &mut self.bodies,
            &mut self.colliders,
            filter,
        )
    }
}

pub struct PhysicsManager {
    pub world: PhysicsWorld,
    collider_pool: ThreadPool<ChunkPos, Collider>,
    chunk_colliders: HashMap<ChunkPos, ColliderHandle>,
}

impl PhysicsManager {
    pub fn new() -> Self {
        let mut world = PhysicsWorld::default();
        world.gravity *= VOXELS_PER_METER;

        Self {
            world,
            collider_pool: ThreadPool::default(),
            chunk_colliders: HashMap::default(),
        }
    }

    pub fn update_world_events(&mut self, events: &[WorldEvent]) {
        for event in events {
            match event {
                WorldEvent::ChunkLoaded { pos, chunk } => {
                    let chunk = Arc::clone(chunk);
                    self.collider_pool
                        .queue(*pos, move |pos| chunk.build_collider(pos));
                }
                &WorldEvent::ChunkUnloaded(pos) => {
                    self.collider_pool.deque(pos);
                    if let Some(handle) = self.chunk_colliders.remove(&pos) {
                        self.world.remove_collider(handle);
                    }
                }
            }
        }
    }

    pub fn update(&mut self, center: ChunkPos) {
        self.collider_pool.create_data_threads(center);
        for (pos, collider) in self.collider_pool.poll_data_threads() {
            let collider = Arc::unwrap_or_clone(collider);
            let handle = self.world.insert_collider(collider, None);
            if let Some(old) = self.chunk_colliders.insert(pos, handle) {
                self.world.remove_collider(old);
            }
        }

        self.world.step();
    }

    pub fn add_body(
        &mut self,
        body: impl Into<RigidBody>,
        collider: impl Into<Collider>,
    ) -> PhysicsBody {
        let (b, c) = self.world.insert(body, collider);
        PhysicsBody {
            body: b,
            collider: c,
        }
    }
}
