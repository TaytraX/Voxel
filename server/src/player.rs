use std::collections::HashMap;
use bevy::ecs::change_detection::{NonSend, ResMut};
use bevy::ecs::prelude::{Changed, Entity, In, Query};
use shared::{get_voxel, Coord, Position, Velocity, Scene, get_block_axis, get_voxel_index};
use crate::networking::{Event, Packet, PacketReceiver};
use crate::Waker;

fn ray_cast(pos: [f64; 3], forward: [f64; 3], scene: &mut HashMap<Coord<i32>, Box<[u32; 64 * 64 * 64]>>) -> Option<(Coord<i32>, usize)> {
    let x_inc = forward[0];
    let y_inc = forward[1];
    let z_inc = forward[2];

    let mut x = pos[0];
    let mut y = pos[1] + 0.25;
    let mut z = pos[2];

    let mut i = 0;
    loop {
        x += x_inc;
        y += y_inc;
        z += z_inc;

        let (chunk_pos, index) = get_voxel(x.floor() as i32, y.floor() as i32, z.floor() as i32);

        if scene.get(&chunk_pos)?[index] != 0 {
            return Some((chunk_pos, index));
        }

        i += 1;
        if i >= 5 { break; }
    }
    None
}

pub fn dispatch(mut query: Query<(&Position, &mut Velocity)>, mut scene: ResMut<Scene>, packet_receiver: NonSend<PacketReceiver>, wacker: NonSend<Waker>) {
    for packet in packet_receiver.0.try_iter() {
        match packet.cmd {
            Event::BlockBreak => {
                let forward = [
                    f32::from_ne_bytes(packet.data[0.. 4].try_into().expect("ray cast failed")) as f64,
                    f32::from_ne_bytes(packet.data[4.. 8].try_into().expect("ray cast failed")) as f64,
                    f32::from_ne_bytes(packet.data[8..12].try_into().expect("ray cast failed")) as f64,
                ];

                println!("Camera forward: {:?}", forward);

                let position = query.get(packet.player).unwrap().0;

                if let Some((chunk_pos, block_index)) = ray_cast(position.0, forward, &mut scene) {
                    scene.get_mut(&chunk_pos).unwrap()[block_index] = 0;
                    let mut data = Vec::new();
                    data.extend_from_slice(bytemuck::cast_slice(&chunk_pos.into()));
                    data.extend_from_slice(bytemuck::cast_slice(&[block_index]));
                    wacker.send(Packet {
                        player: Entity::PLACEHOLDER,
                        cmd: Event::BlockBreak,
                        data
                    }).unwrap();
                }
            }
            Event::BlockAdd => {
                let forward = [
                    f32::from_ne_bytes(packet.data[0.. 4].try_into().expect("ray cast failed")) as f64,
                    f32::from_ne_bytes(packet.data[4.. 8].try_into().expect("ray cast failed")) as f64,
                    f32::from_ne_bytes(packet.data[8..12].try_into().expect("ray cast failed")) as f64,
                ];

                let position = query.get(packet.player).unwrap().0;

                if let Some((chunk_pos, block_index)) = ray_cast(position.0, forward, &mut scene) {
                    let pos = get_block_axis(block_index);
                    let (mut x, mut y,  mut z) = (pos.x as f64, pos.y as f64, pos.z as f64);
                    x -= forward[0];
                    y -= forward[1];
                    z -= forward[2];

                    scene.get_mut(&chunk_pos).unwrap()[get_voxel_index(x.floor() as u8, y.floor() as u8, z.floor() as u8)] = 1;
                    let mut data = Vec::new();
                    data.extend_from_slice(bytemuck::cast_slice(&chunk_pos.into()));
                    data.extend_from_slice(bytemuck::cast_slice(&[block_index]));
                    wacker.send(Packet {
                        player: Entity::PLACEHOLDER,
                        cmd: Event::BlockAdd,
                        data
                    }).unwrap();
                }
            }
            Event:: Movement => {
                let mut vel = query.get_mut(packet.player).unwrap().1;

                vel.0 = [
                    vel.0[0] + f32::from_ne_bytes(packet.data[0..4].try_into().expect("ray cast failed")) as f64,
                    vel.0[1] + f32::from_ne_bytes(packet.data[4..8].try_into().expect("ray cast failed")) as f64,
                    vel.0[2] + f32::from_ne_bytes(packet.data[8..12].try_into().expect("ray cast failed")) as f64,
                ];
            }
            _ => {}
        }
    }
}

pub fn build_snapshot(entities: Query<(Entity, &Position), Changed<Position>>) -> Packet {
    let mut snap = Packet {
        player: Entity::PLACEHOLDER,
        cmd: Event::Snapshot,
        data: vec![]
    };

    for (entity, position) in entities.iter() {
        snap.data.extend_from_slice(bytemuck::cast_slice(&[entity.to_bits()]));
        snap.data.extend_from_slice(bytemuck::cast_slice(&[
            position.0[0] as f32,
            position.0[1] as f32,
            position.0[2] as f32,
        ]));
    }
    snap.data.extend_from_slice(bytemuck::cast_slice(&[u64::MAX]));

    snap
}

pub fn inform_players(In(snapshot): In<Packet>, wacker: NonSend<Waker>) {
    let _ = wacker.send(snapshot);
}