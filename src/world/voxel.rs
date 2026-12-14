use bytemuck::{Pod, Zeroable};

pub type VoxelType = u8;

#[repr(transparent)]
#[derive(Debug, Default, Copy, Clone, PartialEq, Eq, Hash, Pod, Zeroable)]
pub struct VoxelData(VoxelType);

impl VoxelData {
    pub const EMPTY: Self = Self(types::AIR);

    #[must_use]
    pub const fn new(voxel_type: VoxelType) -> Self {
        Self(voxel_type)
    }

    #[must_use]
    pub const fn voxel_type(self) -> VoxelType {
        self.0
    }

    #[must_use]
    pub fn def(self) -> &'static VoxelDef {
        &VOXEL_TYPES[self.voxel_type() as usize]
    }

    #[must_use]
    pub fn is_solid(self) -> bool {
        self.def().solid
    }
}

#[repr(C)]
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct VoxelDef {
    pub name: &'static str,
    pub solid: bool,
    pub roughness: f32,
    pub metallic: f32,
    pub emission: f32,
    pub transparent: bool,
}

impl VoxelDef {
    pub const DEFAULT: Self = Self::new("null", 0.85, 0.0, 0.0, false, false);

    #[must_use]
    pub const fn new(
        name: &'static str,
        roughness: f32,
        metallic: f32,
        emission: f32,
        solid: bool,
        transparent: bool,
    ) -> Self {
        Self {
            name,
            solid,
            roughness,
            metallic,
            emission,
            transparent,
        }
    }

    const fn default() -> Self {
        Self::DEFAULT
    }
}

pub mod types {
    pub const AIR: u8 = 0;
    pub const GRASS: u8 = 1;
}

pub static VOXEL_TYPES: &[VoxelDef] = &[
    VoxelDef {
        name: "air",
        solid: false,
        transparent: true,
        ..VoxelDef::default()
    },
    VoxelDef {
        name: "grass",
        solid: true,
        transparent: false,
        ..VoxelDef::default()
    },
];
