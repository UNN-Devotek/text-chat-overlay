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
sys.path.insert(0, "/tmp/proto")
CODES = {"slash": 53, **{c: 2 + i for i, c in enumerate("1234567890")}, "Escape": 1, "Return": 28, "space": 57, "Home": 102, "Insert": 110, "Delete": 111,
         **{c: 16 + i for i, c in enumerate("qwertyuiop")}, **{c: 30 + i for i, c in enumerate("asdfghjkl")}, **{c: 44 + i for i, c in enumerate("zxcvbnm")}}
class Input:
    """Input at the compositor, like a real keyboard and mouse."""
    def __init__(self):
        from pywayland.client import Display
        from fake_input import OrgKdeKwinFakeInput
        self.display = Display(); self.display.connect(); registry = self.registry = self.display.get_registry(); found = []
        registry.dispatcher["global"] = lambda r, name, interface, version: interface == OrgKdeKwinFakeInput.name and found.append(r.bind(name, OrgKdeKwinFakeInput, min(version, 4)))
        self.display.roundtrip(); self.fake = found[0]; self.fake.authenticate("trial", "trial"); self.display.roundtrip()
    def key(self, name, down): self.fake.keyboard_key(CODES[name], int(down)); self.display.roundtrip()
    def motion(self, x, y): self.fake.pointer_motion_absolute(float(x), float(y)); self.display.roundtrip()
    def button(self, down): self.fake.button(0x110, int(down)); self.display.roundtrip()
def key(k, pause=1.0, hold=0.1):
    say("press", k, hold); inp.key(k, True); time.sleep(hold); inp.key(k, False); time.sleep(pause)
def type_text(t):
    for c in t: key_quiet({" ": "space", "/": "slash"}.get(c, c))
def key_quiet(k): inp.key(k, True); time.sleep(0.03); inp.key(k, False); time.sleep(0.03)
def move(x, y, pause=0.6):
    inp.motion(x - 8, y - 8); time.sleep(0.05); inp.motion(x, y); time.sleep(pause); say("pointer", (x, y), run("xdotool", "getmouselocation"))
