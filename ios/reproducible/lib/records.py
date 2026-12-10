import struct
from collections import namedtuple


def record(name, layout, fields):
    kind = namedtuple(name, fields)
    kind.layout = struct.Struct(layout)
    return kind


def unpack(kind, data, offset=0):
    return kind._make(kind.layout.unpack_from(data, offset))


def pack(value):
    return value.layout.pack(*value)


def replaced(body, value):
    return pack(value) + body[value.layout.size :]
