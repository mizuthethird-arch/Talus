use std::collections::HashMap;
use std::env;
use std::io::{self, Read, Write};
use std::net::TcpStream;
use std::process::ExitCode;
use std::time::{Duration, Instant};

use flate2::Compression;
use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;
use pumpkin_data::entity::EntityType;
use pumpkin_data::item::Item;
use pumpkin_data::item_stack::ItemStack;
use pumpkin_protocol::codec::item_stack_seralizer::ItemStackSerializer;
use pumpkin_protocol::java::client::config::{CConfigDisconnect, CFinishConfig, CKnownPacks};
use pumpkin_protocol::java::client::login::{CLoginDisconnect, CLoginSuccess, CSetCompression};
use pumpkin_protocol::java::client::play::{
    CBlockUpdate, CChunkData, CKeepAlive as CPlayKeepAlive, CLogin as CJoinGame, CMultiBlockUpdate,
    CPlayDisconnect, CPlayerPosition, CSetEntityMetadata, CSpawnEntity,
};
use pumpkin_protocol::java::packet_encoder::serialize_packet;
use pumpkin_protocol::java::server::config::{
    SAcknowledgeFinishConfig, SClientInformationConfig, SKnownPacks,
};
use pumpkin_protocol::java::server::handshake::SHandShake;
use pumpkin_protocol::java::server::login::{SLoginAcknowledged, SLoginStart};
use pumpkin_protocol::java::server::play::{
    SAttack, SChatCommand, SChatMessage, SConfirmTeleport, SKeepAlive, SPlayerAction,
    SPlayerLoaded, SPlayerPositionRotation, SSetCreativeSlot, SSetHeldItem, SUseItemOn,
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
const ZOMBIE_MAX_HEALTH: f32 = 20.0;
const FRAME_TIMEOUT: Duration = Duration::from_secs(5);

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
        let buffer = read_frame(&mut self.stream)?;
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

    fn pump(
        &mut self,
        duration: Duration,
        updates: &mut Vec<(BlockPos, i32)>,
        blocks: &mut HashMap<(i32, i32, i32), i32>,
    ) -> io::Result<()> {
        self.stream
            .set_read_timeout(Some(Duration::from_millis(100)))?;
        let deadline = Instant::now() + duration;
        while Instant::now() < deadline {
            match self.recv() {
                Ok((id, payload)) => handle_play_packet(self, id, &payload, updates, blocks)?,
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
    blocks: &mut HashMap<(i32, i32, i32), i32>,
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
        set_block(blocks, location.0.x, location.0.y, location.0.z, state_id);
    } else if id == CMultiBlockUpdate::to_id(VERSION) {
        let mut slice = payload;
        let multi = CMultiBlockUpdate::read(&mut slice, &VERSION).map_err(io::Error::other)?;
        for (pos, state_id) in multi.updates {
            updates.push((pos, i32::from(state_id.as_u16())));
            set_block(
                blocks,
                pos.0.x,
                pos.0.y,
                pos.0.z,
                i32::from(state_id.as_u16()),
            );
        }
    } else if id == CChunkData::to_id(VERSION) {
        parse_chunk_data(payload, blocks)?;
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
    let mut blocks: HashMap<(i32, i32, i32), i32> = HashMap::new();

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
                let packet = CSetCompression::read(&mut slice, &VERSION)
                    .map_err(|error| error.to_string())?;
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
            handle_play_packet(&mut bot, id, &payload, &mut updates, &mut blocks)
                .map_err(|error| format!("play: {error}"))?;
        }

        if let Some(spawn) = spawn_position
            && !sent_actions
        {
            sent_actions = true;
            if env::var("TALUS_BOT_SCENARIO").as_deref() == Ok("attack") {
                attack_scenario(&mut bot, spawn)?;
                break;
            }
            perform_actions(
                &mut bot,
                spawn,
                position,
                yaw,
                pitch,
                &mut updates,
                &mut blocks,
            )?;
            break;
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
    _spawn: Vector3<f64>,
    mut position: Vector3<f64>,
    yaw: f32,
    pitch: f32,
    updates: &mut Vec<(BlockPos, i32)>,
    blocks: &mut HashMap<(i32, i32, i32), i32>,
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
        bot.pump(Duration::from_millis(60), updates, blocks)
            .map_err(|error| format!("walk pump failed: {error}"))?;
    }

    let target = pick_solid_target(blocks, position).ok_or_else(|| {
        format!(
            "no solid block above a solid block found in {} observed blocks",
            blocks.len()
        )
    })?;
    let below = BlockPos::new(target.0.x, target.0.y - 1, target.0.z);
    let mut sequence = 0;
    for status in [0, 2] {
        bot.send(&SPlayerAction {
            status: VarInt(status),
            position: target,
            face: 1,
            sequence: VarInt(sequence),
        })
        .map_err(|error| format!("break failed: {error}"))?;
        sequence += 1;
    }
    bot.pump(Duration::from_millis(400), updates, blocks)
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
    bot.send(&SUseItemOn {
        hand: VarInt(0),
        position: below,
        face: VarInt(1),
        cursor_pos: Vector3::new(0.5, 1.0, 0.5),
        inside_block: false,
        is_against_world_border: false,
        sequence: VarInt(sequence),
    })
    .map_err(|error| format!("place failed: {error}"))?;
    let place_deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < place_deadline
        && !updates
            .iter()
            .any(|(pos, state)| *pos == target && *state != 0)
    {
        bot.pump(Duration::from_millis(100), updates, blocks)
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
    bot.pump(Duration::from_millis(300), updates, blocks)
        .map_err(|error| format!("chat pump failed: {error}"))?;

    let broke = updates
        .iter()
        .any(|(pos, state)| *pos == target && *state == 0);
    let placed = updates
        .iter()
        .any(|(pos, state)| *pos == target && *state != 0);
    if !broke {
        return Err(format!(
            "no air block update observed for the broken block at {target:?}"
        ));
    }
    if !placed {
        return Err(format!(
            "no block update observed for the placed block at {target:?}; updates={updates:?}"
        ));
    }
    Ok(())
}

/// Waits for a frame within the stream's read timeout, then reads the rest of it without one so a timeout never splits a frame.
fn read_frame(stream: &mut TcpStream) -> io::Result<Vec<u8>> {
    let mut first = [0u8; 1];
    stream.read_exact(&mut first)?;
    let wait_timeout = stream.read_timeout()?;
    stream.set_read_timeout(Some(FRAME_TIMEOUT))?;
    let frame = read_frame_rest(stream, first[0]);
    stream.set_read_timeout(wait_timeout)?;
    frame
}

fn read_frame_rest(stream: &mut TcpStream, first: u8) -> io::Result<Vec<u8>> {
    let length = read_varint(&mut [first].as_slice().chain(&mut *stream))?;
    if length < 0 || length as usize > 16 * 1024 * 1024 {
        return Err(io::Error::other(format!("bad packet length {length}")));
    }
    let mut buffer = vec![0u8; length as usize];
    stream.read_exact(&mut buffer)?;
    Ok(buffer)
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
    if let Ok(name) = env::var("TALUS_BOT_NAME")
        && !name.is_empty()
    {
        return name;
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

fn set_block(blocks: &mut HashMap<(i32, i32, i32), i32>, x: i32, y: i32, z: i32, state_id: i32) {
    if state_id == 0 {
        blocks.remove(&(x, y, z));
    } else {
        blocks.insert((x, y, z), state_id);
    }
}

fn pick_solid_target(
    blocks: &HashMap<(i32, i32, i32), i32>,
    player_pos: Vector3<f64>,
) -> Option<BlockPos> {
    let mut best: Option<((i32, i32, i32), f64)> = None;
    for (&(x, y, z), &state) in blocks.iter() {
        if state == 0 {
            continue;
        }
        if !blocks.get(&(x, y - 1, z)).is_some_and(|&b| b != 0) {
            continue;
        }
        let dist = (x as f64 + 0.5 - player_pos.x).powi(2)
            + (y as f64 + 0.5 - (player_pos.y + 0.9)).powi(2)
            + (z as f64 + 0.5 - player_pos.z).powi(2);
        if !(2.25..=20.25).contains(&dist) {
            continue;
        }
        if best.is_none_or(|(_, bd)| dist < bd) {
            best = Some(((x, y, z), dist));
        }
    }
    best.map(|((x, y, z), _)| BlockPos::new(x, y, z))
}

fn read_u8_slice(slice: &mut &[u8]) -> io::Result<u8> {
    if slice.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::UnexpectedEof,
            "eof reading u8",
        ));
    }
    let val = slice[0];
    *slice = &slice[1..];
    Ok(val)
}

fn read_i32_be_slice(slice: &mut &[u8]) -> io::Result<i32> {
    if slice.len() < 4 {
        return Err(io::Error::new(
            io::ErrorKind::UnexpectedEof,
            "eof reading i32",
        ));
    }
    let val = i32::from_be_bytes([slice[0], slice[1], slice[2], slice[3]]);
    *slice = &slice[4..];
    Ok(val)
}

fn read_u64_be_slice(slice: &mut &[u8]) -> io::Result<u64> {
    if slice.len() < 8 {
        return Err(io::Error::new(
            io::ErrorKind::UnexpectedEof,
            "eof reading u64",
        ));
    }
    let val = u64::from_be_bytes([
        slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7],
    ]);
    *slice = &slice[8..];
    Ok(val)
}

fn skip_bytes_slice(slice: &mut &[u8], len: usize) -> io::Result<()> {
    if slice.len() < len {
        return Err(io::Error::new(
            io::ErrorKind::UnexpectedEof,
            "eof skipping bytes",
        ));
    }
    *slice = &slice[len..];
    Ok(())
}

fn read_paletted_container(
    slice: &mut &[u8],
    entry_count: usize,
    max_indirect_bits: u8,
) -> io::Result<Vec<i32>> {
    let bits = read_u8_slice(slice)?;
    if bits == 0 {
        let value = read_varint_slice(slice)?;
        return Ok(vec![value; entry_count]);
    }
    let palette = if bits <= max_indirect_bits {
        let palette_len = read_varint_slice(slice)?.max(0) as usize;
        let mut pal = Vec::with_capacity(palette_len);
        for _ in 0..palette_len {
            pal.push(read_varint_slice(slice)?);
        }
        Some(pal)
    } else {
        None
    };

    let entries_per_long = 64 / (bits as usize);
    let long_count = entry_count.div_ceil(entries_per_long);
    let mut longs = Vec::with_capacity(long_count);
    for _ in 0..long_count {
        longs.push(read_u64_be_slice(slice)?);
    }

    let mask = (1u64 << bits) - 1;
    let mut result = Vec::with_capacity(entry_count);
    for idx in 0..entry_count {
        let long_idx = idx / entries_per_long;
        let bit_offset = (idx % entries_per_long) * (bits as usize);
        let raw = ((longs[long_idx] >> bit_offset) & mask) as usize;
        let state = match &palette {
            Some(pal) => pal.get(raw).copied().unwrap_or(0),
            None => raw as i32,
        };
        result.push(state);
    }
    Ok(result)
}

fn parse_chunk_data(payload: &[u8], blocks: &mut HashMap<(i32, i32, i32), i32>) -> io::Result<()> {
    let mut slice = payload;
    let chunk_x = read_i32_be_slice(&mut slice)?;
    let chunk_z = read_i32_be_slice(&mut slice)?;

    let heightmap_count = read_varint_slice(&mut slice)?.max(0) as usize;
    for _ in 0..heightmap_count {
        let _index = read_varint_slice(&mut slice)?;
        let long_count = read_varint_slice(&mut slice)?.max(0) as usize;
        skip_bytes_slice(&mut slice, long_count * 8)?;
    }

    let data_len = read_varint_slice(&mut slice)?.max(0) as usize;
    if slice.len() < data_len {
        return Err(io::Error::new(
            io::ErrorKind::UnexpectedEof,
            "eof reading chunk data",
        ));
    }
    let mut section_slice = &slice[..data_len];
    let mut section_idx = 0i32;
    let base_x = chunk_x * 16;
    let base_z = chunk_z * 16;

    while !section_slice.is_empty() {
        skip_bytes_slice(&mut section_slice, 2)?; // block_count (i16)
        skip_bytes_slice(&mut section_slice, 2)?; // liquid_count (i16), new in 26.1
        let states = read_paletted_container(&mut section_slice, 4096, 8)?;
        let _biomes = read_paletted_container(&mut section_slice, 64, 3)?;

        let base_y = -64 + section_idx * 16;
        for (idx, &state_id) in states.iter().enumerate() {
            if state_id != 0 {
                let x = (idx & 0xF) as i32;
                let z = ((idx >> 4) & 0xF) as i32;
                let y = ((idx >> 8) & 0xF) as i32;
                blocks.insert((base_x + x, base_y + y, base_z + z), state_id);
            }
        }
        section_idx += 1;
    }
    Ok(())
}

fn attack_scenario(bot: &mut Bot, spawn: Vector3<f64>) -> Result<(), String> {
    let summon = format!(
        "summon minecraft:zombie {} {} {}",
        spawn.x + 2.0,
        spawn.y,
        spawn.z
    );
    bot.send(&SChatCommand { command: &summon })
        .map_err(|error| format!("summon failed: {error}"))?;

    let zombie_type = i32::from(EntityType::ZOMBIE.id);
    let mut zombie: Option<i32> = None;
    let mut updates: Vec<(BlockPos, i32)> = Vec::new();
    let mut blocks: HashMap<(i32, i32, i32), i32> = HashMap::new();
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline && zombie.is_none() {
        let (id, payload) = bot
            .recv()
            .map_err(|error| format!("spawn wait failed: {error}"))?;
        if id == CSpawnEntity::to_id(VERSION) {
            let mut slice = &payload[..];
            let spawned = CSpawnEntity::read_packet_data(&mut slice, &VERSION)
                .map_err(|error| error.to_string())?;
            if spawned.r#type.0 == zombie_type {
                zombie = Some(spawned.entity_id.0);
            }
        } else {
            handle_play_packet(bot, id, &payload, &mut updates, &mut blocks)
                .map_err(|error| format!("spawn wait: {error}"))?;
        }
    }
    let zombie = zombie.ok_or("no zombie spawned within 10 seconds")?;

    let mut health: Option<f32> = None;
    pump_health(bot, Duration::from_millis(1500), zombie, &mut health)?;
    let start = health.unwrap_or(ZOMBIE_MAX_HEALTH);
    println!(
        "ZOMBIE id={zombie} health_start={start} (metadata observed: {})",
        health.is_some()
    );

    for hit in 1..=10 {
        let before = health.unwrap_or(start);
        bot.send(&SAttack {
            entity_id: VarInt(zombie),
        })
        .map_err(|error| format!("attack failed: {error}"))?;
        pump_health(bot, Duration::from_millis(500), zombie, &mut health)?;
        let after = health.unwrap_or(before);
        println!(
            "HIT {hit}: before={before} after={after} damage={}",
            before - after
        );
    }
    Ok(())
}

