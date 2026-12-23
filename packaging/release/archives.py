import hashlib
import json
from pathlib import Path
import sys
from zipfile import ZipFile

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'bridge-mod'))
import package


def verify(name, payload, guide=None, prefix=''):
    files = {path.name: path for path in payload}
    files[f'Optional Server Bridge/{bridge.name}'] = bridge
    files['THIRD-PARTY-NOTICES.txt'] = Path('packaging/generated/THIRD-PARTY-NOTICES.txt')
    if guide:
        filename = f'INSTALL-{guide}.txt'
        files[filename] = Path('packaging/guides', filename)
    else:
        files['README.txt'] = None
        files['TCOData/prod/KEEP-TCOData-WITH-THE-EXE.txt'] = None

    with ZipFile(Path('archives', name + '.zip')) as archive:
        expected = [prefix + file for file in [*files, 'SHA256SUMS.txt']]
        if sorted(archive.namelist()) != sorted(expected) or any(e.extra for e in archive.infolist()):
            raise ValueError(f'Unexpected archive contents: {name}')
        sums = []
        for file, source in sorted(files.items()):
            data = archive.read(prefix + file)
            if not data or (source and data != source.read_bytes()):
                raise ValueError(f'Invalid payload: {file}')
            if file == 'README.txt' and version.encode() not in data:
                raise ValueError('Missing portable version')
            sums.append(f'{hashlib.sha256(data).hexdigest()}  {file}\n')
        if archive.read(prefix + 'SHA256SUMS.txt') != ''.join(sums).encode():
            raise ValueError(f'Invalid checksums: {name}')


version = json.loads(Path('src-tauri/tauri.prod.conf.json').read_text())['version']
raw = Path('artifacts')
bridge = raw / f'TextChatServerBridge-{package.VERSION}-prod.zip'
setup = raw / f'Text Chat Overlay Setup {version}.exe'
portable = raw / f'Text Chat Overlay Portable {version}.exe'
image = raw / f'Text Chat Overlay-{version}.AppImage'
deb = raw / f'Text Chat Overlay-{version}.deb'
rule = Path('packaging/linux/text-chat-overlay-keepabove.kwinrule')
verify(setup.stem + ' (Windows)', [setup], 'WINDOWS')
verify(portable.stem, [portable], prefix=portable.stem + '/')
verify(image.name + ' (Linux)', [image, deb, rule], 'LINUX')
verify(setup.stem + ' (Windows)-Nexus', [setup], 'WINDOWS-NEXUS')
verify(portable.stem + ' (Windows)-Nexus', [portable])
verify(f'Text Chat Overlay {version} (Linux AppImage)-Nexus', [image, rule], 'LINUX-APPIMAGE-NEXUS')
verify(f'Text Chat Overlay {version} (Linux .deb)-Nexus', [deb], 'LINUX-DEB-NEXUS')
