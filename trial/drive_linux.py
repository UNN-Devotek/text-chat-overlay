import base64, hashlib, hmac, json, os, pathlib, re, subprocess, sys, time
OUT = pathlib.Path(sys.argv[1]); OUT.mkdir(parents=True, exist_ok=True)
HOME = pathlib.Path.home(); GAME = HOME / "Fallout 76"; ROOT = pathlib.Path(sys.argv[2])
PROFILE = HOME / ".config/text-chat-overlay.dev"; LOG = HOME / ".local/share/text-chat-overlay.dev/logs/main.log"
KEY = "trial-token-key-that-is-long-enough-000"
report = open(OUT / "report.txt", "w")
def say(*t):
    line = f"{time.time() % 1000:.3f} " + " ".join(str(x) for x in t); print(line, flush=True); report.write(line + "\n"); report.flush()
def run(*a, **k): return subprocess.run([str(x) for x in a], capture_output=True, text=True, timeout=20, **k).stdout.strip()
def mint(name, ttl):
    number = int.from_bytes(hashlib.sha256(name.lower().encode()).digest()[:6], "big") + 1
    expiry = int((time.time() + ttl) * 1000); b64 = lambda b: base64.urlsafe_b64encode(b).rstrip(b"=").decode()
    body = b64(json.dumps({"id": number, "name": name, "expiry": expiry, "game": False}).encode())
    return number, f"{body}.{b64(hmac.new(KEY.encode(), body.encode(), hashlib.sha256).digest())}", expiry
def overlay_window():
    ids = run("xdotool", "search", "--name", "^Text Chat Overlay").split()
    return next((i for i in ids if "WM_CLASS(STRING)" in run("xprop", "-id", i, "WM_CLASS")), None)
def name_of(i): return run("xdotool", "getwindowname", i) if i else "none"
def rect(i):
    g = dict(l.split("=") for l in run("xdotool", "getwindowgeometry", "--shell", i).splitlines() if "=" in l)
    x, y, w, h = (int(g[k]) for k in ("X", "Y", "WIDTH", "HEIGHT")); return x, y, x + w, y + h
def state(label):
    i = overlay_window(); active = run("xdotool", "getactivewindow"); focus = run("xdotool", "getwindowfocus")
    if not i: return say(f"[{label}] no overlay window, active={name_of(active)}")
    mapped = "IsViewable" in run("xwininfo", "-id", i); props = run("xprop", "-id", i, "_NET_WM_STATE", "WM_CLASS")
    say(f"[{label}] visible={mapped} rect={rect(i)} {props!r} active={name_of(active)!r} focus={name_of(focus)!r}")
count = 0
def shot(label):
    global count; count += 1; path = OUT / f"{count:02d}-{label}.png"
    if os.environ.get("TRIAL_SHOTS") != "kwin":
        i = overlay_window()
        return i and run("import", "-window", i, path)
    try:
        import dbus
        r, w = os.pipe(); bus = dbus.SessionBus()
        shooter = dbus.Interface(bus.get_object("org.kde.KWin", "/org/kde/KWin/ScreenShot2"), "org.kde.KWin.ScreenShot2")
        import threading; chunks = []
        t = threading.Thread(target=lambda: [chunks.append(b) for b in iter(lambda: os.read(r, 1 << 20), b"")]); t.start()
        meta = shooter.CaptureWorkspace({"native-resolution": True}, dbus.types.UnixFd(w)); os.close(w); t.join(10)
        from PIL import Image
        Image.frombuffer("RGBA", (int(meta["width"]), int(meta["height"])), b"".join(chunks), "raw", "BGRA", int(meta["stride"]), 1).convert("RGB").save(path)
    except Exception as e: say("no screenshot:", type(e).__name__, str(e)[:200])
def key(k, pause=1.0): say("press", k); run("xdotool", "key", k); time.sleep(pause)
def type_text(t): run("xdotool", "type", "--delay", "40", t); time.sleep(0.5)
def move(x, y, pause=0.6):
    run("xdotool", "mousemove_relative", "--", -4000, -4000); time.sleep(0.05); run("xdotool", "mousemove_relative", "--", x, y); say("pointer", run("xdotool", "getmouselocation")); time.sleep(pause)
