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


def build(destination, payload, folder, version):
    generated = {}
    if not any(name.startswith("INSTALL-") for name in payload):
        guide = Path("packaging/guides/INSTALL-WINDOWS-PORTABLE.txt").read_bytes()
        generated["README.txt"] = f"Text Chat Overlay Portable {version}\n\n".encode() + guide
        generated["TCOData/prod/KEEP-TCOData-WITH-THE-EXE.txt"] = (
            b"Keep TCOData beside the portable EXE when moving or updating it.\n"
        )

    checksums = []
    with ZipFile(destination, "w") as archive:
        for name in sorted(payload.keys() | generated.keys()):
            data = generated[name] if name in generated else Path(payload[name]).read_bytes()
            write_entry(archive, folder + name, data)
            checksums.append(f"{hashlib.sha256(data).hexdigest()}  {name}\n")
        write_entry(archive, folder + "SHA256SUMS.txt", "".join(checksums).encode())


build(sys.argv[1], **json.load(sys.stdin))
