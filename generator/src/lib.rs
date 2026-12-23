mod perlin;

use perlin::PerlinNoise;

fn get_block_index(x: u8, y: u8, z: u8) -> usize {
    ((y as i32 * (64 * 64)) + (64 * z as i32) + x as i32) as usize
}

pub fn generate(chunk_x: i32, chunk_z: i32) -> Box<[u32; 64 * 64 * 64]> {
    let mut chunk = Box::new([0u32; 64 * 64 * 64]);
    let noise = PerlinNoise::new(4_739_169_387);
    let zoom = 0.023;

    for x in 0..64 {
        for z in 0..64 {
            for y in 0..=(noise.noise2d(((chunk_x * 64) as f64 + x as f64) * zoom, ((chunk_z * 64) as f64 + z as f64) * zoom) * 20.0) as u8 {
                chunk[get_block_index(x, y, z)] = if y < 3 { 1 } else { 2 };
            }
        }
    }

    println!("Chunk ({chunk_x}, {chunk_z}) generated");
    chunk
}