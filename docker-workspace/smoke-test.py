#!/usr/bin/env python3
import json
import socket
import struct
import sys
import time

DEFAULT_HOST = "127.0.0.1"
DEFAULT_PORT = 25565
PROTOCOL_VERSION = -1


def encode_varint(value: int) -> bytes:
    value &= 0xFFFFFFFF
    out = bytearray()
    while True:
        byte = value & 0x7F
        value >>= 7
        if value:
            out.append(byte | 0x80)
        else:
            out.append(byte)
            return bytes(out)


def decode_varint(sock: socket.socket) -> int:
    result = 0
    shift = 0
    while True:
        raw = sock.recv(1)
        if not raw:
            raise ConnectionError("connection closed while reading a varint")
        byte = raw[0]
        result |= (byte & 0x7F) << shift
        if not byte & 0x80:
            return result
        shift += 7
        if shift > 35:
            raise ValueError("varint is too long")


def read_exact(sock: socket.socket, length: int) -> bytes:
    data = bytearray()
    while len(data) < length:
        chunk = sock.recv(length - len(data))
        if not chunk:
            raise ConnectionError("connection closed while reading a packet")
        data.extend(chunk)
    return bytes(data)


def read_packet(sock: socket.socket) -> bytes:
    length = decode_varint(sock)
    return read_exact(sock, length)


def status_ping(host: str, port: int, timeout: float) -> dict:
    handshake = bytearray()
    handshake += encode_varint(0)
    handshake += encode_varint(PROTOCOL_VERSION)
    host_bytes = host.encode("utf-8")
    handshake += encode_varint(len(host_bytes))
    handshake += host_bytes
    handshake += struct.pack(">H", port)
    handshake += encode_varint(1)

    with socket.create_connection((host, port), timeout=timeout) as sock:
        sock.settimeout(timeout)
        sock.sendall(encode_varint(len(handshake)) + bytes(handshake))
        sock.sendall(encode_varint(1) + encode_varint(0))
        payload = read_packet(sock)
        packet_id, offset = decode_varint_from_bytes(payload, 0)
        if packet_id != 0:
            raise ValueError(f"unexpected packet id {packet_id}")
        length, offset = decode_varint_from_bytes(payload, offset)
        return json.loads(payload[offset:offset + length].decode("utf-8"))


def decode_varint_from_bytes(data: bytes, offset: int) -> tuple[int, int]:
    result = 0
    shift = 0
    while True:
        byte = data[offset]
        offset += 1
        result |= (byte & 0x7F) << shift
        if not byte & 0x80:
            return result, offset
        shift += 7
        if shift > 35:
            raise ValueError("varint is too long")


def main() -> int:
    host = sys.argv[1] if len(sys.argv) > 1 else DEFAULT_HOST
    port = int(sys.argv[2]) if len(sys.argv) > 2 else DEFAULT_PORT
    deadline = time.time() + float(sys.argv[3]) if len(sys.argv) > 3 else time.time() + 5

    last_error = None
    while time.time() < deadline:
        try:
            status = status_ping(host, port, timeout=3)
            version = status.get("version", {}).get("name", "unknown")
            description = status.get("description")
            if description is None:
                raise ValueError("status reply has no description")
            print(f"GREEN: server-list ping answered on {host}:{port}")
            print(f"version={version}")
            print(f"description={json.dumps(description)}")
            return 0
        except (OSError, ValueError, ConnectionError) as error:
            last_error = error
            time.sleep(1)

    print(f"RED: no server-list reply on {host}:{port}: {last_error}", file=sys.stderr)
    return 1


if __name__ == "__main__":
    sys.exit(main())
