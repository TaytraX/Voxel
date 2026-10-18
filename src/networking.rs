use std::io;
use std::io::{Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use shared::Scene;

#[repr(u8)]
pub enum Protocol {
    PlayerMovement = 0,
    EntityPosition = 1,
    NewChunk = 2,
    BlockBreak = 3,
    BlockPlace = 4
}

impl Into<u8> for Protocol {
    fn into(self) -> u8 {
        self as u8
    }
}

impl From<u8> for Protocol {
    fn from(value: u8) -> Self {
        match value {
            0 => Protocol::PlayerMovement,
            1 => Protocol::EntityPosition,
            2 => Protocol::NewChunk,
            3 => Protocol::BlockBreak,
            4 => Protocol::BlockPlace,
            _ => panic!("Not handled protocol")
        }
    }
}

pub struct Packet {
    pub protocol: Protocol,
    pub data: Vec<u8>
}

impl Default for Packet {
    fn default() -> Self {
        Self {
            protocol: Protocol::NewChunk,
            data: Vec::new()
        }
    }
}

pub struct Server {
    listener: TcpListener,
    client: Option<TcpStream>,
}

impl Server {
    /// Se met à l'écoute sur le port (sans bloquer).
    pub fn new(port: u16) -> io::Result<Self> {
        let listener = TcpListener::bind(("127.0.0.1", port))?;

        Ok(Self { listener, client: None })
    }

    fn client(&mut self) -> io::Result<&mut TcpStream> {
        self.client.as_mut().ok_or_else(|| {
            io::Error::new(io::ErrorKind::NotConnected, "aucun client connecté")
        })
    }

    pub fn listen(&mut self) -> io::Result<TcpStream> {
        let client = Some(self.listener.accept()?.0);
        client.as_ref().unwrap().set_nodelay(true)?;

        Ok(client.unwrap())
    }

    pub fn recv(&mut self, data: &mut [f64; 3]) -> io::Result<()> {
        let mut buf = [0u8; 12];
        self.client()?.read_exact(&mut buf)?;

        *data = [
            f32::from_le_bytes(buf[0..4].try_into().unwrap()) as f64,
            f32::from_le_bytes(buf[4..8].try_into().unwrap()) as f64,
            f32::from_le_bytes(buf[8..12].try_into().unwrap()) as f64,
        ];

        Ok(())
    }

    pub fn integrate(&mut self, client: TcpStream, scene: &Scene) {
        self.client = Some(client);
        for (_, chunk)in scene.iter() {
            self.send_chunk(chunk).unwrap();
        }

        let mut ready = [0u8; 1];
        self.client().unwrap().read_exact(&mut ready).unwrap();
    }

    pub fn send(&mut self, data: &[u8]) -> io::Result<()> {
        self.client()?.write_all(data)?;

        Ok(())
    }

    pub fn send_chunk(&mut self, chunk: &[u32; 64 * 64 * 64]) -> io::Result<()> {
        self.client()?.write_all(bytemuck::cast_slice(chunk))?;
        Ok(())
    }
}