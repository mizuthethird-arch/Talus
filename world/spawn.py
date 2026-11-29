#!/usr/bin/env python3
import gzip
import struct
import sys


class Reader:
    def __init__(self, data):
        self.data = data
        self.pos = 0

    def u8(self):
        value = self.data[self.pos]
        self.pos += 1
        return value

    def i16(self):
        value = struct.unpack_from(">h", self.data, self.pos)[0]
        self.pos += 2
        return value

    def u16(self):
        value = struct.unpack_from(">H", self.data, self.pos)[0]
        self.pos += 2
        return value

    def i32(self):
        value = struct.unpack_from(">i", self.data, self.pos)[0]
        self.pos += 4
        return value

    def i64(self):
        value = struct.unpack_from(">q", self.data, self.pos)[0]
        self.pos += 8
        return value

    def f32(self):
        value = struct.unpack_from(">f", self.data, self.pos)[0]
        self.pos += 4
        return value

    def f64(self):
        value = struct.unpack_from(">d", self.data, self.pos)[0]
        self.pos += 8
        return value

    def string(self):
        length = self.u16()
        value = self.data[self.pos:self.pos + length].decode("utf-8")
        self.pos += length
        return value

    def tag(self, tag_type):
        if tag_type == 1:
            return self.u8()
        if tag_type == 2:
            return self.i16()
        if tag_type == 3:
            return self.i32()
        if tag_type == 4:
            return self.i64()
        if tag_type == 5:
            return self.f32()
        if tag_type == 6:
            return self.f64()
        if tag_type == 7:
            length = self.i32()
            self.pos += length
            return None
        if tag_type == 8:
            return self.string()
        if tag_type == 9:
            item_type = self.u8()
            length = self.i32()
            return [self.tag(item_type) for _ in range(length)]
        if tag_type == 10:
            result = {}
            while True:
                child_type = self.u8()
                if child_type == 0:
                    return result
                name = self.string()
                result[name] = self.tag(child_type)
        if tag_type == 11:
            length = self.i32()
            values = list(struct.unpack_from(">" + "i" * length, self.data, self.pos))
            self.pos += 4 * length
            return values
        if tag_type == 12:
            length = self.i32()
            values = list(struct.unpack_from(">" + "q" * length, self.data, self.pos))
            self.pos += 8 * length
            return values
        raise ValueError(f"unknown NBT tag type {tag_type}")


def main() -> int:
    with gzip.open(sys.argv[1], "rb") as level:
        data = level.read()

    reader = Reader(data)
    root_type = reader.u8()
    if root_type != 10:
        raise SystemExit(f"level.dat root is tag {root_type}, expected a compound")
    reader.string()
    root = reader.tag(10)
    data = root.get("Data", root)

    spawn = data.get("spawn") or {}
    coordinates = spawn.get("pos")
    if coordinates is not None:
        print(" ".join(str(value) for value in coordinates))
        return 0

    if all(key in data for key in ("SpawnX", "SpawnY", "SpawnZ")):
        print(f"{data['SpawnX']} {data['SpawnY']} {data['SpawnZ']}")
        return 0

    raise SystemExit("no spawn position in level.dat")


if __name__ == "__main__":
    sys.exit(main())