fn pump_health(
    bot: &mut Bot,
    duration: Duration,
    zombie: i32,
    health: &mut Option<f32>,
) -> Result<(), String> {
    let mut updates: Vec<(BlockPos, i32)> = Vec::new();
    let mut blocks: HashMap<(i32, i32, i32), i32> = HashMap::new();
    bot.stream
        .set_read_timeout(Some(Duration::from_millis(50)))
        .map_err(|error| error.to_string())?;
    let deadline = Instant::now() + duration;
    while Instant::now() < deadline {
        match bot.recv() {
            Ok((id, payload)) => {
                if id == CSetEntityMetadata::to_id(VERSION) {
                    let mut slice = &payload[..];
                    let metadata = CSetEntityMetadata::read(&mut slice, &VERSION)
                        .map_err(|error| error.to_string())?;
                    if metadata.entity_id.0 == zombie
                        && let Some(value) = parse_health(&metadata.metadata)
                    {
                        *health = Some(value);
                    }
                } else {
                    handle_play_packet(bot, id, &payload, &mut updates, &mut blocks)
                        .map_err(|error| format!("pump: {error}"))?;
                }
            }
            Err(error)
                if error.kind() == io::ErrorKind::WouldBlock
                    || error.kind() == io::ErrorKind::TimedOut => {}
            Err(error) => return Err(format!("pump receive failed: {error}")),
        }
    }
    bot.stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .map_err(|error| error.to_string())?;
    Ok(())
}

