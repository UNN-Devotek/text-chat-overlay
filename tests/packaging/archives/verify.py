import hashlib
import json
import sys
from pathlib import Path, PureWindowsPath
from zipfile import ZipFile

COMMON = ["INSTALL.txt", "LICENSE.txt", "THIRD-PARTY-NOTICES.txt"]

expected = json.load(sys.stdin)
assert sorted(Path("archives").iterdir()) == sorted(Path("archives", name + ".zip") for name in expected)
for name, files in expected.items():
    files.extend(COMMON)
    with ZipFile(Path("archives", name + ".zip")) as archive:
        assert sorted(archive.namelist()) == sorted(files + ["SHA256SUMS.txt"])
        for entry in archive.infolist():
            path = PureWindowsPath(entry.filename)
            assert not path.anchor and ".." not in path.parts
            assert entry.external_attr == 0x20
            assert not entry.extra and entry.date_time == (1980, 1, 1, 0, 0, 0)
        package = PureWindowsPath(files[0]).name
        assert archive.read(files[0]) == package.encode()
        guide = archive.read("INSTALL.txt")
        assert all(word in guide for word in (b"INSTALL\n", b"REMOVE\n", b"Turn on bridge mode"))
        assert (b"kdotool" in guide) == name.startswith("linux")
        assert guide.startswith(b"Text Chat Overlay for ")
        if name == "linux-deb":
            assert b"sudo apt remove text-chat-overlay\n" in guide
        sums = [f"{hashlib.sha256(archive.read(file)).hexdigest()}  {file}\n" for file in sorted(files)]
        assert archive.read("SHA256SUMS.txt") == "".join(sums).encode()
