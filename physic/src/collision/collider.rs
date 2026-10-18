use nalgebra::{Vector3, VectorViewMut3};
use shared::ColliderType;

pub enum Collider {
    CUBOID(Vector3<f64>),            // demi-taille
    CONVEX(Vec<Vector3<f64>>),       // points du hull
    CAPSULE(Vector3<f64>),
}

impl Collider {
    pub fn detect(&self, pos: &VectorViewMut3<f64>, (other, other_pos): (&Self, &Vector3<f64>), axis: u8) -> bool {
        match (self, other) {
            (Collider::CUBOID(half_a), Collider::CUBOID(half_b)) => {
                let delta = (pos - other_pos).abs();
                let reach = half_a + half_b;

                if axis == 0 { return delta.x <= reach.x }
                if axis == 1 { return delta.y <= reach.y }
                if axis == 2 { return delta.z <= reach.z }
                
                false
            }
            (Collider::CAPSULE(_), Collider::CAPSULE(_)) => true,
            (Collider::CUBOID(_), Collider::CONVEX(_))
            | (Collider::CONVEX(_), Collider::CUBOID(_)) => true,
            (Collider::CONVEX(_), Collider::CAPSULE(_))
            | (Collider::CAPSULE(_), Collider::CONVEX(_)) => true,
            // Combinaisons restantes : CUBOID/CAPSULE et CONVEX/CONVEX
            _ => {true}//TODO,
        }
    }

    pub fn as_cuboid(&self) -> Option<&Vector3<f64>> {
        match self {
            Collider::CUBOID(h) => Some(h),
            _ => None,
        }
    }

    pub fn as_cuboid_mut(&mut self) -> Option<&mut Vector3<f64>> {
        match self {
            Collider::CUBOID(h) => Some(h),
            _ => None,
        }
    }
    
    pub fn data(&self) -> &Vector3<f64> {
        match self {
            Collider::CUBOID(half_s) => half_s,
            Collider::CAPSULE(half_s) => half_s,
            Collider::CONVEX(_) => { panic!("Convex data getter are none implemented") }
        }
    }
}

impl From<&ColliderType> for Collider {
    fn from(t: &ColliderType) -> Self {
        match t {
            ColliderType::CAPSULE(half) => Collider::CAPSULE(Vector3::from(*half)),
            ColliderType::CONVEX(pts) => {
                Collider::CONVEX(pts.iter().copied().map(Vector3::from).collect())
            }
            ColliderType::CUBOID(half) => Collider::CUBOID(Vector3::from(*half)),
        }
    }
}

impl From<ColliderType> for Collider {
    fn from(t: ColliderType) -> Self {
        Collider::from(&t)
    }
}