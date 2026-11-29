use std::env;
use std::io::{self, Read, Write};
use std::net::TcpStream;
use std::process::ExitCode;
use std::time::{Duration, Instant};

use flate2::Compression;
use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;
use pumpkin_data::item::Item;
use pumpkin_data::item_stack::ItemStack;
use pumpkin_protocol::codec::item_stack_seralizer::ItemStackSerializer;
use pumpkin_protocol::java::client::config::{CConfigDisconnect, CFinishConfig, CKnownPacks};
use pumpkin_protocol::java::client::login::{CLoginDisconnect, CLoginSuccess, CSetCompression};
use pumpkin_protocol::java::client::play::{
    CBlockUpdate, CKeepAlive as CPlayKeepAlive, CLogin as CJoinGame, CPlayDisconnect,
    CPlayerPosition,
};
use pumpkin_protocol::java::packet_encoder::serialize_packet;
use pumpkin_protocol::java::server::config::{
    SAcknowledgeFinishConfig, SClientInformationConfig, SKnownPacks,
};
use pumpkin_protocol::java::server::handshake::SHandShake;
use pumpkin_protocol::java::server::login::{SLoginAcknowledged, SLoginStart};
use pumpkin_protocol::java::server::play::{
    SChatMessage, SConfirmTeleport, SKeepAlive, SPlayerAction, SPlayerLoaded,
    SPlayerPositionRotation, SSetCreativeSlot, SSetHeldItem, SUseItemOn,
};
use pumpkin_protocol::{
    ClientPacket, ConnectionState, MultiVersionJavaPacket, ServerPacket, VarInt,
};
use pumpkin_util::math::position::BlockPos;
use pumpkin_util::math::vector3::Vector3;
use pumpkin_util::version::JavaMinecraftVersion;
use uuid::Uuid;

const VERSION: JavaMinecraftVersion = JavaMinecraftVersion::V_26_3;
const BOT_UUID: Uuid = Uuid::from_u128(0x7461_6c75_7300_0000_0000_0000_0000_00b0);
const ON_GROUND: u8 = 0x01;

struct Bot {
    stream: TcpStream,
    compression: Option<usize>,
}

impl Bot {
    fn connect(host: &str, port: u16) -> io::Result<Self> {
        let stream = TcpStream::connect((host, port))?;
        stream.set_nodelay(true)?;
        stream.set_read_timeout(Some(Duration::from_secs(5)))?;
        Ok(Self {
            stream,
            compression: None,
        })
    }

    fn send<P: ClientPacket + ?Sized>(&mut self, packet: &P) -> io::Result<()> {
        let data = serialize_packet(packet, &VERSION).map_err(io::Error::other)?;
        let mut frame = Vec::new();
        match self.compression {
            Some(threshold) if data.len() >= threshold => {
                let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
                encoder.write_all(&data)?;
                let compressed = encoder.finish()?;
                let mut payload = Vec::new();
                write_varint(&mut payload, data.len() as i32);
                payload.extend_from_slice(&compressed);
                write_varint(&mut frame, payload.len() as i32);
                frame.extend_from_slice(&payload);
            }
            Some(_) => {
                let mut payload = Vec::new();
                write_varint(&mut payload, 0);
                payload.extend_from_slice(&data);
                write_varint(&mut frame, payload.len() as i32);
                frame.extend_from_slice(&payload);
            }
            None => {
                write_varint(&mut frame, data.len() as i32);
                frame.extend_from_slice(&data);
            }
        }
        self.stream.write_all(&frame)
    }

    fn recv(&mut self) -> io::Result<(i32, Vec<u8>)> {
        let length = read_varint(&mut self.stream)?;
        if length < 0 || length as usize > 16 * 1024 * 1024 {
            return Err(io::Error::other(format!("bad packet length {length}")));
        }
        let mut buffer = vec![0u8; length as usize];
        self.stream.read_exact(&mut buffer)?;
        let data = match self.compression {
            Some(_) => {
                let mut slice = &buffer[..];
                let decompressed_length = read_varint_slice(&mut slice)?;
                if decompressed_length == 0 {
                    slice.to_vec()
                } else {
                    let mut decoder = ZlibDecoder::new(slice);
                    let mut output = Vec::with_capacity(decompressed_length as usize);
                    decoder.read_to_end(&mut output)?;
                    output
                }
            }
            None => buffer,
        };
        let mut slice = &data[..];
        let packet_id = read_varint_slice(&mut slice)?;
        Ok((packet_id, slice.to_vec()))
    }

