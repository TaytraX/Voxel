use std::collections::HashMap;
use bevy::ecs::prelude::*;
use bevy::reflect::Reflect;
use derive_more::{Deref, DerefMut, Display};

pub const CHUNK_AXIS1_SIZE: u8 = 64;
pub const CHUNK_AXIS2_SIZE: u16 =  CHUNK_AXIS1_SIZE as u16 * CHUNK_AXIS1_SIZE as u16;
pub const CHUNK_AXIS3_SIZE: u32 = CHUNK_AXIS1_SIZE as u32 * CHUNK_AXIS1_SIZE as u32 * CHUNK_AXIS1_SIZE as u32;

#[derive(Debug, Default, Component, Reflect)]
#[reflect(Component)]
pub struct Position(pub [f64; 3]);

#[derive(Debug,  Default, Component)]
pub struct Velocity(pub [f64; 3]);

#[derive(Debug,  Default, Component)]
pub struct Quaternion(pub [f64; 4]); // [x, y, z, w]

#[derive(Debug,  Default, Component)]
pub struct Centrifuge(pub Quaternion);

#[derive(Debug, Clone, PartialEq, Component)]
pub enum ColliderType {
    CAPSULE([f64; 3]),
    CONVEX(Vec<[f64; 3]>),
    CUBOID([f64; 3]),
}

impl Default for ColliderType {
    fn default() -> Self {
        ColliderType::CAPSULE([0.49, 0.99, 0.49])
    }
}

#[derive(Resource, Default, Deref, DerefMut, Display)]
pub struct DeltaTime(f64);

pub type ChunkPos = Coord<i32>;
pub type BlockLocalPos = Coord<u8>;

#[derive(Eq, Hash, PartialEq)]
pub struct Coord<T> {
    pub x: T,
    pub y: T,
    pub z: T,
}

impl<T> Coord<T> {
    pub fn new(x: T, y: T, z: T) -> Self {
        Coord { x, y, z }
    }

    pub fn into(self) -> [T; 3] {
        [self.x, self.y, self.z]
    }
}

pub fn get_voxel_index(x: u8, y: u8, z: u8) -> usize {
    ((y as i32 * (64 * 64)) + (64 * z as i32) + x as i32) as usize
}

pub fn get_block_axis(index: usize) -> BlockLocalPos {
    let x = index % 64;
    let z = (index / 64) % 64;
    let y = index / (64 * 64);
    BlockLocalPos::new(x as u8, y as u8, z as u8)
}

const CS: i32 = CHUNK_AXIS1_SIZE as i32;

fn get_chunk_pos(pos: [i32; 3]) -> ChunkPos {
    ChunkPos::new(
        pos[0].div_euclid(CS),
        pos[1].div_euclid(CS),
        pos[2].div_euclid(CS),
    )
}

pub fn get_voxel(x: i32, y: i32, z: i32) -> (ChunkPos, usize) {
    let chunk_pos = get_chunk_pos([x, y, z]);
    (
        chunk_pos,
        get_voxel_index(
            x.rem_euclid(CS) as u8,   // allways betwen 0..=63
            y.rem_euclid(CS) as u8,
            z.rem_euclid(CS) as u8,
        ),
    )
}

#[derive(Resource, Default, Deref, DerefMut)]
pub struct Scene(HashMap<Coord<i32>, Box<[u32; 64 * 64 * 64]>>);