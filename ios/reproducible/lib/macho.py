import struct
from collections import namedtuple

THIN_64 = b"\xcf\xfa\xed\xfe"
EXECUTABLE_MAGICS = {THIN_64, THIN_64[::-1], b"\xce\xfa\xed\xfe", b"\xfe\xed\xfa\xce", b"\xca\xfe\xba\xbe", b"\xbe\xba\xfe\xca", b"\xca\xfe\xba\xbf", b"\xbf\xba\xfe\xca"}
SEGMENT_64 = 0x19
CODE_SIGNATURE = 0x1D
ENCRYPTION_INFO_64 = 0x2C
LINKEDIT = "__LINKEDIT"

Comparison = namedtuple("Comparison", "same encrypted differences")


def record(name, layout, fields):
    kind = namedtuple(name, fields)
    kind.layout = struct.Struct(layout)
    return kind


Header = record("Header", "<4s7I", "magic cpu_type cpu_subtype file_type command_count commands_size flags reserved")
LoadCommand = record("LoadCommand", "<2I", "command size")
Segment = record("Segment", "<2I16s4Q4I", "command size name vm_address vm_size file_offset file_size maximum_protection initial_protection section_count flags")
Section = record("Section", "<16s16s2Q8I", "name segment address size file_offset alignment relocations_offset relocation_count flags reserved1 reserved2 reserved3")
LinkeditData = record("LinkeditData", "<4I", "command size data_offset data_size")
EncryptionInfo = record("EncryptionInfo", "<6I", "command size crypt_offset crypt_size crypt_id padding")


def unpack(kind, data, offset=0):
    return kind._make(kind.layout.unpack_from(data, offset))


def pack(value):
    return value.layout.pack(*value)


def replaced(body, value):
    return pack(value) + body[value.layout.size :]


def text(name):
    return name.rstrip(b"\0").decode()


def is_executable(data):
    return data[:4] in EXECUTABLE_MAGICS


def is_thin_64(data):
    return data[:4] == THIN_64


def compare(first, second):
    try:
        encrypted = max(encrypted_size(first), encrypted_size(second))
        first_image, second_image = without_signature(first, encrypted), without_signature(second, encrypted)
        if first_image == second_image:
            return Comparison(True, encrypted, [])
        return Comparison(False, encrypted, differing_parts(first, second, first_image, second_image))
    except struct.error as error:
        raise ValueError(f"malformed executable: {error}")


def load_commands(data):
    offset = Header.layout.size
    for _ in range(unpack(Header, data).command_count):
        command = unpack(LoadCommand, data, offset)
        yield command.command, data[offset : offset + command.size], offset
        offset += command.size


def encrypted_size(data):
    for command, body, _ in load_commands(data):
        if command == ENCRYPTION_INFO_64:
            information = unpack(EncryptionInfo, body)
            return information.crypt_size if information.crypt_id else 0
    return 0


def without_signature(data, encrypted):
    image = bytearray(data)
    commands = []
    end = len(data)
    for command, body, _ in load_commands(data):
        if command == CODE_SIGNATURE:
            end = unpack(LinkeditData, body).data_offset
            continue
        if command == ENCRYPTION_INFO_64:
            information = unpack(EncryptionInfo, body)
            if encrypted:
                image[information.crypt_offset : information.crypt_offset + information.crypt_size] = bytes(information.crypt_size)
            body = replaced(body, information._replace(crypt_id=0))
        if command == SEGMENT_64 and text(unpack(Segment, body).name) == LINKEDIT:
            body = replaced(body, unpack(Segment, body)._replace(vm_size=0, file_size=0))
        commands.append(body)
    header = unpack(Header, data)
    commands_end = Header.layout.size + header.commands_size
    joined = b"".join(commands)
    image[: Header.layout.size] = pack(header._replace(command_count=len(commands), commands_size=len(joined)))
    image[Header.layout.size : commands_end] = joined.ljust(commands_end - Header.layout.size, b"\0")
    return bytes(image[:end]).rstrip(b"\0")


def parts(data, image):
    commands_end = Header.layout.size + unpack(Header, image).commands_size
    found = {"load commands": image[:commands_end]}
    for command, _, offset in load_commands(data):
        if command != SEGMENT_64:
            continue
        segment = unpack(Segment, data, offset)
        segment_name = text(segment.name)
        if segment_name == LINKEDIT:
            found[segment_name] = image[segment.file_offset :]
        for index in range(segment.section_count):
            section = unpack(Section, data, offset + Segment.layout.size + index * Section.layout.size)
            if section.file_offset:
                found[f"{segment_name},{text(section.name)}"] = image[section.file_offset : section.file_offset + section.size]
    return found


def differing_parts(first, second, first_image, second_image):
    first_parts, second_parts = parts(first, first_image), parts(second, second_image)
    differences = []
    for name in dict.fromkeys([*first_parts, *second_parts]):
        one, other = first_parts.get(name, b""), second_parts.get(name, b"")
        if one != other:
            changed = sum(a != b for a, b in zip(one, other)) + abs(len(one) - len(other))
            differences.append(f"{name}: {len(one)} and {len(other)} bytes, {changed} differ")
    return differences