    fn pump(&mut self, duration: Duration, updates: &mut Vec<(BlockPos, i32)>) -> io::Result<()> {
        self.stream
            .set_read_timeout(Some(Duration::from_millis(100)))?;
        let deadline = Instant::now() + duration;
        while Instant::now() < deadline {
            match self.recv() {
                Ok((id, payload)) => handle_play_packet(self, id, &payload, updates)?,
                Err(error)
                    if error.kind() == io::ErrorKind::WouldBlock
                        || error.kind() == io::ErrorKind::TimedOut => {}
                Err(error) => return Err(error),
            }
        }
        self.stream.set_read_timeout(Some(Duration::from_secs(5)))?;
        Ok(())
    }
}

fn handle_play_packet(
    bot: &mut Bot,
    id: i32,
    payload: &[u8],
    updates: &mut Vec<(BlockPos, i32)>,
) -> io::Result<()> {
    if id == CPlayKeepAlive::to_id(VERSION) {
        let mut slice = payload;
        let keep_alive = CPlayKeepAlive::read(&mut slice, &VERSION).map_err(io::Error::other)?;
        bot.send(&SKeepAlive {
            keep_alive_id: keep_alive.keep_alive_id,
        })?;
    } else if id == CBlockUpdate::to_id(VERSION) {
        let mut slice = payload;
        let location = read_block_pos(&mut slice)?;
        let state_id = read_varint_slice(&mut slice)?;
        updates.push((location, state_id));
    } else if id == CPlayDisconnect::to_id(VERSION) {
        return Err(io::Error::other(format!(
            "server disconnected the bot in play: {}",
            String::from_utf8_lossy(payload)
        )));
    } else if id == CPlayerPosition::to_id(VERSION) {
        let mut slice = payload;
        let position = CPlayerPosition::read(&mut slice, &VERSION).map_err(io::Error::other)?;
        bot.send(&SConfirmTeleport {
            teleport_id: position.teleport_id,
            position: position.position,
            yaw: position.yaw,
            pitch: position.pitch,
        })?;
    } else if id == CJoinGame::to_id(VERSION) {
        bot.send(&SPlayerLoaded)?;
    }
    Ok(())
}

fn run(host: &str, port: u16) -> Result<(), String> {
    let mut bot = Bot::connect(host, port).map_err(|error| format!("connect failed: {error}"))?;

    bot.send(&SHandShake {
        protocol_version: VarInt(VERSION.protocol_version()),
        server_address: host.into(),
        server_port: port,
        next_state: ConnectionState::Login,
    })
    .map_err(|error| format!("handshake failed: {error}"))?;

    bot.send(&SLoginStart {
        name: bot_name().into(),
        uuid: BOT_UUID,
    })
    .map_err(|error| format!("login start failed: {error}"))?;

    let mut position = Vector3::new(0.0, 0.0, 0.0);
    let mut yaw = 0.0f32;
    let mut pitch = 0.0f32;
    let mut spawn_position: Option<Vector3<f64>> = None;
    let mut sent_actions = false;
    let mut updates: Vec<(BlockPos, i32)> = Vec::new();

    let deadline = Instant::now() + Duration::from_secs(120);
    let mut phase = "login";

    while Instant::now() < deadline {
        let (id, payload) = bot
            .recv()
            .map_err(|error| format!("{phase}: receive failed: {error}"))?;

        if phase == "login" {
            if id == CLoginDisconnect::to_id(VERSION) {
                return Err(format!(
                    "login: server disconnected the bot: {}",
                    read_string_lossy(&payload)
                ));
            }
            if id == CSetCompression::to_id(VERSION) {
                let mut slice = &payload[..];
                let packet =
                    CSetCompression::read(&mut slice, &VERSION).map_err(|error| error.to_string())?;
                bot.compression = Some(packet.threshold.0.max(0) as usize);
            } else if id == CLoginSuccess::to_id(VERSION) {
                bot.send(&SLoginAcknowledged)
                    .map_err(|error| format!("login acknowledged failed: {error}"))?;
                bot.send(&SClientInformationConfig {
                    locale: "en_us",
                    view_distance: 8,
                    chat_mode: VarInt(0),
                    chat_colors: true,
                    skin_parts: 0,
                    main_hand: VarInt(1),
                    text_filtering: false,
                    server_listing: false,
                })
                .map_err(|error| format!("client information failed: {error}"))?;
                phase = "config";
            }
            continue;
        }

        if phase == "config" {
            if id == CConfigDisconnect::to_id(VERSION) {
                return Err(format!(
                    "config: server disconnected the bot: {}",
                    read_string_lossy(&payload)
                ));
            }
            if id == CKnownPacks::to_id(VERSION) {
                bot.send(&SKnownPacks {
                    known_packs: Vec::new(),
                })
                .map_err(|error| format!("known packs failed: {error}"))?;
            } else if id == CFinishConfig::to_id(VERSION) {
                bot.send(&SAcknowledgeFinishConfig)
                    .map_err(|error| format!("ack finish config failed: {error}"))?;
                bot.send(&SPlayerLoaded)
                    .map_err(|error| format!("player loaded failed: {error}"))?;
                phase = "play";
            }
            continue;
        }

        if id == CPlayerPosition::to_id(VERSION) {
            let mut slice = &payload[..];
            let packet =
                CPlayerPosition::read(&mut slice, &VERSION).map_err(|error| error.to_string())?;
            bot.send(&SConfirmTeleport {
                teleport_id: packet.teleport_id,
                position: packet.position,
                yaw: packet.yaw,
                pitch: packet.pitch,
            })
            .map_err(|error| format!("confirm teleport failed: {error}"))?;
            position = packet.position;
            yaw = packet.yaw;
            pitch = packet.pitch;
            if spawn_position.is_none() {
                spawn_position = Some(packet.position);
            }
        } else {
            handle_play_packet(&mut bot, id, &payload, &mut updates)
                .map_err(|error| format!("play: {error}"))?;
        }

        if let Some(spawn) = spawn_position {
            if !sent_actions {
                sent_actions = true;
                perform_actions(&mut bot, spawn, position, yaw, pitch, &mut updates)?;
                break;
            }
        }
    }

    if !sent_actions {
        return Err("bot did not reach the play phase with a spawn position".to_string());
    }

    bot.stream.shutdown(std::net::Shutdown::Both).ok();
    println!("actions: walked 5 blocks, broke a block, placed a block, sent chat, disconnected");
    println!("block updates observed: {}", updates.len());
    Ok(())
}

