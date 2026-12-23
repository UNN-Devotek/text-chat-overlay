import json
import os
from pathlib import Path
import re
import signal
import subprocess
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


def check_bundle(root):
    executable = root / 'usr/bin/text-chat-overlay'
    subprocess.run(['node', 'packaging/release/inspect.mjs', executable], check=True)
    for path in root.rglob('*'):
        if not path.is_symlink() and path.is_file():
            check_glibc(path)


def launch(version, binary, *args):
    with tempfile.TemporaryDirectory() as home:
        data = Path(home) / 'data'
        config = Path(home) / 'config'
        env = dict(os.environ, HOME=home, XDG_DATA_HOME=str(data),
                   XDG_CONFIG_HOME=str(config), XDG_CACHE_HOME=home + '/cache')
        app = subprocess.Popen([binary, *args], env=env, start_new_session=True)
        try:
            log = data / 'text-chat-overlay/logs/main.log'
            deadline = time.monotonic() + 60
            lines = ''
            while app.poll() is None:
                if log.exists():
                    lines = log.read_text()
                if f' page ready {version} linux' in lines or time.monotonic() >= deadline:
                    break
                time.sleep(0.5)
            if (app.poll() is not None or not (config / 'text-chat-overlay').is_dir()
                    or re.search(' ERROR |panic|fatal', lines, re.I)
                    or f' started {version} linux' not in lines
                    or f' page ready {version} linux' not in lines):
                raise RuntimeError(f'Startup failed for {binary}')
            print(f'Verified started and page ready in {log}')
        finally:
            if app.poll() is None:
                os.killpg(app.pid, signal.SIGTERM)
            app.wait(timeout=15)


def smoke():
    version = json.loads(Path('src-tauri/tauri.prod.conf.json').read_text())['version']
    prefix = Path('artifacts').resolve() / f'Text Chat Overlay-{version}'
    image = Path(f'{prefix}.AppImage')
    deb = Path(f'{prefix}.deb')
    subprocess.run(['node', 'packaging/release/inspect.mjs', image, deb], check=True)
    image.chmod(0o755)
    check_glibc(image)
    with tempfile.TemporaryDirectory() as folder:
        subprocess.run([image, '--appimage-extract'], cwd=folder, check=True, stdout=subprocess.DEVNULL)
        check_bundle(Path(folder) / 'squashfs-root')
        subprocess.run(['dpkg-deb', '-x', deb, 'deb'], cwd=folder, check=True)
        check_bundle(Path(folder) / 'deb')
    launch(version, image)
    launch(version, image, '--appimage-extract-and-run')
    installed = Path('/usr/bin/text-chat-overlay')
    if installed.exists():
        raise RuntimeError('Expected a clean runner')
    subprocess.run(['sudo', 'apt-get', 'install', '-y', deb], check=True)
    try:
        launch(version, installed)
    finally:
        subprocess.run(['sudo', 'apt-get', 'remove', '-y', 'text-chat-overlay'], check=True)
    if installed.exists():
        raise RuntimeError('Debian removal failed')


if __name__ == '__main__':
    smoke()
