import shlex
import subprocess
import zlib
from pathlib import Path
from tempfile import TemporaryDirectory
from zipfile import ZipFile, ZipInfo, ZIP_DEFLATED

import ba2tool as ba2
import validate_swf as swf_validator

ROOT = Path(__file__).resolve().parent
ENTRY = "Interface/TextChatServerBridge.swf"
ARCHIVE = "Data/TextChatServerBridge.ba2"
VERSION = "1.0.0"
CHANNELS = {"dev": b"\x03dev", "prod": b"\x04prod"}


def validate_pair(swf: Path, archive: Path, target: str):
    info = swf_validator.parse_swf(swf)
    if info["signature"] != "FWS" or info["version"] != 32:
        raise ValueError("Expected normalized FWS v32")
    raw, version, kind, records, names = ba2._read(archive)
    if (version, kind, len(records)) != (1, b"GNRL", 1) or names != [ENTRY]:
        raise ValueError("Expected a single child movie in a BTDX v1 GNRL archive")
    if ba2._raw_blob(raw, records[0]) != swf.read_bytes():
        raise ValueError("Archive SWF differs from compiled SWF")
    payload = swf.read_bytes()
    forbidden_symbols = [b"FCMChatWidget", b"TextEdit", b"URLLoader", b"Socket",
                      b"SharedHUDTools", b"HUDMod::UserEvent", b"ShowMenu", b"CloseMenu",
                      b"BridgeRosterScenario", b"BRIDGE-ROSTER", b"PackagedBridgeHost", b"IsolatedProvider",
                      b"LINK REQUIRED", b"FCMBRIDGE/1;", b"JsonParser"]
    forbidden_symbols += [b"FCM", b"Fcm", b"KeyboardEvent", b"MouseEvent", b"URLRequest",
                          b"NetConnection", b"NATIVE-PROTOTYPE", b"Nameplate"]
    if [name for name, marker in CHANNELS.items() if marker in payload] != [target]:
        raise ValueError("Unexpected bridge channel")
    if VERSION.encode() not in payload:
        raise ValueError("Unexpected bridge version")
    for forbidden in forbidden_symbols:
        if forbidden in payload:
            raise ValueError(f"Background build unexpectedly contains {forbidden!r}")


def validate_zip(path: Path, target: str):
    with ZipFile(path) as package, TemporaryDirectory() as temp:
        if package.namelist() != [ARCHIVE, "INSTALL.txt"]:
            raise ValueError("Unexpected bridge files")
        archive = Path(temp) / "bridge.ba2"
        archive.write_bytes(package.read(ARCHIVE))
        raw, _, _, records, _ = ba2._read(archive)
        swf = Path(temp) / "bridge.swf"
        swf.write_bytes(ba2._raw_blob(raw, records[0]))
        validate_pair(swf, archive, target)


def extract(path: str, target: str, output: str):
    """Writes the archive that an overlay of the same channel carries."""
    validate_zip(path, target)
    with ZipFile(path) as package:
        Path(output).write_bytes(package.read(ARCHIVE))


def build(target: str, output: Path):
    if target not in CHANNELS:
        raise ValueError("Unknown channel")
    with TemporaryDirectory() as temp:
        swf = Path(temp) / "TextChatServerBridge.swf"
        archive = swf.with_suffix(".ba2")
        command = ["haxe", *shlex.split((ROOT / "build.hxml").read_text())]
        command[command.index("--swf") + 1] = str(swf)
        if target == "dev":
            command += ["-D", "bridge_dev"]
        subprocess.run(command, cwd=ROOT, check=True, timeout=30)
        raw = swf.read_bytes()
        if raw[:3] != b"CWS":
            raise ValueError("Unexpected compiler SWF format")
        swf.write_bytes(b"FWS\x20" + raw[4:8] + zlib.decompress(raw[8:]))
        ba2.create(archive, [f"{ENTRY}={swf}"])
        validate_pair(swf, archive, target)
        with ZipFile(output, "w") as package:
            for name, file in [(ARCHIVE, archive), ("INSTALL.txt", ROOT / "INSTALL.txt")]:
                entry = ZipInfo(name)
                entry.create_system = 3
                entry.external_attr = 0o100644 << 16
                package.writestr(entry, file.read_bytes(), compress_type=ZIP_DEFLATED)
        validate_zip(output, target)


if __name__ == "__main__":
    for channel in CHANNELS:
        build(channel, ROOT / f"TextChatServerBridge-{VERSION}-{channel}.zip")