fn perform_actions(
    bot: &mut Bot,
    spawn: Vector3<f64>,
    mut position: Vector3<f64>,
    yaw: f32,
    pitch: f32,
    updates: &mut Vec<(BlockPos, i32)>,
) -> Result<(), String> {
    for _ in 0..5 {
        position = Vector3::new(position.x + 1.0, position.y, position.z);
        bot.send(&SPlayerPositionRotation {
            position,
            yaw,
            pitch,
            collision: ON_GROUND,
        })
        .map_err(|error| format!("walk failed: {error}"))?;
        bot.pump(Duration::from_millis(60), updates)
            .map_err(|error| format!("walk pump failed: {error}"))?;
    }

    let base = BlockPos::new(
        spawn.x.floor() as i32 + 2,
        spawn.y.floor() as i32 - 1,
        spawn.z.floor() as i32,
    );
    let mut sequence = 0;
    for status in [0, 2] {
        bot.send(&SPlayerAction {
            status: VarInt(status),
            position: base,
            face: 1,
            sequence: VarInt(sequence),
        })
        .map_err(|error| format!("break failed: {error}"))?;
        sequence += 1;
    }
    bot.pump(Duration::from_millis(400), updates)
        .map_err(|error| format!("break pump failed: {error}"))?;

    let stone = Item::from_registry_key("minecraft:stone")
        .ok_or_else(|| "minecraft:stone is not in the pinned item registry".to_string())?;
    bot.send(&SSetCreativeSlot {
        slot: 36,
        clicked_item: ItemStackSerializer::from(ItemStack::new(1, stone)),
    })
    .map_err(|error| format!("creative slot failed: {error}"))?;
    bot.send(&SSetHeldItem { slot: 0 })
        .map_err(|error| format!("held item failed: {error}"))?;
    let faces: [(i32, i32, i32, i32, f32, f32, f32); 6] = [
        (0, -1, 0, 1, 0.5, 1.0, 0.5), // top face of the block below
        (0, 1, 0, 0, 0.5, 0.0, 0.5),  // bottom face of the block above
        (-1, 0, 0, 5, 0.0, 0.5, 0.5), // east face of the block west
        (1, 0, 0, 4, 1.0, 0.5, 0.5),  // west face of the block east
        (0, 0, -1, 3, 0.5, 0.5, 0.0), // south face of the block north
        (0, 0, 1, 2, 0.5, 0.5, 1.0),  // north face of the block south
    ];
    for (dx, dy, dz, face, cx, cy, cz) in faces {
        bot.send(&SUseItemOn {
            hand: VarInt(0),
            position: BlockPos::new(base.0.x + dx, base.0.y + dy, base.0.z + dz),
            face: VarInt(face),
            cursor_pos: Vector3::new(cx, cy, cz),
            inside_block: false,
            is_against_world_border: false,
            sequence: VarInt(sequence),
        })
        .map_err(|error| format!("place failed: {error}"))?;
        sequence += 1;
    }
    let place_deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < place_deadline
        && !updates.iter().any(|(pos, state)| *pos == base && *state != 0)
    {
        bot.pump(Duration::from_millis(100), updates)
            .map_err(|error| format!("place pump failed: {error}"))?;
    }

    bot.send(&SChatMessage {
        message: "talus bot online",
        timestamp: 0,
        salt: 0,
        signature: None,
        message_count: VarInt(0),
        acknowledged: &[0u8; 3],
        checksum: 0,
    })
    .map_err(|error| format!("chat failed: {error}"))?;
    bot.pump(Duration::from_millis(300), updates)
        .map_err(|error| format!("chat pump failed: {error}"))?;

    let broke = updates.iter().any(|(pos, state)| *pos == base && *state == 0);
    let placed = updates
        .iter()
        .any(|(pos, state)| *pos == base && *state != 0);
    if !broke {
        return Err(format!("no air block update observed for the broken block at {base:?}"));
    }
    if !placed {
        return Err(format!(
            "no block update observed for the placed block at {base:?}; updates={updates:?}"
        ));
    }
    Ok(())
}

