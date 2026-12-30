import json
import os
from pathlib import Path
import re
import shutil
import signal
import subprocess
import sys
import tempfile
import time
import zipfile


def check_glibc(path):
    with path.open('rb') as stream:
        if stream.read(4) != b'\x7fELF':
            return
    output = subprocess.check_output(['readelf', '--version-info', '--wide', path], text=True)
    needs = output.partition('Version needs section')[2]
    for version in re.findall(r'Name: GLIBC_([\d.]+)', needs):
        if tuple(map(int, version.split('.'))) > (2, 35):
            raise RuntimeError(f'{path} requires GLIBC_{version}')


MEDIA = ('coreelements', 'playback', 'typefindfunctions', 'wavparse', 'audioconvert', 'audioresample',
         'autodetect', 'pulseaudio')


def check_media(root):
    """WebKitGTK plays the notification sound only with these GStreamer plugins."""
    for name in MEDIA:
        if not list(root.rglob(f'gstreamer-1.0/libgst{name}.so')):
            raise RuntimeError(f'The AppImage has no GStreamer plugin {name}')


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
               if not all(owner.endswith('-dev') for owner in owners.get(name, ['none'])) and not any((root / 'usr/share/doc' / owner / 'copyright').is_file() for owner in owners.get(name, ()))}
    if missing or not (root / 'usr/share/common-licenses/LGPL-2.1').is_file():
        raise RuntimeError(f'Libraries without a copyright file: {missing}')


def check_bundle(executable):
    subprocess.run(['node', 'packaging/release/inspect.mjs', executable], check=True)
    for path in executable.parents[2].rglob('*'):
        if not path.is_symlink() and path.is_file():
            check_glibc(path)


def launch(version, identifier, binary, *args):
    with tempfile.TemporaryDirectory() as home:
        data = Path(home) / 'data'
        config = Path(home) / 'config'
        env = dict(os.environ, HOME=home, XDG_DATA_HOME=str(data),
                   XDG_CONFIG_HOME=str(config), XDG_CACHE_HOME=home + '/cache')
        app = subprocess.Popen([binary, *args], env=env, start_new_session=True)
        try:
            log = data / identifier / 'logs/main.log'
            deadline = time.monotonic() + 60
            lines = ''

            def logged(event):
                return re.search(rf' {event} {re.escape(version)} linux', lines)

            while app.poll() is None:
                if log.exists():
                    lines = log.read_text()
                if logged('page ready') or time.monotonic() >= deadline:
                    break
                time.sleep(0.5)
            if (app.poll() is not None or not (config / identifier).is_dir()
                    or re.search(' ERROR |panic|fatal', lines, re.I)
                    or not logged('started') or not logged('page ready')):
                raise RuntimeError(f'Startup failed for {binary}')
            print(f'Verified started and page ready in {log}')
        finally:
            if app.poll() is None:
                os.killpg(app.pid, signal.SIGTERM)
            code = app.wait(timeout=15)
    return code


SAVED = {
    'schemaVersion': 1,
    'appearance': {'themeId': 'amber'},
    'window': {'bounds': {'x': 120, 'y': 90, 'width': 640, 'height': 480}},
}


def wait_until(condition, seconds):
    deadline = time.monotonic() + seconds
    while not condition():
        if time.monotonic() >= deadline:
            return False
        time.sleep(0.25)
    return True


def processes(binary, home):
    """The overlay processes of one test profile."""
    found = {}
    for process in Path('/proc').glob('[0-9]*'):
        try:
            program = os.readlink(process / 'exe').removesuffix(' (deleted)')
            if Path(program).name == binary and f'HOME={home}'.encode() in (process / 'environ').read_bytes().split(b'\0'):
                found[int(process.name)] = (process / 'exe').read_bytes()
        except OSError:
            continue
    return found


def update(label, names, start, replace, wanted, reopens=False):
    """Replaces a running overlay and expects the new build with the same settings.

    A build from before the self-update needs the player to open the new one."""
    identifier, binary = names
    with tempfile.TemporaryDirectory() as home:
        settings = Path(home) / 'config' / identifier / 'settings.json'
        settings.parent.mkdir(parents=True)
        settings.write_text(json.dumps(SAVED))
        env = dict(os.environ, HOME=home, XDG_DATA_HOME=home + '/data', XDG_CONFIG_HOME=home + '/config',
                   XDG_CACHE_HOME=home + '/cache')
        log = Path(home) / 'data' / identifier / 'logs/main.log'

        def ready():
            return len(re.findall(' page ready ', log.read_text())) if log.exists() else 0

        def is_new():
            running = processes(binary, home)
            return len(running) == 1 and old not in running and wanted in running.values()

        children = [subprocess.Popen(start, env=env, start_new_session=True)]
        try:
            if not wait_until(lambda: ready() == 1, 60):
                raise RuntimeError(f'{label}: the old build did not start')
            (old,) = processes(binary, home)
            replace()
            if not wait_until(is_new, 30):
                if reopens:
                    raise RuntimeError(f'{label}: the overlay did not reopen itself')
                children.append(subprocess.Popen(start, env=env, start_new_session=True))
            if not wait_until(lambda: is_new() and ready() == 2, 60):
                raise RuntimeError(f'{label}: the new build did not take over: {log.read_text()}')
            time.sleep(3)
            if not is_new():
                raise RuntimeError(f'{label}: the new build did not keep running')
        finally:
            for pid in processes(binary, home):
                os.kill(pid, signal.SIGTERM)
            for child in children:
                child.wait(timeout=20)
            wait_until(lambda: not processes(binary, home), 20)
        saved = json.loads(settings.read_text())
        if (saved['window']['bounds'] != SAVED['window']['bounds']
                or saved['appearance']['themeId'] != SAVED['appearance']['themeId']):
            raise RuntimeError(f'{label}: the update changed the settings: {saved}')
        if re.search(' ERROR |panic|fatal', log.read_text(), re.I):
            raise RuntimeError(f'{label}: {log.read_text()}')
    print(f'Verified update in place: {label}')


