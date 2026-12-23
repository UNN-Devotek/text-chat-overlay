import base64, ctypes, hashlib, hmac, json, os, pathlib, subprocess, time
from ctypes import wintypes as w
from PIL import ImageGrab

u = ctypes.WinDLL("user32", use_last_error=True)
k = ctypes.WinDLL("kernel32", use_last_error=True)
u.SetProcessDpiAwarenessContext(ctypes.c_void_p(-4))
u.GetForegroundWindow.restype = w.HWND
u.WindowFromPoint.restype = w.HWND
u.WindowFromPoint.argtypes = [w.POINT]
u.GetAncestor.restype = w.HWND
u.GetAncestor.argtypes = [w.HWND, w.UINT]
u.SendMessageTimeoutW.argtypes = [w.HWND, w.UINT, w.WPARAM, w.LPARAM, w.UINT, w.UINT, ctypes.c_void_p]
OUT = pathlib.Path(r"C:\trial\out"); OUT.mkdir(parents=True, exist_ok=True)
GAME = pathlib.Path(r"C:\trial\Fallout 76")
ROOT = pathlib.Path.cwd()
PROFILE = pathlib.Path(os.environ["APPDATA"]) / "text-chat-overlay.dev"
report = open(OUT / "report.txt", "w", encoding="utf-8")
KEY = "trial-token-key-that-is-long-enough-000"

def say(*text):
    line = " ".join(str(t) for t in text)
    print(line, flush=True); report.write(line + "\n"); report.flush()

def mint(name, ttl):
    digest = hashlib.sha256(name.strip().lower().encode()).digest()
    number = int.from_bytes(digest[:6], "big") + 1
    expiry = int((time.time() + ttl) * 1000)
    b64 = lambda b: base64.urlsafe_b64encode(b).rstrip(b"=").decode()
    body = b64(json.dumps({"id": number, "name": name, "expiry": expiry, "game": False}).encode())
    mac = b64(hmac.new(KEY.encode(), body.encode(), hashlib.sha256).digest())
    return number, f"{body}.{mac}", expiry

def text_of(h):
    b = ctypes.create_unicode_buffer(200); u.GetWindowTextW(h, b, 200); return b.value

def pid_of(h):
    p = w.DWORD(); u.GetWindowThreadProcessId(h, ctypes.byref(p)); return p.value

def windows(pid):
    found = []
    @ctypes.WINFUNCTYPE(w.BOOL, w.HWND, w.LPARAM)
    def each(h, _):
        if pid_of(h) == pid: found.append(h)
        return True
    u.EnumWindows(each, 0)
    return found

def overlay_window():
    return next((h for h in windows(overlay.pid) if text_of(h).startswith("Text Chat Overlay")), None)

def rect(h):
    r = w.RECT(); u.GetWindowRect(h, ctypes.byref(r)); return r.left, r.top, r.right, r.bottom

def owner(h):
    if not h: return "none"
    pid = pid_of(h)
    return {overlay.pid: "overlay", game and game.pid: "game"}.get(pid, f"other({text_of(h)!r})")

def state(label):
    h = overlay_window()
    p = w.POINT(); u.GetCursorPos(ctypes.byref(p))
    under = u.GetAncestor(u.WindowFromPoint(p), 2)
    front = owner(u.GetForegroundWindow())
    if h is None: return say(f"[{label}] no overlay window, front={front}")
    ex = u.GetWindowLongW(h, -20)
    flags = [n for n, bit in (("topmost", 8), ("transparent", 0x20), ("layered", 0x80000), ("noactivate", 0x08000000), ("toolwindow", 0x80), ("noredirection", 0x200000)) if ex & bit]
    say(f"[{label}] visible={bool(u.IsWindowVisible(h))} minimized={bool(u.IsIconic(h))} rect={rect(h)} flags={flags} front={front} pointer={p.x},{p.y} over={owner(under)}")

count = 0
def shot(label):
    global count; count += 1
    ImageGrab.grab().save(OUT / f"{count:02d}-{label}.png")

EXTENDED = {0x2D, 0x2E, 0x24, 0x21, 0x22, 0x23}
def key(vk, pause=1.0):
    scan = u.MapVirtualKeyW(vk, 0); flag = 1 if vk in EXTENDED else 0
    u.keybd_event(vk, scan, flag, 0); time.sleep(0.05); u.keybd_event(vk, scan, flag | 2, 0); time.sleep(pause)