fn parse_health(mut metadata: &[u8]) -> Option<f32> {
    loop {
        let index = read_u8_slice(&mut metadata).ok()?;
        if index == 0xFF {
            return None;
        }
        let kind = read_varint_slice(&mut metadata).ok()?;
        match kind {
            0 => {
                read_u8_slice(&mut metadata).ok()?;
            }
            1 => {
                read_varint_slice(&mut metadata).ok()?;
            }
            3 => {
                let bits = read_i32_be_slice(&mut metadata).ok()?;
                if index == 9 {
                    return Some(f32::from_bits(bits as u32));
                }
            }
            _ => return None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{parse_health, pick_solid_target, read_frame};
    use pumpkin_util::math::position::BlockPos;
    use pumpkin_util::math::vector3::Vector3;
    use std::collections::HashMap;
    use std::io::Write;
    use std::net::{TcpListener, TcpStream};
    use std::thread;
    use std::time::Duration;

    #[test]
    fn frame_split_across_a_read_timeout_is_read_whole() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let writer = thread::spawn(move || {
            let (mut server, _) = listener.accept().unwrap();
            server.write_all(&[4, 1, 2]).unwrap();
            thread::sleep(Duration::from_millis(200));
            server.write_all(&[3, 4]).unwrap();
        });
        let mut client = TcpStream::connect(address).unwrap();
        client
            .set_read_timeout(Some(Duration::from_millis(50)))
            .unwrap();
        assert_eq!(read_frame(&mut client).unwrap(), vec![1, 2, 3, 4]);
        writer.join().unwrap();
    }

    #[test]
    fn health_metadata_entry_is_read() {
        assert_eq!(parse_health(&[9, 3, 0x41, 0xA0, 0, 0, 0xFF]), Some(20.0));
    }

    #[test]
    fn health_is_found_after_other_entries() {
        assert_eq!(
            parse_health(&[0, 0, 0, 9, 3, 0x40, 0x00, 0, 0, 0xFF]),
            Some(2.0)
        );
    }

    #[test]
    fn pick_solid_target_skips_blocks_inside_player_hitbox() {
        let player_pos = Vector3::new(10.5, 64.0, 10.5);
        let mut blocks = HashMap::new();
        blocks.insert((10, 63, 10), 1);
        blocks.insert((10, 64, 10), 1);
        blocks.insert((12, 63, 10), 1);
        blocks.insert((12, 64, 10), 1);
        assert_eq!(
            pick_solid_target(&blocks, player_pos),
            Some(BlockPos::new(12, 64, 10))
        );
    }
}