def click(x, y, pause=1.0): move(x, y); run("xdotool", "click", "1"); time.sleep(pause)
def drag(a, b):
    move(*a); run("xdotool", "mousedown", "1"); time.sleep(0.2)
    for i in range(1, 11): run("xdotool", "mousemove_relative", "--", (b[0] - a[0]) // 10, (b[1] - a[1]) // 10); time.sleep(0.05)
    run("xdotool", "mouseup", "1"); time.sleep(1)
if len(sys.argv) > 3:
    os.environ["TRIAL_SHOTS"] = "kwin"; time.sleep(2); shot("probe"); time.sleep(1); shot("probe"); sys.exit()
seen = 0
def game_log(label):
    global seen; p = OUT / "game.log"; lines = p.read_text().splitlines() if p.exists() else []
    say(f"    game received after {label}: {lines[seen:]}"); seen = len(lines)
def wait_log(text, limit=40):
    end = time.time() + limit
    while time.time() < end:
        if LOG.exists() and text in LOG.read_text(): return True
        time.sleep(0.3)
    say("NOT IN LOG:", text)
say("session", {k: os.environ.get(k) for k in ("DISPLAY", "WAYLAND_DISPLAY", "XDG_CURRENT_DESKTOP", "XDG_SESSION_TYPE")}, run("kwin_wayland", "--version"))
env = dict(os.environ, TCO_MOCK_ACCESS_CODE="trial-access-code", TCO_MOCK_TOKEN_KEY=KEY, TCO_MOCK_BOT_INTERVAL_S="4", TCO_MOCK_SIMULATE_PEERS="true",
           TCO_MOCK_TLS_CERT=str(ROOT / "tests/relay/tls/localhost.pem"), TCO_MOCK_TLS_KEY=str(ROOT / "tests/relay/tls/localhost.key"))
relay_exe = next(p for p in (ROOT / "tests/relay/target/debug").glob("*relay*") if p.is_file() and os.access(p, os.X_OK) and p.suffix == "")
relay = subprocess.Popen([relay_exe], env=env, stdout=open(OUT / "relay.log", "w"), stderr=subprocess.STDOUT); time.sleep(1)
token_file = GAME / "Data/modsdata/textchat-dev.json"; token_file.parent.mkdir(parents=True, exist_ok=True); (GAME / "Fallout76.exe").write_text("")
number, token, expiry = mint("TrialDweller", 200)
token_file.write_text(json.dumps({"tokens": {str(number): {"token": token, "expiresAt": expiry, "note": "kept"}, "7": {"token": "other", "expiresAt": 5}}, "other": [1, 2]}))
PROFILE.mkdir(parents=True, exist_ok=True)
(PROFILE / "settings.json").write_text(json.dumps({"schemaVersion": 1, "setup": {"gameDirectory": str(GAME), "activeAccount": {"source": "mod", "id": str(number)}, "onboarded": True, "signedOut": False}}))
exe = ROOT / "src-tauri/target/debug/text-chat-overlay"
overlay = subprocess.Popen([exe], stderr=open(OUT / "stderr.log", "w")); wait_log("page ready"); time.sleep(1)
state("started without a game"); shot("no-game")
game = subprocess.Popen([sys.executable, str(ROOT / "trial/game_linux.py"), str(GAME / "Fallout76.exe"), str(OUT / "game.log")]); time.sleep(10)
state("game started"); shot("game-started"); game_log("start")
key("w"); state("w in the game"); game_log("w")
key("Insert"); state("Insert"); shot("insert"); type_text("hello from linux"); shot("typed"); key("Return", 2); state("Enter"); shot("sent"); game_log("Insert, text and Enter")
key("w"); game_log("w after sending")
L, T, R, B = rect(overlay_window()); W, H = map(int, run("xdotool", "getdisplaygeometry").split()); out = (W - 30, H - 60)
move(*out); click(*out); state("click in the game"); game_log("click"); click((L + R) // 2, (T + B) // 2); state("click on the overlay"); game_log("click on the overlay")
key("Escape"); state("Escape"); key("Home", 2); state("Home"); shot("settings"); key("Escape", 1.5); state("Escape from settings"); game_log("Home and Escape")
key("Next"); state("PageDown"); shot("next-channel"); key("Insert"); key("Escape"); state("Insert then Escape")
key("Delete", 1.5); state("Delete hides"); shot("hidden"); key("Delete", 1.5); state("Delete shows"); shot("shown-again")
key("Insert"); L, T, R, B = rect(overlay_window()); drag((L + 330, T + 12), (L + 430, T + 72)); state("dragged"); shot("dragged"); L, T, R, B = rect(overlay_window()); drag((R - 2, B - 2), (R + 60, B + 40)); state("resized"); shot("resized"); L, T, R, B = rect(overlay_window()); click(R - 34, T + 12, 2); state("collapsed with the button"); shot("collapsed"); key("Insert", 1.5); state("Insert expands"); key("Escape"); state("Escape after resize")
other = subprocess.Popen([sys.executable, "-c", "import tkinter as t; r=t.Tk(className='other'); r.title('Other'); r.geometry('500x400+600+300'); r.mainloop()"]); time.sleep(3)
run("xdotool", "search", "--name", "^Other$", "windowactivate"); time.sleep(3); state("another app in front"); shot("other-app"); other.kill(); time.sleep(2)
click(*out); time.sleep(1); state("back in the game"); subprocess.run([exe], timeout=20); time.sleep(2); state("second launch"); shot("second-launch")
data = json.loads(token_file.read_text()); mine = data["tokens"][str(number)]
say("renewal saved:", mine["token"] != token, "note kept:", mine.get("note") == "kept", "others kept:", data["tokens"]["7"] == {"token": "other", "expiresAt": 5} and data["other"] == [1, 2], "files:", sorted(p.name for p in token_file.parent.iterdir()))
say(run("ps", "-o", "rss=,comm=", "--ppid", str(overlay.pid)), run("ps", "-o", "rss=,comm=", "-p", str(overlay.pid)))
game.kill(); time.sleep(11); state("game closed"); shot("game-closed")
overlay.terminate(); time.sleep(2); say("exit code", overlay.poll()); say("saved window:", json.dumps(json.loads((PROFILE / "settings.json").read_text()).get("window")))
relay.kill(); text = LOG.read_text() if LOG.exists() else ""; (OUT / "main.log").write_text(text); say(text)
