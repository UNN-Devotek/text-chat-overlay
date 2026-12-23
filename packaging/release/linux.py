import json
import os
from pathlib import Path
import re
import signal
import subprocess
import sys
import tempfile
import time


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
                return re.search(rf' {event} {re.escape(version)}(-dev\.\d+)? linux', lines)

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


def smoke(channel):
    prod = json.loads(Path('src-tauri/tauri.prod.conf.json').read_text())
    config = prod if channel == 'prod' else json.loads(Path('src-tauri/tauri.conf.json').read_text())
    version, product, identifier, binary = (
        prod['version'], config['productName'], config['identifier'], config['mainBinaryName'])
    image, deb = (next(Path('artifacts').resolve().glob(f'{product}-{version}*{suffix}'))
                  for suffix in ('.AppImage', '.deb'))
    subprocess.run(['node', 'packaging/release/inspect.mjs', image, deb], check=True)
    image.chmod(0o755)
    check_glibc(image)
    with tempfile.TemporaryDirectory() as folder:
        subprocess.run([image, '--appimage-extract'], cwd=folder, check=True, stdout=subprocess.DEVNULL)
        check_bundle(Path(folder) / 'squashfs-root/usr/bin' / binary)
        check_media(Path(folder) / 'squashfs-root')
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


if __name__ == '__main__':
    smoke(*sys.argv[1:] or ['prod'])
