import hashlib
import json
import sys
from pathlib import Path, PureWindowsPath
from zipfile import ZipFile

COMMON = ["INSTALL.txt", "THIRD-PARTY-NOTICES.txt"]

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
        assert (b"kdotool" in guide) == ("Linux" in name)
        dev = "-dev." in name
        product = b"Text Chat Overlay Dev" if dev else b"Text Chat Overlay"
        assert guide.startswith(product + b" for ")
        if name.endswith("Linux-deb"):
            package_id = b"text-chat-overlay-dev" if dev else b"text-chat-overlay"
            assert f'sudo apt install "./{package}"\n'.encode() in guide
            assert b"sh /usr/share/" + package_id + b"/uninstall.sh\n" in guide
        if name.endswith("Linux-AppImage"):
            assert f'"./{package}" --appimage-extract-and-run\n'.encode() in guide
        if "Linux" in name:
            script = archive.read("uninstall.sh")
            assert b"\nname='" + product + b"'\n" in script
            assert (b"\nprofile=text-chat-overlay.dev\n" in script) == dev
            assert (b"\npackage=text-chat-overlay-dev\n" in script) == dev
        sums = [f"{hashlib.sha256(archive.read(file)).hexdigest()}  {file}\n" for file in sorted(files)]
        assert archive.read("SHA256SUMS.txt") == "".join(sums).encode()
