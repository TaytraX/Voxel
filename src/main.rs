mod networking;

use std::collections::HashMap;
use rapier3d::prelude::*;
use nalgebra::Vector3;
use crate::networking::Server;

const RENDER_DISTANCE: u8 = 16;

pub trait Component: 'static {
    const NAME: &'static str;

    fn component_name(&self) -> &'static str {
        Self::NAME
    }
}

fn gen_scene(scene: &mut HashMap<Vector3<i32>, Box<[u32; 64 * 64 * 64]>>) {
    let rd = RENDER_DISTANCE as i16;
    let max: u32 = (rd as u32 + 1) * (rd as u32 + 1);
    for x in -rd..=rd {
        for z in -rd..=rd {
            if (x * x + z * z) as u32 <= max {
                scene.insert(Vector3::new(x as i32, 0, z as i32), generator::generate(x as i32, z as i32));
            }
        }
    }
}

fn get_block_axis(index: usize) -> Vector3<i32> {
    let x = index % 64;
    let z = (index / 64) % 64;
    let y = index / (64 * 64);
    Vector3::new(x as i32, y as i32, z as i32)
}

fn main() {
    let mut scene: HashMap<Vector3<i32>, Box<[u32; 64 * 64 * 64]>> = HashMap::new();
    gen_scene(&mut scene);

    let mut bodies = RigidBodySet::new();
    let mut colliders = ColliderSet::new();

    for index in 0..64 * 64 * 64 {
        if scene.get(&Vector3::new(0, 0, 0)).unwrap()[index] != 0 {
            let coll = get_block_axis(index);
            colliders.insert(ColliderBuilder::cuboid(0.5, 0.5, 0.5).translation(rapier3d::math::Vector3::new(coll.x as f32, coll.y as f32, coll.z as f32)));
        }
    }

    println!("en attente d'un client...");
    let mut server = Server::new(7878).unwrap();
    println!("Client connecté");

    let rd = RENDER_DISTANCE as i16;
    let max: u32 = (rd as u32 + 1) * (rd as u32 + 1);
    for x in -rd..=rd {
        for z in -rd..=rd {
            if (x * x + z * z) as u32 <= max {
                server.send_chunk(scene.get(&Vector3::new(x as i32, 0, z as i32)).unwrap()).unwrap();
            }
        }
    }

    // Balle dynamique
    let ball = bodies.insert(
        RigidBodyBuilder::dynamic().translation(vector![0.0, 10.0, 0.0].into()).build(),
    );
    colliders.insert_with_parent(
        ColliderBuilder::cuboid(0.5, 1.0, 0.5).restitution(0.7).build(),
        ball,
        &mut bodies,
    );

    let gravity = vector![0.0, -9.81, 0.0];
    let params = IntegrationParameters::default();
    let mut pipeline = PhysicsPipeline::new();
    let mut islands = IslandManager::new();
    let mut broad_phase = DefaultBroadPhase::new();
    let mut narrow_phase = NarrowPhase::new();
    let mut impulse_joints = ImpulseJointSet::new();
    let mut multibody_joints = MultibodyJointSet::new();
    let mut ccd = CCDSolver::new();
    let mut solft_body = SoftBodySet::new();

    let mut vel = rapier3d::math::Vector3::new(0.0, 0.0, 0.0);
    loop {
        pipeline.step(
            gravity.into(), &params, &mut islands, &mut broad_phase, &mut narrow_phase,
            &mut bodies, &mut colliders, &mut impulse_joints, &mut multibody_joints,
            &mut solft_body, &mut ccd, &(), &(),
        );

        let pos = &mut bodies[ball].translation();

        server.send(pos).unwrap();
        server.recv(&mut vel).unwrap();
        bodies[ball].set_linvel(vel, true);

        println!("´{}", pos.y);
    }
}