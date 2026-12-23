"""Launch a direct application executable and observe its first mapped window."""
import argparse
import json
import os
import re
import subprocess
import time
from pathlib import Path


def x11(pid):
    windows = subprocess.check_output(['xprop', '-root', '_NET_CLIENT_LIST'], text=True)
    for window in re.findall(r'0x[\da-fA-F]+', windows):
        owner = subprocess.run(['xprop', '-id', window, '_NET_WM_PID'],
                               capture_output=True, text=True)
        if owner.stdout.strip().endswith(f' = {pid}'):
            info = subprocess.run(['xwininfo', '-id', window], capture_output=True, text=True)
            if 'Map State: IsViewable' in info.stdout:
                return True
    return False


def windows(pid):
    import ctypes as c
    from ctypes import wintypes as w
    user = c.windll.user32
    found = False

    @c.WINFUNCTYPE(w.BOOL, w.HWND, w.LPARAM)
    def visit(hwnd, _):
        nonlocal found
        owner = w.DWORD()
        user.GetWindowThreadProcessId(w.HWND(hwnd), c.byref(owner))
        found |= owner.value == pid and bool(user.IsWindowVisible(w.HWND(hwnd)))
        return not found

    user.EnumWindows(visit, 0)
    return found


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('output', type=Path)
    parser.add_argument('command', nargs='+')
    args = parser.parse_args()
    visible = windows if os.name == 'nt' else x11
    app = subprocess.Popen(args.command)
    print('PID', app.pid, flush=True)
    deadline = time.monotonic() + 60
    while app.poll() is None and time.monotonic() < deadline:
        if visible(app.pid):
            args.output.write_text(json.dumps(dict(mark='visible', time=time.time() * 1000,
                                                   pid=app.pid)), encoding='utf-8')
            break
        time.sleep(.005)
    else:
        raise SystemExit('No visible application window')
