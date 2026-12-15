#!/usr/bin/env python3
import hashlib
import json
import plistlib
import struct
import subprocess
import sys
import tempfile
import zipfile
from collections import namedtuple
from pathlib import Path
from xml.parsers.expat import ExpatError

SAME = "same"
SAME_OUTSIDE_SIGNATURE = "same outside the signature"
SAME_CONTENTS = "same contents"
SAME_APART_FROM_BUILD_MACHINE = "same apart from the build machine"
SIGNING_FILE = "signing file"
APP_STORE_FILE = "App Store file"
DIFFERENT_IMAGES = "DIFFERENT IMAGES"
DIFFERENT = "DIFFERENT"

BUILD_MACHINE_KEYS = {"BuildMachineOSBuild"}
APP_STORE_KEYS = {"DTAppStoreToolsBuild", "UISupportedDevices"}
CATALOG_BUILD_TIME_KEY = "Timestamp"
CATALOG_PIXEL_KEYS = {"SHA1Digest", "SizeOnDisk"}

APP_STORE_OPTION = "--app-store"
USAGE = f"usage: compare.py [{APP_STORE_OPTION}] <ipa or app> <ipa or app from the App Store>"

EXIT_DIFFERENT = 1
EXIT_ENCRYPTED = 2
EXIT_DIFFERENT_IMAGES = 3

EXECUTE = 0o111
FILE_TYPE = 0o170000
SYMBOLIC_LINK = 0o120000

THIN_64 = b"\xcf\xfa\xed\xfe"
EXECUTABLE_MAGICS = {THIN_64, THIN_64[::-1], b"\xce\xfa\xed\xfe", b"\xfe\xed\xfa\xce", b"\xca\xfe\xba\xbe", b"\xbe\xba\xfe\xca", b"\xca\xfe\xba\xbf", b"\xbf\xba\xfe\xca"}
SEGMENT_64 = 0x19
CODE_SIGNATURE = 0x1D
ENCRYPTION_INFO_64 = 0x2C
LINKEDIT = b"__LINKEDIT"
SIGNED_HASHES = "the hashes the signature keeps of the code before encryption"

EMBEDDED_SIGNATURE = 0xFADE0CC0
CODE_DIRECTORY = 0xFADE0C02
PRE_ENCRYPTION_VERSION = 0x20500
PRE_ENCRYPTION_FIELD = 92
HASH_ALGORITHMS = {1: hashlib.sha1, 2: hashlib.sha256}

Result = namedtuple("Result", "status details encrypted", defaults=((), 0))
BundleFile = namedtuple("BundleFile", "data executable")
Catalog = namedtuple("Catalog", "header renditions")
CodeCheck = namedtuple("CodeCheck", "size pages differing")
PageHashes = namedtuple("PageHashes", "algorithm page_size limit hashes")


def record(name, layout, fields):
    kind = namedtuple(name, fields)
    kind.layout = struct.Struct(layout)
    return kind


Header = record("Header", "<4s7I", "magic cpu_type cpu_subtype file_type command_count commands_size flags reserved")
LoadCommand = record("LoadCommand", "<2I", "command size")
Segment = record("Segment", "<2I16s4Q4I", "command size name vm_address vm_size file_offset file_size maximum_protection initial_protection section_count flags")
LinkeditData = record("LinkeditData", "<4I", "command size data_offset data_size")
EncryptionInfo = record("EncryptionInfo", "<6I", "command size crypt_offset crypt_size crypt_id padding")
SuperBlob = record("SuperBlob", ">3I", "magic length count")
BlobIndex = record("BlobIndex", ">2I", "kind offset")
Blob = record("Blob", ">2I", "magic length")
Directory = record("Directory", ">9I4B", "magic length version flags hash_offset identifier_offset special_slot_count code_slot_count code_limit hash_size hash_type platform page_shift")
PreEncryption = record("PreEncryption", ">I", "offset")


def unpack(kind, data, offset=0):
    return kind._make(kind.layout.unpack_from(data, offset))


def pack(value):
    return value.layout.pack(*value)


class Refused(Exception):
    pass


def read_bundle(path):
    source = Path(path)
    try:
        files = read_folder(source) if source.is_dir() else read_archive(source)
    except (OSError, zipfile.BadZipFile) as error:
        raise Refused(f"{path} could not be read: {error}")
    if not files:
        raise Refused(f"no app found in {path}")
    return files