def replace_file(new, target):
    stage = target.with_suffix('.part')
    shutil.copy2(new, stage)
    stage.chmod(0o755)
    stage.replace(target)


def next_builds(image, deb, binary, folder):
    """The same packages with another program, as the next release has."""
    def change(program):
        with program.open('ab') as stream:
            stream.write(b'next')

    subprocess.run(['dpkg-deb', '-R', deb, 'next'], cwd=folder, check=True)
    change(folder / 'next/usr/bin' / binary)
    control = folder / 'next/DEBIAN/control'
    control.write_text(re.sub('(?m)^(Version: .*)$', r'\1+next', control.read_text()))
    next_deb = folder / 'next.deb'
    subprocess.run(['dpkg-deb', '--root-owner-group', '-b', 'next', next_deb], cwd=folder, check=True,
                   stdout=subprocess.DEVNULL)
    root = folder / 'squashfs-root'
    change(root / 'usr/bin' / binary)
    subprocess.run(['mksquashfs', root, 'next.squashfs', '-root-owned', '-noappend', '-quiet', '-no-progress',
                    '-comp', 'gzip'], cwd=folder, check=True)
    offset = int(subprocess.check_output([image, '--appimage-offset']))
    next_image = folder / 'next.AppImage'
    next_image.write_bytes(image.read_bytes()[:offset] + (folder / 'next.squashfs').read_bytes())
    next_image.chmod(0o755)
    return next_image, next_deb


def program_of(image, binary):
    with tempfile.TemporaryDirectory() as folder:
        subprocess.run([image, '--appimage-extract', 'usr/bin/*'], cwd=folder, check=True, stdout=subprocess.DEVNULL)
        return (Path(folder) / 'squashfs-root/usr/bin' / binary).read_bytes()


def install(package):
    subprocess.run(['sudo', 'apt-get', 'install', '-y', package], check=True)


def updates(names, image, deb, previous):
    """Every published build must update to this one, and this one to the next."""
    binary = names[1]
    installed = Path('/usr/bin') / binary
    with tempfile.TemporaryDirectory() as folder:
        folder = Path(folder)
        subprocess.run([image, '--appimage-extract'], cwd=folder, check=True, stdout=subprocess.DEVNULL)
        next_image, next_deb = next_builds(image, deb, binary, folder)
        cases = [('this build', image, deb, next_image, next_deb, True)]
        for release in sorted(Path(previous).iterdir()):
            unpacked = folder / release.name
            unpacked.mkdir()
            for file in release.iterdir():
                if file.suffix == '.zip':
                    with zipfile.ZipFile(file) as packed:
                        packed.extractall(unpacked)
                else:
                    shutil.copy(file, unpacked)
            (old_image,) = (folder / release.name).rglob('*.AppImage')
            (old_deb,) = (folder / release.name).rglob('*.deb')
            cases.append((release.name, old_image, old_deb, image, deb, False))
        for name, old_image, old_deb, new_image, new_deb, reopens in cases:
            target = folder / 'installed.AppImage'
            replace_file(old_image, target)
            update(f'{name}, AppImage', names, [target], lambda: replace_file(new_image, target),
                   program_of(new_image, binary), reopens)
            install(old_deb)
            try:
                subprocess.run(['dpkg-deb', '-x', new_deb, 'wanted'], cwd=folder, check=True)
                update(f'{name}, Debian package', names, [installed], lambda: install(new_deb),
                       (folder / 'wanted/usr/bin' / binary).read_bytes(), reopens)
            finally:
                subprocess.run(['sudo', 'apt-get', 'remove', '-y', binary], check=True)


def smoke(channel, previous):
    source = 'tauri.prod.conf.json' if channel == 'prod' else 'tauri.conf.json'
    config = json.loads((Path('src-tauri') / source).read_text())
    version, product, identifier, binary = (
        config[key] for key in ('version', 'productName', 'identifier', 'mainBinaryName'))
    image, deb = (Path('artifacts').resolve() / f'{product}-{version}{suffix}'
                  for suffix in ('.AppImage', '.deb'))
    subprocess.run(['node', 'packaging/release/inspect.mjs', image, deb], check=True)
    image.chmod(0o755)
    check_glibc(image)
    with tempfile.TemporaryDirectory() as folder:
        subprocess.run([image, '--appimage-extract'], cwd=folder, check=True, stdout=subprocess.DEVNULL)
        check_bundle(Path(folder) / 'squashfs-root/usr/bin' / binary)
        check_media(Path(folder) / 'squashfs-root')
        check_licenses(Path(folder) / 'squashfs-root')
        subprocess.run(['dpkg-deb', '-x', deb, 'deb'], cwd=folder, check=True)
        check_bundle(Path(folder) / 'deb/usr/bin' / binary)
    launch(version, identifier, image)
    launch(version, identifier, image, '--appimage-extract-and-run')
    installed = Path('/usr/bin') / binary
    if installed.exists():
        raise RuntimeError('Expected a clean runner')
    subprocess.run(['sudo', 'apt-get', 'install', '-y', deb], check=True)
    try:
        if launch(version, identifier, installed) != 0:
            raise RuntimeError('The overlay did not exit cleanly')
    finally:
        subprocess.run(['sudo', 'apt-get', 'remove', '-y', binary], check=True)
    if installed.exists():
        raise RuntimeError('Debian removal failed')
    updates((identifier, binary), image, deb, previous)


if __name__ == '__main__':
    smoke(*sys.argv[1:])