def type_text(text):
    for c in text:
        vk = u.VkKeyScanW(ord(c)); shift = vk & 0x100
        if shift: u.keybd_event(0x10, 0, 0, 0)
        key(vk & 0xFF, 0.03)
        if shift: u.keybd_event(0x10, 0, 2, 0)
    time.sleep(0.4)

def move(x, y, pause=0.6): u.SetCursorPos(x, y); u.mouse_event(1, 0, 0, 0, 0); time.sleep(pause)
def click(x, y, pause=1.0):
    move(x, y); u.mouse_event(2, 0, 0, 0, 0); time.sleep(0.05); u.mouse_event(4, 0, 0, 0, 0); time.sleep(pause)
def double_click(x, y):
    move(x, y)
    for _ in range(2): u.mouse_event(2, 0, 0, 0, 0); time.sleep(0.05); u.mouse_event(4, 0, 0, 0, 0); time.sleep(0.12)
    time.sleep(2)
def drag(a, b):
    move(*a); u.mouse_event(2, 0, 0, 0, 0); time.sleep(0.2)
    for i in range(1, 11):
        u.SetCursorPos(a[0] + (b[0] - a[0]) * i // 10, a[1] + (b[1] - a[1]) * i // 10); u.mouse_event(1, 0, 0, 0, 0); time.sleep(0.05)
    u.mouse_event(4, 0, 0, 0, 0); time.sleep(1)

seen = 0
def game_log(label):
    global seen
    lines = (OUT / "game.log").read_text().split() if False else (OUT / "game.log").read_text().splitlines() if (OUT / "game.log").exists() else []
    say(f"    game received after {label}: {lines[seen:]}"); seen = len(lines)

overlay_log = PROFILE  # replaced below
def tail_log():
    for p in list(pathlib.Path(os.environ["LOCALAPPDATA"]).glob("text-chat-overlay.dev/logs/main.log")) + list(PROFILE.glob("logs/main.log")):
        return p
def wait_log(text, limit=40):
    end = time.time() + limit
    while time.time() < end:
        p = tail_log()
        if p and text in p.read_text(errors="replace"): return True
        time.sleep(0.3)
    say("NOT IN LOG:", text); return False

env = dict(os.environ, TCO_MOCK_ACCESS_CODE="trial-access-code", TCO_MOCK_TOKEN_KEY=KEY, TCO_MOCK_BOT_INTERVAL_S="4",
           TCO_MOCK_SIMULATE_PEERS="true", TCO_MOCK_BIND="[::1]:18443" if False else "127.0.0.1:18443",
           TCO_MOCK_TLS_CERT=str(ROOT / "tests/relay/tls/localhost.pem"), TCO_MOCK_TLS_KEY=str(ROOT / "tests/relay/tls/localhost.key"))
relay_exe = next((ROOT / "tests/relay/target/debug").glob("*relay*.exe"))
relay = subprocess.Popen([str(relay_exe)], env=env, stdout=open(OUT / "relay.log", "w"), stderr=subprocess.STDOUT)
time.sleep(2); say("relay running", relay.poll() is None, "screen", u.GetSystemMetrics(0), u.GetSystemMetrics(1))

token_file = GAME / "Data" / "modsdata" / "textchat-dev.json"; token_file.parent.mkdir(parents=True, exist_ok=True)
number, token, expiry = mint("TrialDweller", 200)
token_file.write_text(json.dumps({"tokens": {str(number): {"token": token, "expiresAt": expiry, "note": "kept"}, "7": {"token": "other", "expiresAt": 5}}, "other": [1, 2]}))
PROFILE.mkdir(parents=True, exist_ok=True)
(PROFILE / "settings.json").write_text(json.dumps({"schemaVersion": 1, "setup": {"gameDirectory": "\\\\?\\" + str(GAME), "activeAccount": {"source": "mod", "id": str(number)}, "onboarded": True, "signedOut": False}}))

game = None
exe = next((ROOT / "src-tauri/target/debug").glob("text-chat-overlay*.exe"))
started = time.time()
overlay = subprocess.Popen([str(exe)], stderr=open(OUT / "stderr.log", "w"))
wait_log("page ready"); say(f"page ready after {time.time() - started:.1f}s"); time.sleep(1)
state("started without a game"); shot("no-game")

game = subprocess.Popen([str(GAME / "Fallout76.exe"), str(OUT / "game.log")])
time.sleep(1); g = [h for h in windows(game.pid) if u.IsWindowVisible(h)]; u.SetForegroundWindow(g[0]) if g else None
time.sleep(9); state("game started"); shot("game-started"); game_log("start")
key(0x57); state("W in the game"); game_log("W")
key(0x2D); state("Insert"); shot("insert")
type_text("hello from windows"); shot("typed"); key(0x0D, 2); state("Enter"); shot("sent"); game_log("Insert, text and Enter")
key(0x57); game_log("W after sending")
from PIL import ImageChops
def feed():
    L, T, R, B = rect(overlay_window()); shot("feed"); return ImageGrab.grab().crop((L + 8, T + 130, R - 24, B - 110))
def wheel(delta, times=1, gap=1.5):
    for _ in range(times): u.mouse_event(0x800, 0, 0, ctypes.c_ulong(delta & 0xFFFFFFFF), 0); time.sleep(gap)
def compare(label, a, b, same):
    box = ImageChops.difference(a.convert("RGB"), b.convert("RGB")).getbbox(); say("  ok  " if (box is None) == same else "  WRONG", label, "changed area", box, "of", a.size)
key(0x2D); type_text("/mock flood 100"); key(0x0D, 2); key(0x2D, 1.5); L, T, R, B = rect(overlay_window()); move((L + R) // 2, (T + B) // 2)
for name, delta in (("notch", 120), ("fine step", 24)):
    last = feed()
    for turn in (1, 2, 3): wheel(delta); now = feed(); compare(f"single {name} {turn} up", last, now, False); last = now
    time.sleep(9); compare(f"the place stays after a {name}", last, feed(), True); wheel(-120, 6, 0.3); time.sleep(1); last = feed(); time.sleep(9); compare("the end follows new messages", last, feed(), False)
key(0x1B); game_log("the wheel")
L, T, R, B = rect(overlay_window()); cx, cy = (L + R) // 2, (T + B) // 2
W, H = u.GetSystemMetrics(0), u.GetSystemMetrics(1)
out = (W - 30, H - 60)
move(*out); state("pointer outside"); move(cx, cy, 1); state("pointer over the overlay"); move(*out, 1); state("pointer outside again")
click(*out); state("click in the game"); game_log("click")
click(cx, cy); state("click on the overlay"); game_log("click on the overlay")
key(0x1B); state("Escape"); game_log("Escape")
key(0x24, 2); state("Home"); shot("settings"); key(0x1B, 1.5); state("Escape from settings"); shot("settings-closed"); game_log("Home and Escape")
key(0x22); state("PageDown"); shot("next-channel")
key(0x2D); key(0x1B); state("Insert then Escape")
key(0x2E, 1.5); state("Delete hides"); shot("hidden"); key(0x2E, 1.5); state("Delete shows"); shot("shown-again")
key(0x2D); L, T, R, B = rect(overlay_window()); drag((L + 330, T + 12), (L + 430, T + 72)); state("dragged"); shot("dragged")
step = 30
for hold in (0, 0.02, 0.05, 0.1, 0.15, 0.25, 0.4, 0.7):
    L, T, R, B = rect(overlay_window()); move(L + 330, T + 12); u.mouse_event(2, 0, 0, 0, 0); time.sleep(hold); u.mouse_event(4, 0, 0, 0, 0); time.sleep(1)
    drag((L + 330, T + 12), (L + 330 + step, T + 32 if step > 0 else T - 8)); moved = rect(overlay_window())
    say(f"a drag after a still click of {hold} s moves the window:", moved[0] - L == step, moved, (L, T, R, B)); step = -step
for hold in (0, 0.05, 0.15, 0.4):
    L, T, R, B = rect(overlay_window()); double_click(L + 330, T + 12); big = rect(overlay_window())
    move(big[0] + 330, big[1] + 20); u.mouse_event(2, 0, 0, 0, 0); time.sleep(hold); u.mouse_event(4, 0, 0, 0, 0); time.sleep(1); still = rect(overlay_window())
    drag((big[0] + 330, big[1] + 20), (big[0] + 430, big[1] + 90)); moved = rect(overlay_window())
    say(f"maximized, still click of {hold} s: stays", still == big, "a drag then restores", moved[2] - moved[0] == R - L, moved, big)
L, T, R, B = rect(overlay_window()); drag((R - 2, B - 2), (R + 60, B + 40)); state("resized"); shot("resized"); L, T, R, B = rect(overlay_window()); click(R - 34, T + 12, 2); state("collapsed with the button"); shot("collapsed"); key(0x2D, 1.5); state("Insert expands"); key(0x1B); state("Escape after resize")
note = subprocess.Popen(["notepad.exe"]); time.sleep(4); state("another app in front"); shot("other-app"); game_log("another app")
key(0x2D); state("Insert in another app"); subprocess.run(["taskkill", "/F", "/IM", "notepad.exe"], capture_output=True)
time.sleep(1); click(*out); time.sleep(1); state("back in the game")
key(0x2D, 1.5); L, T, R, B = rect(overlay_window()); double_click(L + 330, T + 12); state("maximized"); shot("maximized")
key(0x24, 1.5); state("settings on the maximized window"); key(0x1B, 1.5); state("settings closed on the maximized window")
key(0x2D, 1.5); L, T, R, B = rect(overlay_window()); drag((L + 330, T + 12), (L + 430, T + 112)); state("dragged from maximized"); shot("dragged-from-maximized"); key(0x1B); state("Escape after maximized")
key(0x2D, 1.5); before = rect(overlay_window()); u.ShowWindow(overlay_window(), 6); time.sleep(1.5); state("minimized"); key(0x2D, 2); state("Insert after minimize"); say("same place after minimize and Insert:", rect(overlay_window()) == before); key(0x1B)
u.ShowWindow(overlay_window(), 6); time.sleep(1.5); key(0x24, 2); state("Home after minimize"); shot("home-after-minimize"); key(0x1B, 1.5); state("settings closed after minimize"); say("same place after minimize, Home and Escape:", rect(overlay_window()) == before)
for turn in (1, 2):
    before = tail_log().read_text(errors="replace").count("page ready"); start = time.time()
    subprocess.run(["powershell", "-c", "Get-CimInstance Win32_Process -Filter \"Name='msedgewebview2.exe'\" | Where-Object { $_.CommandLine -like '*--type=renderer*' -and $_.CommandLine -like '*text-chat-overlay*' } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force }"])
    while time.time() - start < 30 and tail_log().read_text(errors="replace").count("page ready") == before: time.sleep(0.1)
    say(f"page crash {turn}: page ready {before} -> {tail_log().read_text(errors='replace').count('page ready')} after {time.time() - start:.1f}s")
shot("after-crash")
subprocess.run([str(exe)]); time.sleep(2); state("second launch"); shot("second-launch")
click(*out); state("game again")
data = json.loads(token_file.read_text()); mine = data["tokens"][str(number)]
say("renewal saved:", mine["token"] != token, "note kept:", mine.get("note") == "kept", "other account kept:", data["tokens"]["7"] == {"token": "other", "expiresAt": 5} and data["other"] == [1, 2], "files:", sorted(p.name for p in token_file.parent.iterdir()))
subprocess.run(["powershell", "-c", f"Get-CimInstance Win32_Process | Where-Object {{ $_.ProcessId -eq {overlay.pid} -or $_.ParentProcessId -eq {overlay.pid} }} | ForEach-Object {{ \"$($_.Name) $([int]($_.WorkingSetSize/1MB)) MB\" }}"])
game.kill(); time.sleep(10); state("game closed"); shot("game-closed")
h = overlay_window(); before = (PROFILE / "settings.json").read_text()
all_windows = windows(overlay.pid)
for m, a in ((0x11, 0), (0x16, 1)):
    for x in all_windows: u.SendMessageTimeoutW(x, m, a, 0, 2, 3000, None)
time.sleep(3)
say("after the session end: exit code", overlay.poll())
settings = json.loads((PROFILE / "settings.json").read_text()); say("saved window:", json.dumps(settings.get("window")))
if overlay.poll() is None: overlay.kill()
relay.kill()
p = tail_log(); say("log file:", p is not None)
if p: text = p.read_text(errors="replace"); (OUT / "main.log").write_text(text); say(text)
