mod collision;

use bevy::ecs::prelude::{Res, Query};
use bevy::prelude::Time;
use nalgebra::VectorViewMut3;
use collision::collider::Collider;
use shared::*;

const F64_MIN: f64 = 0.0000001;

pub fn iter(query: Query<(&mut Position, &mut Velocity, &ColliderType)>, scene: Res<Scene>, elta_time: Res<Time>) {
    let mut entity_collider;
    let mut velocity: VectorViewMut3<f64>;
    let mut pos: VectorViewMut3<f64>;
    let scene = &scene;

    let dt = elta_time.delta().as_secs_f64();
    println!("Delta time = {dt}");

    for (mut position, mut velociti, collider_type) in query {
        entity_collider = Collider::from(collider_type);

        velocity = VectorViewMut3::from_slice(&mut velociti.0);
        pos = VectorViewMut3::from_slice(&mut position.0);

        let size = entity_collider.as_cuboid().unwrap();
        pos.y += velocity.y * dt;
        if velocity.y > -9.81 {
            velocity.y += -9.81
        }

        let solid = |x: i32, y: i32, z: i32| {
            let (chunk, i) = get_voxel(x, y, z);
            scene.get(&chunk).map_or(false, |c| c[i] != 0)
        };

        let max_x = (pos.x + size.x).floor() as i32;
        let max_y = (pos.y + size.y).floor() as i32;
        let max_z = (pos.z + size.z).floor() as i32;

        let min_x = (pos.x - size.x).floor() as i32;
        let min_y = (pos.y - size.y).floor() as i32;
        let min_z = (pos.z - size.z).floor() as i32;

        for x in min_x..=max_x {
            for z in min_z..=max_z {
                if solid(x, max_y, z) {
                    pos.y = max_y as f64 - size.y - F64_MIN;
                }
                if solid(x, min_y, z) {
                    pos.y = min_y as f64 + size.y + 1.0 + F64_MIN;
                }
            }
        }

        pos.x += velocity.x * dt;
        velocity.x = 0.0;

        let max_x = (pos.x + size.x).floor() as i32;
        let max_y = (pos.y + size.y).floor() as i32;
        let max_z = (pos.z + size.z).floor() as i32;

        let min_x = (pos.x - size.x).floor() as i32;
        let min_y = (pos.y - size.y).floor() as i32;
        let min_z = (pos.z - size.z).floor() as i32;

        for y in min_y..=max_y {
            for z in min_z..=max_z {
                if solid(max_x, y, z) {
                    pos.x = max_x as f64 - size.x - F64_MIN;
                }
                if solid(min_x, y, z) {
                    pos.x = min_x as f64 + size.x + 1.0 + F64_MIN;
                }
            }
        }

        pos.z += velocity.z * dt;
        velocity.z = 0.0;

        let max_x = (pos.x + size.x).floor() as i32;
        let max_y = (pos.y + size.y).floor() as i32;
        let max_z = (pos.z + size.z).floor() as i32;

        let min_x = (pos.x - size.x).floor() as i32;
        let min_y = (pos.y - size.y).floor() as i32;
        let min_z = (pos.z - size.z).floor() as i32;

        for x in min_x..=max_x {
            for y in min_y..=max_y {
                if solid(x, y, max_z) {
                    pos.z = max_z as f64 - size.z - F64_MIN;
                }
                if solid(x, y, min_z) {
                    pos.z = min_z as f64 + size.z + 1.0 + F64_MIN;
                }
            }
        }
    }
}