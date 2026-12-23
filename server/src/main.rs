mod networking;
mod player;

use std::thread::sleep;
use bevy_ecs::prelude::*;
use std::time::{Duration, Instant};
use tokio::sync::*;
use shared::*;
use npc::*;
use physic::iter;
use networking::network::*;
use crate::networking::{PacketReceiver, Packet};
use crate::player::{build_snapshot, dispatch, inform_players};

const RENDER_DISTANCE: u8 = 8;

#[derive(Component)]
struct Sender(pub mpsc::Sender<Packet>);

pub type Waker = broadcast::Sender<Packet>;

fn gen_scene(scene: &mut Scene) {
    println!("Starting generate scene ...");
    let rd = RENDER_DISTANCE as i16;
    let max: u32 = (rd as u32 + 1) * (rd as u32 + 1);
    for x in -rd..=rd {
        for z in -rd..=rd {
            if (x * x + z * z) as u32 <= max {
                scene.insert(Coord::new(x as i32, 0, z as i32), generator::generate(x as i32, z as i32));
            }
        }
    }
    println!("Scene generated successfully!");
}

fn main() {
    let mut scene = Scene::default();

    let mut over_world = World::new();

    gen_scene(&mut scene);

    over_world.insert_resource(scene);
    over_world.insert_resource(DeltaTime::default());
    create_asset_context(&mut over_world);
    let mut schedule = Schedule::default();

    let (spawn_request_tx, spawn_request_recv) = std::sync::mpsc::channel::<SpawnRequest>();
    let (spawn_result_sender, spawn_request_result_rx) = std::sync::mpsc::channel::<SpawnResult>();

    let ptr: &'static World = unsafe { std::mem::transmute(&over_world) };
    std::thread::spawn(move || {
        let rt = tokio::runtime::Runtime::new().expect("Failed to create tokio runtime");

        rt.block_on(async {
            let server = Server::new(("127.0.0.1", 8000), ptr, spawn_request_tx, spawn_request_result_rx).await.expect("Failed to open the server");
            server.recv_clients().await;
        });
    });

    let players_canal = std::sync::mpsc::channel::<Packet>();
    over_world.insert_non_send(PacketReceiver(players_canal.1));
    let (send_all_tx, _) = broadcast::channel::<Packet>(30);
    over_world.insert_non_send(send_all_tx.clone());

    // Add our system to the schedule
    schedule
        .add_systems(script_test)
        .add_systems(dispatch)
        .add_systems(iter)
        .add_systems(build_snapshot.pipe(inform_players));

    sleep(Duration::from_secs(5));

    let mut last;
    loop {
        last = Instant::now();
        match spawn_request_recv.try_recv() {
            Ok(request) => {
                match request {
                    SpawnRequest::SPAWN => {
                        let player_canal = mpsc::channel::<Packet>(200);
                        let id = over_world.spawn((Position([0.0, 20.0, 0.0]), Velocity([0.0, -9.81, 0.0]), ColliderType::CUBOID([0.495, 0.9, 0.495]), Sender(player_canal.0))).id();
                        println!("Player {} spawned.", id);
                        spawn_result_sender.send(SpawnResult::SUCCESS(id.to_bits(), players_canal.0.clone(), (player_canal.1, send_all_tx.subscribe()))).expect("Failed to send spawn result");
                    }
                    SpawnRequest::DESPAWN(entity) => {
                        let _ = over_world.despawn(entity);
                        println!("Player {} despawned.", entity);
                    }
                }
            }
            Err(_) => {}
        }
        schedule.run(&mut over_world);

        ***over_world.get_resource_mut::<DeltaTime>().unwrap() = Instant::now().duration_since(last).as_secs_f64();
    }
}