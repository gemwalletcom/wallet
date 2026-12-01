#!/usr/bin/env python3
import sys
from collections import namedtuple
from pathlib import Path

from lib import bundle, catalog, macho, property_list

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

APP_STORE_OPTION = "--app-store"
USAGE = f"usage: compare.py [{APP_STORE_OPTION}] <ipa or app> <ipa or app from the App Store>"

EXIT_DIFFERENT = 1
EXIT_ENCRYPTED = 2
EXIT_DIFFERENT_IMAGES = 3

Result = namedtuple("Result", "status details encrypted", defaults=((), 0))


def signing_file(name):
    return name.endswith("_CodeSignature/CodeResources") or name.endswith("embedded.mobileprovision")


def app_store_file(name):
    return name.startswith("SC_Info/")


def tolerated(name, app_store):
    if signing_file(name):
        return SIGNING_FILE
    if app_store and app_store_file(name):
        return APP_STORE_FILE
    return None


def compare_executables(first, second):
    comparison = macho.compare(first, second)
    if not comparison.same:
        return Result(DIFFERENT, comparison.differences, comparison.encrypted)
    details = []
    if comparison.checked:
        details.append(f"{comparison.checked} bytes of encrypted code match {macho.SIGNED_HASHES}")
    if comparison.encrypted:
        details.append(f"{comparison.encrypted} bytes of encrypted code not compared")
    return Result(SAME_OUTSIDE_SIGNATURE, details, comparison.encrypted)


def compare_catalogs(first, second, app_store):
    if not catalog.available():
        return Result(DIFFERENT, ["comparing asset catalogs needs assetutil from Xcode"])
    one, other = catalog.read(first), catalog.read(second)
    if one == other:
        return Result(SAME_CONTENTS, ["compared as the renditions assetutil lists"])
    added = set(other.renditions) - set(one.renditions)
    if app_store and not added:
        return Result(APP_STORE_FILE, [f"holds {len(other.renditions)} of the first's {len(one.renditions)} renditions"])
    images = catalog.images_with_other_pixels(one, other)
    if images:
        return Result(DIFFERENT_IMAGES, [f"same renditions, other pixels in {', '.join(images)}"])
    changed = len(set(one.renditions) ^ set(other.renditions)) + (one.header != other.header)
    return Result(DIFFERENT, [f"{changed} entries differ, {len(added)} of them only in the second"])


def compare_information(name, first, second, app_store):
    keys = property_list.differing_keys(first, second)
    if not keys:
        return Result(SAME_CONTENTS)
    details = [f"keys that differ: {', '.join(sorted(keys))}"]
    if keys <= BUILD_MACHINE_KEYS:
        return Result(SAME_APART_FROM_BUILD_MACHINE, details)
    if app_store and name == "Info.plist" and keys <= BUILD_MACHINE_KEYS | APP_STORE_KEYS:
        return Result(APP_STORE_FILE, details)
    return Result(DIFFERENT, details)


def compare_contents(name, first, second, app_store):
    if first == second:
        return Result(SAME)
    try:
        if macho.is_thin_64(first) and macho.is_thin_64(second):
            return compare_executables(first, second)
        if macho.is_executable(first) or macho.is_executable(second):
            return Result(DIFFERENT)
        if Path(name).name == "Assets.car":
            return compare_catalogs(first, second, app_store)
        if Path(name).name == "Info.plist":
            return compare_information(name, first, second, app_store)
    except ValueError as error:
        return Result(DIFFERENT, [str(error)])
    return Result(tolerated(name, app_store) or DIFFERENT)


def compare(name, first, second, app_store):
    if first is None or second is None:
        present = first or second
        status = None if macho.is_executable(present.data) else tolerated(name, app_store)
        return Result(status or DIFFERENT, [f"only in the {'second' if first is None else 'first'}"])
    result = compare_contents(name, first.data, second.data, app_store)
    if first.executable != second.executable:
        permission = f"executable permission only in the {'first' if first.executable else 'second'}"
        return Result(DIFFERENT, [*result.details, permission], result.encrypted)
    return result


def size(file):
    return len(file.data) if file else 0


def report(results, first, second):
    for name, result in results.items():
        if result.status == SAME:
            continue
        print(f"{name:48} {size(first.get(name)):>10} {size(second.get(name)):>10} {result.status}")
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
        first, second = bundle.read(paths[0]), bundle.read(paths[1])
    except bundle.Refused as error:
        sys.exit(str(error))
    names = sorted(first.keys() | second.keys())
    results = {name: compare(name, first.get(name), second.get(name), app_store) for name in names}
    sys.exit(report(results, first, second))


if __name__ == "__main__":
    main()
