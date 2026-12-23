import sys, time, tkinter as tk
raw = open(sys.argv[2], "a", buffering=1)
class Log:
    def write(self, text):
        if text.strip(): raw.write(f"{time.time() % 1000:.3f} {text}\n")
log = Log()
root = tk.Tk(className="steam_app_1151340"); root.title("Fallout76")
root.attributes("-fullscreen", True); root.configure(bg="steelblue")
c = tk.Canvas(root, bg="steelblue", highlightthickness=0); c.pack(fill="both", expand=True)
for y in range(0, 1400, 90): c.create_text(0, y, anchor="nw", fill="white", font=("DejaVu Sans", 34), text="stand-in game stand-in game stand-in game")
root.bind("<Key>", lambda e: print("key", e.keysym, file=log))
root.bind("<Button>", lambda e: print("click", e.x_root, e.y_root, file=log))
root.bind("<FocusIn>", lambda e: e.widget is root and print("activated", file=log))
root.bind("<FocusOut>", lambda e: e.widget is root and print("deactivated", file=log))
root.mainloop()
