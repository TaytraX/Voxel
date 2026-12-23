mod networking;
mod player;
mod npc;

use std::time::Instant;
use bevy::prelude::*;
use bevy_mod_scripting::BMSPlugin;
use bevy_mod_scripting::prelude::{event_handler, LuaScriptingPlugin};
use tokio::sync::*;
use tokio::sync::mpsc::Receiver;
use shared::*;
use physic::iter;
use networking::network::*;
use crate::networking::{PacketReceiver, Packet};
use crate::npc::{load_script, run_on_update};
use crate::player::{build_snapshot, dispatch, inform_players};

const RENDER_DISTANCE: u8 = 8;

#[derive(Component)]
struct Sender(pub mpsc::Sender<Packet>);

pub type Waker = broadcast::Sender<Packet>;

fn gen_scene(mut scene: ResMut<Scene>) {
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
    let mut app = App::new();

    app.insert_resource(Scene::default());
    app.insert_resource(DeltaTime::default());

    let (spawn_request_tx, spawn_request_recv) = std::sync::mpsc::channel::<SpawnRequest>();
    let (spawn_result_sender, spawn_request_result_rx) = std::sync::mpsc::channel::<(u64, std::sync::mpsc::Sender<Packet>, (Receiver<Packet>, broadcast::Receiver<Packet>))>();

    let players_canal = std::sync::mpsc::channel::<Packet>();
    let (send_all_tx, _) = broadcast::channel::<Packet>(30);

    let ptr: &'static World = unsafe { std::mem::transmute(app.world()) };
    std::thread::spawn(move || {
        let rt = tokio::runtime::Runtime::new().expect("Failed to create tokio runtime");

        rt.block_on(async {
            let server = Server::new(("127.0.0.1", 8000), ptr, spawn_request_tx, spawn_request_result_rx).await.expect("Failed to open the server");
            server.recv_clients().await;
        });
    });

    let id = app.world_mut().spawn((Position([0.0, 0.0, 0.0]), Velocity([0.0, -9.81, 0.0]), ColliderType::CUBOID([0.495, 0.9, 0.495])));

    println!("Entity's is {}", id.id().to_bits() as i64);

    // Add our system to the schedule
    app
        .add_plugins((DefaultPlugins, BMSPlugin))
        .insert_non_send(PacketReceiver(players_canal.1))
        .insert_non_send(send_all_tx.clone())
        .add_systems(Startup, load_script)
        .add_systems(Startup, gen_scene)
        .add_systems(Update, run_on_update)
        .add_systems(Update, dispatch)
        .add_systems(Update, iter)
        .add_systems(Update, build_snapshot.pipe(inform_players));

    let mut last;
    loop {
        last = Instant::now();
        match spawn_request_recv.try_recv() {
            Ok(request) => {
                match request {
                    SpawnRequest::SPAWN => {
                        let player_canal = mpsc::channel::<Packet>(200);
                        let id = app.world_mut().spawn((Position([0.0, 0.0, 0.0]), Velocity([0.0, -9.81, 0.0]), ColliderType::CUBOID([0.495, 0.9, 0.495]), Sender(player_canal.0))).id();
                        println!("Player {} spawned.", id);
                        spawn_result_sender.send((id.to_bits(), players_canal.0.clone(), (player_canal.1, send_all_tx.subscribe()))).expect("Failed to send spawn result");
                    }
                    SpawnRequest::DESPAWN(entity) => {
                        let _ = app.world_mut().despawn(entity);
                        println!("Player {} despawned.", entity);
                    }
                }
            }
            Err(_) => {}
        }
        app.update();

        **app.world_mut().get_resource_mut::<DeltaTime>().unwrap() = Instant::now().duration_since(last).as_secs_f64();
    }
}