def read_folder(folder):
    files = [file for file in folder.rglob("*") if file.is_symlink() or file.is_file()]
    if any(file.is_symlink() for file in files):
        raise Refused(f"{folder} holds a symbolic link")
    return {str(file.relative_to(folder)): BundleFile(file.read_bytes(), bool(file.stat().st_mode & EXECUTE)) for file in files}


def read_archive(path):
    with zipfile.ZipFile(path) as archive:
        entries = [(entry, entry.filename.split("/", 2)) for entry in archive.infolist() if not entry.is_dir()]
        entries = [(entry, parts) for entry, parts in entries if len(parts) == 3 and parts[0] == "Payload" and parts[1].endswith(".app")]
        names = [entry.filename for entry, _ in entries]
        if len({parts[1] for _, parts in entries}) != 1:
            raise Refused(f"{path} does not hold exactly one app in Payload")
        if len(names) != len(set(names)):
            raise Refused(f"{path} holds two entries with the same name")
        if any((entry.external_attr >> 16) & FILE_TYPE == SYMBOLIC_LINK for entry, _ in entries):
            raise Refused(f"{path} holds a symbolic link")
        return {parts[2]: BundleFile(archive.read(entry), bool((entry.external_attr >> 16) & EXECUTE)) for entry, parts in entries}


def load_commands(data):
    offset = Header.layout.size
    for _ in range(unpack(Header, data).command_count):
        command = unpack(LoadCommand, data, offset)
        yield command.command, data[offset : offset + command.size]
        offset += command.size


def load_command(data, kind):
    return next((body for command, body in load_commands(data) if command == kind), None)


def encryption(data):
    body = load_command(data, ENCRYPTION_INFO_64)
    return unpack(EncryptionInfo, body) if body else None


def encrypted_size(data):
    information = encryption(data)
    return information.crypt_size if information and information.crypt_id else 0


def signature(data):
    body = load_command(data, CODE_SIGNATURE)
    if not body:
        return b""
    location = unpack(LinkeditData, body)
    return data[location.data_offset : location.data_offset + location.data_size]


def pre_encryption_hashes(signature_data):
    found = [hashes for hashes in map(directory_hashes, code_directories(signature_data)) if hashes]
    return max(found, key=lambda hashes: hashes.algorithm().digest_size, default=None)


def code_directories(signature_data):
    blobs = unpack(SuperBlob, signature_data) if signature_data else None
    if not blobs or blobs.magic != EMBEDDED_SIGNATURE:
        return
    for index in range(blobs.count):
        offset = unpack(BlobIndex, signature_data, SuperBlob.layout.size + index * BlobIndex.layout.size).offset
        blob = unpack(Blob, signature_data, offset)
        if blob.magic == CODE_DIRECTORY:
            yield signature_data[offset : offset + blob.length]


def directory_hashes(directory):
    header = unpack(Directory, directory)
    algorithm = HASH_ALGORITHMS.get(header.hash_type)
    if header.version < PRE_ENCRYPTION_VERSION or not header.page_shift or not algorithm or algorithm().digest_size != header.hash_size:
        return None
    start = unpack(PreEncryption, directory, PRE_ENCRYPTION_FIELD).offset
    if not start:
        return None
    end = start + header.code_slot_count * header.hash_size
    if end > len(directory):
        raise ValueError("malformed executable: the pre-encryption hashes run past the code directory")
    hashes = [directory[offset : offset + header.hash_size] for offset in range(start, end, header.hash_size)]
    return PageHashes(algorithm, 1 << header.page_shift, header.code_limit, hashes)


