import json
import shutil
import subprocess
import tempfile
from collections import namedtuple

BUILD_TIME_KEY = "Timestamp"
PIXEL_KEYS = {"SHA1Digest", "SizeOnDisk"}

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


def images_with_other_pixels(first, second):
    one, other = [sorted(map(without_pixels, catalog.renditions)) for catalog in (first, second)]
    if first.header != second.header or one != other:
        return None
    changed = sorted(set(second.renditions) - set(first.renditions))
    return [f"{rendition.get('RenditionName')} @{rendition.get('Scale')}x" for rendition in map(json.loads, changed)]


def without_pixels(rendition):
    return json.dumps({key: value for key, value in json.loads(rendition).items() if key not in PIXEL_KEYS}, sort_keys=True)
