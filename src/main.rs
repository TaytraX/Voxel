mod networking;

use bevy_ecs::prelude::*;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, RwLock};
use std::thread;
use std::time::{Duration, Instant};
use shared::*;
use physic::iter;
use networking::*;

const RENDER_DISTANCE: u8 = 16;

// fn ray_cast(pos: [f64; 3], forward: [f64; 3], scene: &HashMap<Coord<i32>, Box<[u32; 64 * 64 * 64]>>) -> Option<(ChunkPos, usize)> {
//     let x_inc = forward[0];
//     let y_inc = forward[1];
//     let z_inc = forward[2];
//
//     let mut x = pos[0];
//     let mut y = pos[1];
//     let mut z = pos[2];
//
//     loop {
//         x += x_inc;
//         y += y_inc;
//         z += z_inc;
//
//         let (chunk_pos, index) = get_voxel(x.floor() as i32, y.floor() as i32, z.floor() as i32);
//
//         let voxel = &scene.get(&chunk_pos)?[index];
//         if *voxel != 0 {
//             return Some((chunk_pos, index));
//         }
//     }
// }

fn gen_scene(scene: &mut HashMap<Coord<i32>, Box<[u32; 64 * 64 * 64]>>) {
    let rd = RENDER_DISTANCE as i16;
    let max: u32 = (rd as u32 + 1) * (rd as u32 + 1);
    for x in -rd..=rd {
        for z in -rd..=rd {
            if (x * x + z * z) as u32 <= max {
                scene.insert(Coord::new(x as i32, 0, z as i32), generator::generate(x as i32, z as i32));
            }
        }
    }
}

fn main() {
    let mut scene = Scene::default();

    let mut over_world = World::new();

    gen_scene(&mut scene);

    thread::sleep(Duration::from_secs(10));

    over_world.insert_resource(scene);
    over_world.insert_resource(DeltaTime::default());
    let mut schedule = Schedule::default();

    let mut last;

    let world = Arc::new(RwLock::new(over_world));

    let word_s = Arc::clone(&world);
    let server = Arc::new(Mutex::new(Server::new(9108).unwrap()));

    {
        let client = server.lock().unwrap().listen().unwrap();
        println!("New player connected");
        server.lock().unwrap().integrate(client, &word_s.read().unwrap().get_resource::<Scene>().unwrap());
    }

    let player = world.write().unwrap().spawn((Position([0.0, 10.0, 0.0]), Velocity([0.0; 3]), ColliderType::CUBOID([0.5, 1.0, 0.5]))).id();

    let net = Arc::clone(&world);
    thread::spawn(move || loop {
        let pos = net.read().unwrap().get::<Position>(player).unwrap().0;
        server.lock().unwrap().send(bytemuck::cast_slice(&[
            pos[0] as f32,
            pos[1] as f32,
            pos[2] as f32
        ])).unwrap();

        server.lock().unwrap().recv(&mut net.write().unwrap().get_mut::<Velocity>(player).unwrap().0).unwrap();
        if net.write().unwrap().get_mut::<Velocity>(player).unwrap().0[1] == 0.0 {
            net.write().unwrap().get_mut::<Velocity>(player).unwrap().0[1] = -9.81
        }
    });

    // Add our system to the schedule
    schedule.add_systems(iter);

    loop {
        last = Instant::now();

        println!("delta time = {}", *world.write().unwrap().get_resource_mut::<DeltaTime>().unwrap());
        schedule.run(world.write().as_mut().unwrap());
        println!("{:?}", world.read().unwrap().get::<Position>(player).unwrap().0);

        ***world.write().unwrap().get_resource_mut::<DeltaTime>().unwrap() = Instant::now().duration_since(last).as_secs_f64();
    }
}