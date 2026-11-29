import zipfile
from collections import namedtuple
from pathlib import Path

FILE_TYPE = 0o170000
SYMBOLIC_LINK = 0o120000
EXECUTE = 0o111

BundleFile = namedtuple("BundleFile", "data executable")


class Refused(Exception):
    pass


def read(path):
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
    return {str(file.relative_to(folder)): BundleFile(file.read_bytes(), executable(file.stat().st_mode)) for file in files}


def read_archive(path):
    with zipfile.ZipFile(path) as archive:
        entries = [(entry, entry.filename.split("/", 2)) for entry in archive.infolist() if not entry.is_dir()]
        entries = [(entry, parts) for entry, parts in entries if len(parts) == 3 and parts[0] == "Payload" and parts[1].endswith(".app")]
        names = [entry.filename for entry, _ in entries]
        if len({parts[1] for _, parts in entries}) != 1:
            raise Refused(f"{path} does not hold exactly one app in Payload")
        if len(names) != len(set(names)):
            raise Refused(f"{path} holds two entries with the same name")
        if any(mode(entry) & FILE_TYPE == SYMBOLIC_LINK for entry, _ in entries):
            raise Refused(f"{path} holds a symbolic link")
        return {parts[2]: BundleFile(archive.read(entry), executable(mode(entry))) for entry, parts in entries}


def mode(entry):
    return entry.external_attr >> 16


def executable(file_mode):
    return bool(file_mode & EXECUTE)
