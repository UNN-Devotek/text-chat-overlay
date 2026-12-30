"""Checks the licenses in the built AppImage. Run it on the machine that built it, because dpkg names the
package of a library only where that package is installed."""
import subprocess
import tempfile
from pathlib import Path


def check_licenses(root):
    """Every library of Ubuntu in the AppImage needs its copyright file."""
    names = {path.name for path in (root / 'usr/lib').rglob('*.so*') if path.name != 'libgsttauriasset.so'}
    listed = subprocess.run(['dpkg', '-S', *(f'*/{name}' for name in sorted(names))],
                            capture_output=True, text=True).stdout
    owners = {}
    for line in listed.splitlines():
        packages, _, path = line.partition(': ')
        owners.setdefault(Path(path).name, set()).update(name.partition(':')[0] for name in packages.split(', '))
    # A development package owns only links to libraries that count under their full name.
    missing = {name: owners.get(name) for name in names
               if not all(owner.endswith('-dev') for owner in owners.get(name, ['none']))
               and not any((root / 'usr/share/doc' / owner / 'copyright').is_file() for owner in owners.get(name, ()))}
    if missing or not (root / 'usr/share/common-licenses/LGPL-2.1').is_file():
        raise RuntimeError(f'Libraries without a copyright file: {missing}')


if __name__ == '__main__':
    (image,) = Path('artifacts').resolve().glob('*.AppImage')
    image.chmod(0o755)
    with tempfile.TemporaryDirectory() as folder:
        subprocess.run([image, '--appimage-extract'], cwd=folder, check=True, stdout=subprocess.DEVNULL)
        check_licenses(Path(folder) / 'squashfs-root')