fn read_varint(read: &mut impl Read) -> io::Result<i32> {
    let mut result = 0i32;
    let mut shift = 0;
    loop {
        let mut byte = [0u8; 1];
        read.read_exact(&mut byte)?;
        result |= i32::from(byte[0] & 0x7F) << shift;
        if byte[0] & 0x80 == 0 {
            return Ok(result);
        }
        shift += 7;
        if shift > 35 {
            return Err(io::Error::other("varint is too long"));
        }
    }
}

fn bot_name() -> String {
    if let Ok(name) = env::var("TALUS_BOT_NAME") {
        if !name.is_empty() {
            return name;
        }
    }
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0);
    format!("talusbot{}", seconds % 1_000_000)
}

fn read_string_lossy(payload: &[u8]) -> String {
    let mut slice = payload;
    match read_varint_slice(&mut slice) {
        Ok(length) if length >= 0 && (length as usize) <= slice.len() => {
            String::from_utf8_lossy(&slice[..length as usize]).to_string()
        }
        _ => String::from_utf8_lossy(payload).to_string(),
    }
}

fn read_block_pos(slice: &mut &[u8]) -> io::Result<BlockPos> {
    if slice.len() < 8 {
        return Err(io::Error::other("block position is truncated"));
    }
    let mut bytes = [0u8; 8];
    bytes.copy_from_slice(&slice[..8]);
    *slice = &slice[8..];
    let packed = i64::from_be_bytes(bytes);
    let x = (packed >> 38) as i32;
    let y = ((packed << 52) >> 52) as i32;
    let z = ((packed << 26) >> 38) as i32;
    Ok(BlockPos::new(x, y, z))
}

fn read_varint_slice(slice: &mut &[u8]) -> io::Result<i32> {
    let mut result = 0i32;
    let mut shift = 0;
    let mut consumed = 0;
    loop {
        if consumed >= slice.len() {
            return Err(io::Error::other("varint is truncated"));
        }
        let byte = slice[consumed];
        consumed += 1;
        result |= i32::from(byte & 0x7F) << shift;
        if byte & 0x80 == 0 {
            *slice = &slice[consumed..];
            return Ok(result);
        }
        shift += 7;
        if shift > 35 {
            return Err(io::Error::other("varint is too long"));
        }
    }
}

fn write_varint(out: &mut Vec<u8>, value: i32) {
    let mut value = value as u32;
    loop {
        let byte = (value & 0x7F) as u8;
        value >>= 7;
        if value == 0 {
            out.push(byte);
            return;
        }
        out.push(byte | 0x80);
    }
}

fn main() -> ExitCode {
    let mut arguments = env::args().skip(1);
    let host = arguments.next().unwrap_or_else(|| "127.0.0.1".to_string());
    let port = arguments
        .next()
        .and_then(|value| value.parse().ok())
        .unwrap_or(25565);

    match run(&host, port) {
        Ok(()) => {
            println!("GREEN: bot joined, acted and exited 0");
            ExitCode::SUCCESS
        }
        Err(error) => {
            println!("RED: {error}");
            ExitCode::FAILURE
        }
    }
}
