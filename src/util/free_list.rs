use std::{
    cmp::Reverse,
    collections::BinaryHeap,
    ops::{Deref, DerefMut},
};

use bitvec::vec::BitVec;

/// A free-list type data structure that has O(1) contains, and other stuff i need for a brick pool.
#[allow(dead_code)]
pub struct FreeList<T> {
    // Inner memory
    slots: Vec<T>,
    // Reserved slots for O(1) contains, quick next free slot and quick greatest used index lookup
    reserved: BitVec,
    // Greatest index that is in use, used for size of the buffer needed to send this to the gpu
    greatest_used_index: usize,
    // Stores free slots in a min binary heap
    free: BinaryHeap<Reverse<usize>>,
}

impl<T> Default for FreeList<T> {
    fn default() -> Self {
        Self {
            slots: vec![],
            reserved: BitVec::new(),
            greatest_used_index: 0,
            free: BinaryHeap::default(),
        }
    }
}

impl<T> DerefMut for FreeList<T> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.slots[0..=self.greatest_used_index]
    }
}

impl<T> Deref for FreeList<T> {
    type Target = [T];

    fn deref(&self) -> &Self::Target {
        &self.slots[0..=self.greatest_used_index]
    }
}

impl<T: Default + PartialEq> FreeList<T> {
    pub fn push(&mut self, data: T) -> usize {
        // if let Some(index) = self.contains(&data) {
        //     self.rc[index] += 1;
        //     return index;
        // }

        let index = if let Some(Reverse(i)) = self.free.pop() {
            self.slots[i] = data;
            self.reserved.set(i, true);
            i
        } else {
            self.slots.push(data);
            self.reserved.push(true);
            self.slots.len() - 1
        };

        self.greatest_used_index = self.greatest_used_index.max(index);
        index
    }

    pub fn free(&mut self, index: usize) {
        if !self.reserved[index] {
            return;
        }

        self.slots[index] = T::default();
        self.reserved.set(index, false);
        self.free.push(Reverse(index));
        if index == self.greatest_used_index {
            self.greatest_used_index = self.reserved[..index].last_one().unwrap_or(0);
        }
    }
}