def click(x, y, pause=1.0): move(x, y); inp.button(True); time.sleep(0.08); inp.button(False); time.sleep(pause)
def drag(a, b, steps=25):
    move(*a); inp.button(True); time.sleep(0.2)
    for i in range(1, steps + 1):
        inp.motion(a[0] + (b[0] - a[0]) * i // steps, a[1] + (b[1] - a[1]) * i // steps); time.sleep(0.06)
        if i % 5 == 0: say("    step", i, rect(overlay_window()))
    time.sleep(0.2); inp.button(False); time.sleep(1)
def focused(): return name_of(run("xdotool", "getactivewindow"))
def visible(): i = overlay_window(); return bool(i) and "IsViewable" in run("xwininfo", "-id", i)
bad = 0
def expect(label, focus=None, shown=None):
    global bad; f, v = focused(), visible()
    ok = (focus is None or focus in f) and (shown is None or shown == v); bad += not ok
    say("  ok  " if ok else "  WRONG", label, f"focus={f!r} visible={v}")
OVERLAY, GAMEWIN = "Text Chat", "Fallout76"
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
env = dict(os.environ, TCO_MOCK_ACCESS_CODE="trial-access-code", TCO_MOCK_TOKEN_KEY=KEY, TCO_MOCK_BOT_INTERVAL_S="5" if os.environ.get("TRIAL_PART") == "scroll" else "0", TCO_MOCK_SIMULATE_PEERS="true",
           TCO_MOCK_TLS_CERT=str(ROOT / "tests/relay/tls/localhost.pem"), TCO_MOCK_TLS_KEY=str(ROOT / "tests/relay/tls/localhost.key"))
relay_exe = next(p for p in (ROOT / "tests/relay/target/debug").glob("*relay*") if p.is_file() and os.access(p, os.X_OK) and p.suffix == "")
relay = subprocess.Popen([relay_exe], env=env, stdout=open(OUT / "relay.log", "w"), stderr=subprocess.STDOUT); time.sleep(1)
token_file = GAME / "Data/modsdata/textchat-dev.json"; token_file.parent.mkdir(parents=True, exist_ok=True); (GAME / "Fallout76.exe").write_text("")
number, token, expiry = mint("TrialDweller", 200)
token_file.write_text(json.dumps({"tokens": {str(number): {"token": token, "expiresAt": expiry, "note": "kept"}, "7": {"token": "other", "expiresAt": 5}}, "other": [1, 2]}))
PROFILE.mkdir(parents=True, exist_ok=True)
(PROFILE / "settings.json").write_text(json.dumps({"schemaVersion": 1, "setup": {"gameDirectory": str(GAME), "activeAccount": {"source": "mod", "id": str(number)}, "onboarded": True, "signedOut": False}, **({"window": {"fadeWhenIdle": True, "autoHideMode": "subtabs", "idleCollapseSeconds": 5}, "appearance": {"themeId": "vault-tec-green", "fontId": "mono"}} if os.environ.get("TRIAL_PART") == "collapse" else {})}))
exe = ROOT / "src-tauri/target/debug/text-chat-overlay"
overlay = subprocess.Popen([exe], stderr=open(OUT / "stderr.log", "w")); wait_log("page ready"); time.sleep(1)
state("started without a game"); shot("no-game")
game = subprocess.Popen([sys.executable, str(ROOT / "trial/game_linux.py"), str(GAME / "Fallout76.exe"), str(OUT / "game.log")]); time.sleep(10)
state("game started"); shot("game-started"); game_log("start")
inp = Input(); time.sleep(1)
key("w"); game_log("w"); expect("game keeps the focus", GAMEWIN, True)
def corner(): L, T, R, B = rect(overlay_window()); return L, T, R, B
def moved(label, before, change):
    global bad; after = corner(); got = tuple(a - b for a, b in zip(after, before)); ok = all(abs(g - c) <= 6 for g, c in zip(got, change)); bad += not ok
    say("  ok  " if ok else "  WRONG", label, f"changed by {got}, wanted {change}")
def rounds(where):
    say("## composer rounds,", where)
    for hold in (0.012, 0.1, 0.1, 0.3, 0.1, 0.6, 0.1): key("Insert", hold=hold); expect(f"Insert {hold}", OVERLAY, True); key("Escape"); expect("Escape", GAMEWIN, True)
    say("## toggle rounds from the game,", where)
    for hold in (0.012, 0.1, 0.1, 0.3): key("Delete", hold=hold); expect(f"Delete hides {hold}", GAMEWIN, False); key("Delete", hold=hold); expect(f"Delete shows {hold}", GAMEWIN, True)
    say("## settings rounds,", where)
    for _ in range(2):
        key("Home", 1.5); expect("Home", OVERLAY, True); key("Escape", 1.5); expect("Escape closes settings", None, True)
        key("Insert"); expect("Insert", OVERLAY, True); key("Escape"); expect("Escape", GAMEWIN, True)
    say("## toggle from the focused overlay,", where)
    for _ in range(3):
        key("Home", 1.5); key("Escape", 1.5); expect("settings closed", None, True)
        key("Delete"); expect("Delete hides", GAMEWIN, False); key("Delete"); expect("Delete shows", GAMEWIN, True)
if os.environ.get("TRIAL_PART") == "resize":
    key("Insert")
    def attempt(name, at, by):
        L, T, R, B = corner(); x = {"l": L, "r": R}[at[0]] + at[1]; y = {"t": T, "b": B, "m": (T + B) // 2}[at[2]] + at[3]
        say("## resize", name); drag((x, y), (x + by[0], y + by[1])); after = corner()
        want = (by[0] if at[0] == "l" else 0, by[1] if at[2] == "t" else 0, by[0] if at[0] == "r" else 0, by[1] if at[2] == "b" else 0)
        moved(name, (L, T, R, B), want)
    attempt("the corner", ("r", -2, "b", -2), (60, 40)); attempt("the left handle", ("l", 5, "m", 0), (-30, 0)); attempt("the left border", ("l", 1, "m", 0), (-20, 0))
    L, T, R, B = corner(); y = (T + B) // 2; say("## resize below the minimum"); drag((L + 5, y), (L + 405, y)); moved("the minimum width holds the right edge", (L, T, R, B), (R - L - 320, 0, 0, 0))
    L, T, R, B = corner(); x = (L + R) // 2; say("## quick resize"); move(x, T + 2); inp.button(True); time.sleep(0.15); inp.motion(x, T + 22); time.sleep(0.02); inp.motion(x, T + 42); time.sleep(0.01); inp.button(False); time.sleep(1); moved("a quick resize at the top", (L, T, R, B), (0, 40, 0, 0))
    shot("resized"); say("WRONG count:", bad); overlay.terminate(); time.sleep(2); game.kill(); relay.kill(); sys.exit()
def height(label, low, high):
    global bad; L, T, R, B = corner(); ok = low <= B - T <= high; bad += not ok; say("  ok  " if ok else "  WRONG", label, "height", B - T, "at", (L, T), "width", R - L)
if os.environ.get("TRIAL_PART") == "collapse":
    move(1200, 760); L, T, R, B = corner(); near = (494, 506); panel = (714, 726); strip = (24, 60)
    for turn in (1, 2):
        time.sleep(9); height(f"idle {turn} collapses", *strip); shot("collapsed"); game_log("idle")
        move(L + 200, T + 12, 1.5); height("the game keeps the pointer over the strip", *strip)
        key("Insert", 1.5); height("Insert expands", *near); expect("Insert", OVERLAY, True); time.sleep(8); height("the composer keeps it open", *near)
        key("Escape"); expect("Escape", GAMEWIN, True); time.sleep(9); height("idle collapses after Escape", *strip)
        key("Home", 2); height("Home expands", *panel); shot("settings"); time.sleep(8); height("settings keep it open", *panel); key("Escape", 1.5); key("Insert"); key("Escape")
    time.sleep(9); height("collapsed before a drag", *strip); before = corner(); drag((L + 330, T + 12), (L + 430, T + 72)); move(1200, 760); time.sleep(1); now = corner(); say("drag of the strip:", before, "->", now); height("the game gets a drag over the strip", *strip); key("Insert", 1.5); L, T, R, B = corner(); drag((L + 330, T + 12), (L + 430, T + 72)); moved("a drag after Insert", (L, T, R, B), (100, 60, 100, 60))
    say("WRONG count:", bad); overlay.terminate(); time.sleep(2); say("saved window:", json.dumps(json.loads((PROFILE / "settings.json").read_text()).get("window"))); game.kill(); relay.kill(); sys.exit()
if os.environ.get("TRIAL_PART") == "maximize":
    def size(label, want):
        global bad; L, T, R, B = corner(); ok = abs(R - L - want[0]) <= 6 and abs(B - T - want[1]) <= 6; bad += not ok; say("  ok  " if ok else "  WRONG", label, (L, T, R, B), "wanted size", want)
    key("Insert"); L, T, R, B = corner(); normal = (R - L, B - T); screen = tuple(map(int, run("xdotool", "getdisplaygeometry").split()))
    move(L + 330, T + 12)
    for _ in range(2): inp.button(True); time.sleep(0.05); inp.button(False); time.sleep(0.12)
    time.sleep(2); size("a double click maximizes", screen); shot("maximized"); key("Home", 2); state("settings on the maximized window"); shot("maximized-settings"); key("Escape", 2); state("settings closed on the maximized window")
    key("Insert", 1.5); L, T, R, B = corner(); drag((L + 330, T + 12), (L + 430, T + 112)); size("a drag restores the size", normal); shot("dragged-from-maximized"); key("Escape"); expect("Escape", GAMEWIN, True)
    say("WRONG count:", bad); overlay.terminate(); time.sleep(2); say("saved window:", json.dumps(json.loads((PROFILE / "settings.json").read_text()).get("window"))); game.kill(); relay.kill(); sys.exit()
if os.environ.get("TRIAL_PART") == "remap":
    def burst(times, gap):
        for _ in range(times): inp.key("Delete", True); time.sleep(0.012); inp.key("Delete", False); time.sleep(gap)
        time.sleep(1.2)
    for turn in range(3):
        for gap in (0.004, 0.02, 0.05, 0.1, 0.3):
            burst(2, gap); expect(f"two presses, gap {gap}, the overlay ignores a repeat within 250 ms", GAMEWIN, gap > 0.25); key("Insert"); expect("Insert", OVERLAY, True); key("Escape"); expect("Escape", GAMEWIN, True)
            burst(3, gap); expect(f"hide, show, hide, gap {gap}", GAMEWIN, False); key("Insert"); expect("Insert shows and focuses", OVERLAY, True); key("Escape"); expect("Escape", GAMEWIN, True)
    for gap in (0.004, 0.05, 0.2):
        inp.key("Delete", True); time.sleep(0.012); inp.key("Delete", False); time.sleep(gap); key("Insert", 1.5); expect(f"Insert {gap} after hiding", OVERLAY, True); key("Escape"); expect("Escape", GAMEWIN, True)
    say("WRONG count:", bad); overlay.terminate(); time.sleep(2); game.kill(); relay.kill(); sys.exit()
if os.environ.get("TRIAL_PART") == "scroll":
    from PIL import Image, ImageChops
    def feed():
        global count
        shot("feed"); L, T, R, B = corner(); return Image.open(OUT / f"{count:02d}-feed.png").crop((L + 8, T + 130, R - 24, B - 110))
    def compare(label, a, b, same):
        global bad; box = ImageChops.difference(a, b).getbbox(); ok = (box is None) == same; bad += not ok; say("  ok  " if ok else "  WRONG", label, "changed area", box, "of", a.size)
    key("Insert"); type_text("/mock flood 100"); key("Return", 2); key("Insert", 1.5); L, T, R, B = corner(); bottom = feed()
    notch = lambda step: (inp.fake.axis(0, step), inp.display.roundtrip(), time.sleep(1.5))
    move((L + R) // 2, (T + B) // 2); last = bottom
    for turn in (1, 2, 3): notch(-15.0); now = feed(); compare(f"single notch {turn} up", last, now, False); last = now
    time.sleep(12); compare("the place stays after single notches", last, feed(), True)
    [notch(15.0) for _ in range(6)]; last = feed(); time.sleep(12); compare("single notches down follow again", last, feed(), False)
    [(inp.fake.axis(0, -30.0), inp.display.roundtrip(), time.sleep(0.05)) for _ in range(10)]; time.sleep(5); up = feed(); compare("the wheel scrolls up", bottom, up, False); time.sleep(12); compare("rows stay while messages arrive", up, feed(), True)
    [(inp.fake.axis(0, 60.0), inp.display.roundtrip(), time.sleep(0.03)) for _ in range(60)]; time.sleep(1.5); low = feed(); compare("the wheel returns to the end", up, low, False); time.sleep(12); compare("the end follows new messages", low, feed(), False)
    for inset in (3, 6, 10):
        before = feed(); drag((R - inset, B - 125), (R - inset, (T + B) // 2)); now = feed(); say("scrollbar at", inset, "changed area", ImageChops.difference(before, now).getbbox()); time.sleep(12); say("    after new messages", ImageChops.difference(now, feed()).getbbox()); key("Escape"); key("Insert", 1.5)
    say("WRONG count:", bad); overlay.terminate(); time.sleep(2); game.kill(); relay.kill(); sys.exit()
rounds("pointer in the corner")
L, T, R, B = corner(); move((L + R) // 2, (T + B) // 2); rounds("pointer over the overlay")
key("Insert"); type_text("hello from linux"); shot("typed"); key("Return", 2); expect("Enter", GAMEWIN, True); shot("sent"); game_log("everything so far")
key("w"); game_log("w after sending")
key("Home", 1.5); expect("Home opens Settings", OVERLAY, True); shot("settings"); key("Home", 1.5); expect("Home closes Settings", None, True); shot("settings-closed")
key("Insert"); type_text("/mock whisper hello there"); key("Return", 2); key("Insert"); type_text("/mock flood 6"); key("Return", 2); shot("rows"); key("Escape")
W, H = map(int, run("xdotool", "getdisplaygeometry").split()); out = (W - 200, H - 200)
click(*out); game_log("click in the game"); click((L + R) // 2, (T + B) // 2); game_log("click on the overlay")
say("## drag"); key("Insert"); L, T, R, B = corner(); drag((L + 330, T + 12), (L + 430, T + 72)); moved("drag", (L, T, R, B), (100, 60, 100, 60)); state("dragged"); shot("dragged")
say("## resize"); L, T, R, B = corner(); drag((R - 2, B - 2), (R + 60, B + 40)); moved("resize at the corner", (L, T, R, B), (0, 0, 62, 42)); state("resized"); shot("resized")
L, T, R, B = corner(); drag((L + 1, (T + B) // 2), (L - 49, (T + B) // 2)); moved("resize at the left", (L, T, R, B), (-50, 0, 0, 0)); state("resized at the left"); shot("resized-left")
key("Escape"); expect("Escape after resize", GAMEWIN, True)
other = subprocess.Popen([sys.executable, "-c", "import tkinter as t; r=t.Tk(className='other'); r.title('Other'); r.geometry('500x400+600+300'); r.mainloop()"]); time.sleep(3)
run("xdotool", "search", "--name", "^Other$", "windowactivate"); time.sleep(3); expect("another app in front", "Other", False); other.kill(); time.sleep(0.6)
say("## page crash")
def ready(count, limit):
    end = time.time() + limit
    while time.time() < end and LOG.read_text().count("page ready") < count: time.sleep(0.1)
    return LOG.read_text().count("page ready")
def crash(label, limit):
    global bad; before = ready(0, 0); start = time.time(); pid = run("pgrep", "-P", str(overlay.pid), "-f", "WebKitWebProces[s]"); subprocess.run(["kill", "-9", *pid.split()]); got = ready(before + 1, limit); ok = got == before + 1; bad += not ok
    say("  ok  " if ok else "  WRONG", label, "pid", pid, "page ready", before, "->", got, f"after {time.time() - start:.1f}s")
crash("the page returns after a crash", 15); crash("the page returns after a second crash", 20); shot("after-crash")
say("## back in the game"); key("Insert", 1.0); expect("Insert right after the return", OVERLAY, True); key("Escape"); expect("Escape", GAMEWIN, True)
subprocess.run([exe], timeout=20); time.sleep(2); expect("second launch", OVERLAY, True); say("WRONG count:", bad)
data = json.loads(token_file.read_text()); mine = data["tokens"][str(number)]
say("renewal saved:", mine["token"] != token, "note kept:", mine.get("note") == "kept", "others kept:", data["tokens"]["7"] == {"token": "other", "expiresAt": 5} and data["other"] == [1, 2], "files:", sorted(p.name for p in token_file.parent.iterdir()))
say(run("ps", "-o", "rss=,comm=", "--ppid", str(overlay.pid)), run("ps", "-o", "rss=,comm=", "-p", str(overlay.pid)))
game.kill(); time.sleep(11); state("game closed"); shot("game-closed")
overlay.terminate(); time.sleep(2); say("exit code", overlay.poll()); say("saved window:", json.dumps(json.loads((PROFILE / "settings.json").read_text()).get("window")))
relay.kill(); text = LOG.read_text() if LOG.exists() else ""; (OUT / "main.log").write_text(text); say(text)
