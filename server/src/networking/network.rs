use std::io;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{broadcast, mpsc::*};
use bevy_ecs::entity::Entity;
use bevy_ecs::world::unsafe_world_cell::UnsafeWorldCell;
use bevy_ecs::world::World;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};
use shared::{Coord, Position, Scene};
use crate::networking::{Event, Packet};
use crate::RENDER_DISTANCE;

pub enum SpawnResult {
    SUCCESS(u64, std::sync::mpsc::Sender<Packet>, (Receiver<Packet>, broadcast::Receiver<Packet>)),
    FAILED
}

pub enum SpawnRequest {
    SPAWN, DESPAWN(Entity)
}

pub struct Server {
    listener: TcpListener,
    spawn_request_tx: std::sync::mpsc::Sender<SpawnRequest>,
    spawn_request_result_rx: std::sync::mpsc::Receiver<SpawnResult>,
    world: UnsafeWorldCell<'static>
}

impl Server {
    pub async fn new(adr: (&str, u16), world: *const World, spawn_request_tx: std::sync::mpsc::Sender<SpawnRequest>, spawn_request_result_rx: std::sync::mpsc::Receiver<SpawnResult>) -> io::Result<&'static mut Self> {
        let listener = TcpListener::bind(String::from(adr.0.to_string() + ":" + adr.1.to_string().as_str())).await?;
        Ok(Box::leak(Box::new(Self {
            listener,
            spawn_request_tx,
            spawn_request_result_rx,
            world: unsafe { UnsafeWorldCell::new_readonly_from_ptr(world) }
        })))
    }
    pub async fn recv_clients(&'static mut self) {
        loop {
            let (mut stream, _) = self.listener.accept().await.expect("Failed to accpt the player");
            println!("New client connected");
            self.spawn_request_tx.send(SpawnRequest::SPAWN).unwrap();
            println!("Spawn request sended");

            match self.spawn_request_result_rx.recv().unwrap() {
                SpawnResult::SUCCESS(id, tx, (rx, arx)) => {
                    self.integrate(&mut stream).await.expect("Failed to integrate the new player!");

                    let (reader, writer) = stream.into_split();

                    tokio::task::spawn(Self::send_to_clients((writer, arx, rx), id, self.spawn_request_tx.clone()));
                    tokio::task::spawn(Self::recv_client_events((id, reader, tx)));
                },
                SpawnResult::FAILED => {
                    stream.shutdown().await.expect("Failed to shut down the client");
                    continue;
                },
            };
        }
    }

    async fn recv_client_events((player_id, mut client, tx): (u64, OwnedReadHalf, std::sync::mpsc::Sender<Packet>)) {
        loop {
            let mut packet = Packet {
                player: Entity::from_bits(player_id),
                cmd: Event::None,
                data: vec![]
            };

            match client.read_u8().await {
                Ok(buf) => {
                    packet.cmd = Event::from(buf);
                    packet.data.resize(match packet.cmd {
                        Event::None => { eprintln!("Unrecognized event"); continue; },
                        Event::NewChunk => 12,
                        Event::NewEntity => 12,
                        Event::BlockBreak => 12,
                        Event::BlockAdd => 16,
                        Event::Movement => 12,
                        Event::Snapshot => continue
                    }, 0u8);

                    match client.try_read(packet.data.as_mut_slice()) {
                        Ok(_) => tx.send(packet).unwrap(),
                        Err(_) => continue
                    }
                }
                Err(_) => continue
            }
        }
    }

    async fn send_to_clients((mut client, mut arx, mut rx): (OwnedWriteHalf, broadcast::Receiver<Packet>, Receiver<Packet>), entity_id: u64, despawn_tx: std::sync::mpsc::Sender<SpawnRequest>) {
        loop {
            let packet = tokio::select! {
                // pour tous les clients
                res = arx.recv() => match res {
                    Ok(p) => p,
                    Err(broadcast::error::RecvError::Lagged(n)) => {
                        eprintln!("Client en retard, {n} paquets perdus");
                        continue;
                    }
                    Err(broadcast::error::RecvError::Closed) => break,
                },
                // pour ce client uniquement
                res = rx.recv() => match res {
                    Some(p) => p,
                    None => break,
                }
            };

            // un seul buffer = un seul write, le tag et le payload ne sont jamais séparés
            let mut buf = Vec::with_capacity(1 + packet.data.len());
            buf.push(packet.cmd as u8);
            buf.extend_from_slice(&packet.data);
            if client.write_all(&buf).await.is_err() {
                despawn_tx.send(SpawnRequest::DESPAWN(Entity::from_bits(entity_id))).unwrap();
                break;
            }
        }
    }

    async fn integrate(&mut self, client: &mut TcpStream) -> io::Result<()> {
        let world = unsafe { self.world.world() };
        println!("Sending scene...");
        let rd = RENDER_DISTANCE as i16;
        let max: u32 = (rd as u32 + 1) * (rd as u32 + 1);
        for x in -rd..=rd {
            for z in -rd..=rd {
                if (x * x + z * z) as u32 <= max {
                    let chunk = world.get_resource::<Scene>().expect("Failed to access to the scene for the integration").get(&Coord::new(x as i32, 0, z as i32)).unwrap();
                    client.write_all(bytemuck::cast_slice(chunk.as_slice())).await?;
                    println!("Chunk ({x}, {z}) sent");
                }
            }
        }
        println!("All chunks sent successfully!");

        println!("Sending spawned entities...");
        for entity in world.iter_entities() {
            let Some(pos) = entity.get::<Position>() else { continue };
            client.write_all(bytemuck::cast_slice(&[
                entity.id().to_bits(),
            ])).await?;


            client.write_all(bytemuck::cast_slice(&[
                pos.0[0] as f32,
                pos.0[1] as f32,
                pos.0[2] as f32
            ])).await?;
        }
        println!("Spawned entity sent successfully!");

        let end = u64::MAX;

        client.write_all(bytemuck::cast_slice(&[end])).await?;
        
        Ok(())
    }
}