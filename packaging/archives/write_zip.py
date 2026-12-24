import hashlib
import json
import sys
from pathlib import Path
from zipfile import ZIP_DEFLATED, ZipFile, ZipInfo


def write_entry(archive, name, data):
    entry = ZipInfo(name)
    entry.create_system = 0
    entry.external_attr = 0x20
    archive.writestr(entry, data, compress_type=ZIP_DEFLATED)


def build(destination, payload):
    checksums = []
    with ZipFile(destination, "w") as archive:
        for name, path in sorted(payload.items()):
            data = Path(path).read_bytes()
            write_entry(archive, name, data)
            checksums.append(f"{hashlib.sha256(data).hexdigest()}  {name}\n")
        write_entry(archive, "SHA256SUMS.txt", "".join(checksums).encode())


build(sys.argv[1], json.load(sys.stdin))
