use std::ops::{Deref, DerefMut};

use crate::{
    rendering::{buffer::TypedArrayBuffer, context::RenderContext},
    util::free_list::FreeList,
    world::render::brick::Brick,
};

pub struct BrickPool {
    pool: FreeList<Brick>,
    buffer: TypedArrayBuffer<Brick>,
    dirty: Vec<usize>,
}

impl DerefMut for BrickPool {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.buffer
    }
}

impl Deref for BrickPool {
    type Target = TypedArrayBuffer<Brick>;

    fn deref(&self) -> &Self::Target {
        &self.buffer
    }
}

impl BrickPool {
    #[must_use]
    pub fn new(context: &RenderContext) -> Self {
        let mut pool = FreeList::default();
        pool.push(Brick::default()); // index 0 always empty
        let buffer = TypedArrayBuffer::with_capacity_storage(context.clone(), 1 << 20);
        buffer.update_range(0, &pool);

        Self {
            pool,
            buffer,
            dirty: vec![],
        }
    }

    pub fn push(&mut self, data: Brick) -> usize {
        let index = self.pool.push(data);
        self.dirty.push(index);
        index
    }

    pub fn free(&mut self, index: usize) {
        self.pool.free(index);
    }

    /// Returns if the update did smth, false if it wasnt dirty.
    pub fn update(&mut self) -> bool {
        if self.dirty.is_empty() {
            return false;
        }
        if self.pool.len() > self.buffer.capacity() {
            self.dirty.clear();
            return self.buffer.update(&self.pool);
        }

        self.dirty.sort_unstable();
        self.dirty.dedup();

        let len = self.pool.len();
        let mut i = 0;
        while i < self.dirty.len() {
            let start = self.dirty[i];
            let mut end = start + 1;
            i += 1;
            while i < self.dirty.len() && self.dirty[i] == end {
                end += 1;
                i += 1;
            }
            let end = end.min(len);
            if start < end {
                self.buffer.update_range(start, &self.pool[start..end]);
            }
        }

        self.dirty.clear();
        false
    }
}
