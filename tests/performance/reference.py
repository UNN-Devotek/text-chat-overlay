"""Fetch the pinned source or inventory untouched native artifacts. Never launch them."""
import argparse
import hashlib
import json
import urllib.request
from pathlib import Path

COMMIT = '22b24032333aa7d5d247210d861126e7c6f0f6a6'
URL = 'https://codeload.github.com/UNN-Devotek/FCM-Fallout-Chat-Mod/tar.gz/' + COMMIT
SHA256 = 'b7d87b3a06bab052f85d48773e7eb4d16aeb419f98a16d8a4363c241f841c1ca'


def digest(stream, output=None):
    result = hashlib.sha256()
    while chunk := stream.read(1024 * 1024):
        result.update(chunk)
        if output:
            output.write(chunk)
    return result.hexdigest()


def fetch(path):
    with urllib.request.urlopen(URL, timeout=60) as response, path.open('xb') as output:
        try:
            if digest(response, output) != SHA256:
                raise ValueError('Unexpected Electron source hash')
        except BaseException:
            output.close()
            path.unlink()
            raise


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--fetch', type=Path)
    parser.add_argument('--output', type=Path)
    for kind in ('setup', 'portable', 'appimage', 'deb'):
        parser.add_argument('--' + kind, type=Path)
    args = vars(parser.parse_args())
    source = args.pop('fetch')
    output = args.pop('output')
    if source:
        fetch(source)
    inventory = {}
    for kind, path in args.items():
        if path:
            with path.open('rb') as stream:
                inventory[kind] = dict(bytes=path.stat().st_size, sha256=digest(stream))
    text = json.dumps(inventory, indent=2)
    if output:
        output.write_text(text, encoding='utf-8')
    else:
        print(text)
