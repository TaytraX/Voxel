pub mod network;

use std::sync::mpsc::Receiver;
use bevy::ecs::entity::Entity;

#[repr(u8)]
#[derive(Hash, Eq, PartialEq, Copy, Clone, Debug)]
pub enum Event {
    Snapshot = 0,
    NewChunk = 1,
    NewEntity = 2,
    BlockBreak = 3,
    BlockAdd = 4,
    Movement = 5,
    None,
}

impl From<u8> for Event {
    fn from(value: u8) -> Self {
        match value {
            0 => Event::Snapshot,
            1 => Event::NewChunk,
            2 => Event::NewEntity,
            3 => Event::BlockBreak,
            4 => Event::BlockAdd,
            5 => Event::Movement,
            _ => Event::None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Packet {
    pub(crate) player: Entity,
    pub(crate) cmd: Event,
    pub(crate) data: Vec<u8>,
}

pub struct PacketReceiver(pub Receiver<Packet>);