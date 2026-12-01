import hashlib
from collections import namedtuple

from .records import record, unpack

EMBEDDED_SIGNATURE = 0xFADE0CC0
CODE_DIRECTORY = 0xFADE0C02
PRE_ENCRYPTION_VERSION = 0x20500
PRE_ENCRYPTION_FIELD = 92
ALGORITHMS = {1: hashlib.sha1, 2: hashlib.sha256}

SuperBlob = record("SuperBlob", ">3I", "magic length count")
BlobIndex = record("BlobIndex", ">2I", "kind offset")
Blob = record("Blob", ">2I", "magic length")
Directory = record("Directory", ">9I4B", "magic length version flags hash_offset identifier_offset special_slot_count code_slot_count code_limit hash_size hash_type platform page_shift")
PreEncryption = record("PreEncryption", ">I", "offset")

PageHashes = namedtuple("PageHashes", "algorithm page_size limit hashes")


def pre_encryption_hashes(signature):
    found = [hashes for hashes in map(directory_hashes, directories(signature)) if hashes]
    return max(found, key=lambda hashes: hashes.algorithm().digest_size, default=None)


def directories(signature):
    blobs = unpack(SuperBlob, signature) if signature else None
    if not blobs or blobs.magic != EMBEDDED_SIGNATURE:
        return
    for index in range(blobs.count):
        offset = unpack(BlobIndex, signature, SuperBlob.layout.size + index * BlobIndex.layout.size).offset
        blob = unpack(Blob, signature, offset)
        if blob.magic == CODE_DIRECTORY:
            yield signature[offset : offset + blob.length]


def directory_hashes(directory):
    header = unpack(Directory, directory)
    algorithm = ALGORITHMS.get(header.hash_type)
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


def page_hashes(data, pages, signed):
    return [signed.algorithm(data[page * signed.page_size : min((page + 1) * signed.page_size, signed.limit)]).digest() for page in pages]
