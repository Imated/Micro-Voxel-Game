use bytemuck::{Pod, Zeroable};

use crate::util::constants::BRICK_SIZE;

pub const BRICK_VOLUME: usize = (BRICK_SIZE.x * BRICK_SIZE.y * BRICK_SIZE.z) as usize;

#[repr(C)]
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Pod, Zeroable)]
pub struct Brick {
    pub occupancy_mask: [u32; BRICK_SIZE.z as usize * 2],
}

impl Default for Brick {
    fn default() -> Self {
        Self {
            occupancy_mask: [0; BRICK_SIZE.z as usize * 2],
        }
    }
}

impl Brick {
    pub const EMPTY: usize = 0;
}
