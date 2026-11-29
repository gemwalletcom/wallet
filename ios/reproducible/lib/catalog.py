import json
import shutil
import subprocess
import tempfile
from collections import namedtuple

BUILD_TIME_KEY = "Timestamp"

Catalog = namedtuple("Catalog", "header renditions")


def available():
    return shutil.which("xcrun") is not None


def read(data):
    with tempfile.NamedTemporaryFile(suffix=".car") as file:
        file.write(data)
        file.flush()
        try:
            listing = json.loads(subprocess.run(["xcrun", "assetutil", "--info", file.name], capture_output=True, check=True).stdout)
        except subprocess.CalledProcessError:
            raise ValueError("assetutil could not read the catalog")
    if not isinstance(listing, list) or not listing or not all(isinstance(entry, dict) for entry in listing):
        raise ValueError("assetutil listed no catalog")
    entries = [json.dumps({key: value for key, value in entry.items() if key != BUILD_TIME_KEY}, sort_keys=True) for entry in listing]
    return Catalog(entries[0], sorted(entries[1:]))