def encrypted_code_check(first, second):
    plain, store = (first, second) if encrypted_size(second) else (second, first)
    hashes = pre_encryption_hashes(signature(store))
    information = encryption(store)
    if encrypted_size(plain) or not hashes or information.crypt_offset % hashes.page_size:
        return None
    last = information.crypt_offset + information.crypt_size - 1
    pages = range(information.crypt_offset // hashes.page_size, last // hashes.page_size + 1)
    if pages.stop > len(hashes.hashes):
        return None
    page_hashes = [hashes.algorithm(plain[page * hashes.page_size : min((page + 1) * hashes.page_size, hashes.limit)]).digest() for page in pages]
    differing = sum(one != other for one, other in zip(page_hashes, hashes.hashes[pages.start : pages.stop]))
    return CodeCheck(information.crypt_size, len(pages), differing)


def without_signature(data, encrypted):
    image = bytearray(data)
    commands = []
    end = len(data)
    for command, body in load_commands(data):
        if command == CODE_SIGNATURE:
            end = unpack(LinkeditData, body).data_offset
            continue
        if command == ENCRYPTION_INFO_64:
            information = unpack(EncryptionInfo, body)
            if encrypted:
                image[information.crypt_offset : information.crypt_offset + information.crypt_size] = bytes(information.crypt_size)
            body = pack(information._replace(crypt_id=0)) + body[EncryptionInfo.layout.size :]
        if command == SEGMENT_64 and unpack(Segment, body).name.rstrip(b"\0") == LINKEDIT:
            body = pack(unpack(Segment, body)._replace(vm_size=0, file_size=0)) + body[Segment.layout.size :]
        commands.append(body)
    header = unpack(Header, data)
    commands_end = Header.layout.size + header.commands_size
    joined = b"".join(commands)
    image[: Header.layout.size] = pack(header._replace(command_count=len(commands), commands_size=len(joined)))
    image[Header.layout.size : commands_end] = joined.ljust(commands_end - Header.layout.size, b"\0")
    return bytes(image[:end]).rstrip(b"\0")


def compare_executables(first, second):
    try:
        encrypted = max(encrypted_size(first), encrypted_size(second))
        check = encrypted_code_check(first, second) if encrypted else None
        differences = [] if without_signature(first, encrypted) == without_signature(second, encrypted) else ["bytes outside the signature differ"]
    except struct.error as error:
        raise ValueError(f"malformed executable: {error}")
    if check and check.differing:
        differences.append(f"encrypted code: {check.differing} of {check.pages} pages differ from {SIGNED_HASHES}")
    uncompared = 0 if check else encrypted
    if differences:
        return Result(DIFFERENT, differences, uncompared)
    details = []
    if check:
        details.append(f"{check.size} bytes of encrypted code match {SIGNED_HASHES}")
    if uncompared:
        details.append(f"{uncompared} bytes of encrypted code not compared")
    return Result(SAME_OUTSIDE_SIGNATURE, details, uncompared)


def read_catalog(data):
    with tempfile.NamedTemporaryFile(suffix=".car") as file:
        file.write(data)
        file.flush()
        try:
            listing = json.loads(subprocess.run(["xcrun", "assetutil", "--info", file.name], capture_output=True, check=True).stdout)
        except FileNotFoundError:
            raise ValueError("comparing asset catalogs needs assetutil from Xcode")
        except subprocess.CalledProcessError:
            raise ValueError("assetutil could not read the catalog")
    if not isinstance(listing, list) or not listing or not all(isinstance(entry, dict) for entry in listing):
        raise ValueError("assetutil listed no catalog")
    entries = [json.dumps({key: value for key, value in entry.items() if key != CATALOG_BUILD_TIME_KEY}, sort_keys=True) for entry in listing]
    return Catalog(entries[0], sorted(entries[1:]))


def without_pixels(rendition):
    return json.dumps({key: value for key, value in json.loads(rendition).items() if key not in CATALOG_PIXEL_KEYS}, sort_keys=True)


def compare_catalogs(first, second, app_store):
    one, other = read_catalog(first), read_catalog(second)
    if one == other:
        return Result(SAME_CONTENTS, ["compared as the renditions assetutil lists"])
    added = set(other.renditions) - set(one.renditions)
    if app_store and not added:
        return Result(APP_STORE_FILE, [f"holds {len(other.renditions)} of the first's {len(one.renditions)} renditions"])
    if added and one.header == other.header and sorted(map(without_pixels, one.renditions)) == sorted(map(without_pixels, other.renditions)):
        images = [f"{rendition.get('RenditionName')} @{rendition.get('Scale')}x" for rendition in map(json.loads, sorted(added))]
        return Result(DIFFERENT_IMAGES, [f"same renditions, other pixels in {', '.join(images)}"])
    changes = len(set(one.renditions) ^ set(other.renditions)) + (one.header != other.header)
    return Result(DIFFERENT, [f"{changes} entries differ, {len(added)} of them only in the second"])


def property_list_values(data):
    try:
        values = plistlib.loads(data)
    except (plistlib.InvalidFileException, ExpatError) as error:
        raise ValueError(f"not a property list: {error}")
    if not isinstance(values, dict):
        raise ValueError("not a property list dictionary")
    return {key: plistlib.dumps(value) for key, value in values.items()}


def compare_information(name, first, second, app_store):
    one, other = property_list_values(first), property_list_values(second)
    keys = {key for key in one.keys() | other.keys() if one.get(key) != other.get(key)}
    if not keys:
        return Result(SAME_CONTENTS)
    details = [f"keys that differ: {', '.join(sorted(keys))}"]
    if keys <= BUILD_MACHINE_KEYS:
        return Result(SAME_APART_FROM_BUILD_MACHINE, details)
    if app_store and name == "Info.plist" and keys <= BUILD_MACHINE_KEYS | APP_STORE_KEYS:
        return Result(APP_STORE_FILE, details)
    return Result(DIFFERENT, details)


def exemption(name, app_store):
    if name.endswith("_CodeSignature/CodeResources") or name.endswith("embedded.mobileprovision"):
        return SIGNING_FILE
    if app_store and name.startswith("SC_Info/"):
        return APP_STORE_FILE
    return None


def compare_contents(name, first, second, app_store):
    if first == second:
        return Result(SAME)
    try:
        if first[:4] == THIN_64 and second[:4] == THIN_64:
            return compare_executables(first, second)
        if first[:4] in EXECUTABLE_MAGICS or second[:4] in EXECUTABLE_MAGICS:
            return Result(DIFFERENT)
        if Path(name).name == "Assets.car":
            return compare_catalogs(first, second, app_store)
        if Path(name).name == "Info.plist":
            return compare_information(name, first, second, app_store)
    except ValueError as error:
        return Result(DIFFERENT, [str(error)])
    return Result(exemption(name, app_store) or DIFFERENT)


def compare(name, first, second, app_store):
    if first is None or second is None:
        present = first or second
        status = None if present.data[:4] in EXECUTABLE_MAGICS else exemption(name, app_store)
        return Result(status or DIFFERENT, [f"only in the {'second' if first is None else 'first'}"])
    result = compare_contents(name, first.data, second.data, app_store)
    if first.executable != second.executable:
        permission = f"executable permission only in the {'first' if first.executable else 'second'}"
        return Result(DIFFERENT, [*result.details, permission], result.encrypted)
    return result


def report(results, first, second):
    for name, result in results.items():
        if result.status == SAME:
            continue
        sizes = [len(files[name].data) if name in files else 0 for files in (first, second)]
        print(f"{name:48} {sizes[0]:>10} {sizes[1]:>10} {result.status}")
        for detail in result.details:
            print(f"    {detail}")
    statuses = [result.status for result in results.values()]
    encrypted = sum(result.encrypted for result in results.values())
    same = statuses.count(SAME)
    print(f"{same} of {len(results)} files are byte for byte the same")
    if DIFFERENT in statuses:
        print("the apps differ")
        return EXIT_DIFFERENT
    if DIFFERENT_IMAGES in statuses:
        print("the apps differ only in the pixels of the images listed above")
        if encrypted:
            print(f"{encrypted} bytes of encrypted code could not be compared")
        return EXIT_DIFFERENT_IMAGES
    if encrypted:
        print(f"no difference found, but {encrypted} bytes of encrypted code could not be compared")
        return EXIT_ENCRYPTED
    print("the apps are byte for byte the same" if same == len(results) else "the apps match outside the parts listed above")
    return 0


def main():
    arguments = sys.argv[1:]
    paths = [argument for argument in arguments if argument != APP_STORE_OPTION]
    if len(paths) != 2:
        sys.exit(USAGE)
    app_store = APP_STORE_OPTION in arguments
    try:
        first, second = read_bundle(paths[0]), read_bundle(paths[1])
    except Refused as error:
        sys.exit(str(error))
    names = sorted(first.keys() | second.keys())
    sys.exit(report({name: compare(name, first.get(name), second.get(name), app_store) for name in names}, first, second))


if __name__ == "__main__":
    main()
