import struct
import sys
from pathlib import Path
from zipfile import ZipFile

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "bridge-mod"))
import package

# The packaging CI job has no Haxe compiler. Use a minimal movie with a metadata tag.
destination = Path(sys.argv[1])
payload = package.CHANNELS[sys.argv[2]] + package.VERSION.encode()
body = struct.pack("<HHHH", 8, 24 << 8, 1, (77 << 6) | len(payload)) + payload + bytes(2)
swf = destination.with_suffix(".swf")
swf.write_bytes(b"FWS " + struct.pack("<I", len(body) + 8) + body)
archive = destination.with_suffix(".ba2")
package.ba2.create(archive, [f"{package.ENTRY}={swf}"])
with ZipFile(destination, "w") as bridge:
    bridge.write(archive, package.ARCHIVE)
    bridge.writestr("INSTALL.txt", "fixture")
