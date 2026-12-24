import hashlib
import json
import sys
from pathlib import Path, PureWindowsPath
from zipfile import ZipFile

spec = json.load(sys.stdin)
assert sorted(Path("out").iterdir()) == sorted(Path("out", name + ".zip") for name in spec["expected"])
for name, files in spec["expected"].items():
    prefix = name + "/" if name == spec["portable"] else ""
    files.extend([spec["notices"], "Optional Server Bridge/" + spec["bridge"]])
    with ZipFile(Path("out", name + ".zip")) as archive:
        assert sorted(archive.namelist()) == sorted(prefix + f for f in files + ["SHA256SUMS.txt"])
        for entry in archive.infolist():
            path = PureWindowsPath(entry.filename)
            assert not path.anchor and ".." not in path.parts
            assert entry.external_attr == 0x20
            assert not entry.extra and entry.date_time == (1980, 1, 1, 0, 0, 0)
        sums = []
        for file in sorted(files):
            data = archive.read(prefix + file)
            if file == "README.txt":
                assert spec["v"].encode() in data and b"INSTALL-WINDOWS-PORTABLE.txt" in data
            elif file == "Optional Server Bridge/" + spec["bridge"]:
                assert data == Path("raw", spec["bridge"]).read_bytes()
            elif not file.startswith("TCOData/"):
                assert data == Path(file).name.encode()
            sums.append(f"{hashlib.sha256(data).hexdigest()}  {file}\n")
        assert archive.read(prefix + "SHA256SUMS.txt") == "".join(sums).encode()
