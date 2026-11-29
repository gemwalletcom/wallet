import plistlib
from xml.parsers.expat import ExpatError


def differing_keys(first, second):
    one, other = encoded_values(first), encoded_values(second)
    return {key for key in one.keys() | other.keys() if one.get(key) != other.get(key)}


def encoded_values(data):
    try:
        values = plistlib.loads(data)
    except (plistlib.InvalidFileException, ExpatError) as error:
        raise ValueError(f"not a property list: {error}")
    if not isinstance(values, dict):
        raise ValueError("not a property list dictionary")
    return {key: plistlib.dumps(value) for key, value in values.items()}
