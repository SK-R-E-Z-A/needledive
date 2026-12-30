"""NeedleDive Windows desktop interface."""
import math
import queue
import threading
import tkinter as tk
from tkinter import ttk, messagebox, filedialog
from . import actions, audio, cactus_adapter, models


class App:
    def __init__(self, root):
        self.root = root
        self.settings = models.load()
        self.mic = audio.Microphone()
        self.events = queue.Queue()
        self.state = "idle"
        self.hold_timer = None
        self.held = False
        self.canceling = False
        self.origin = None
        self.angle = 0
        self.updates = {}
        self.busy_downloads = set()
        self.root.title("NeedleDive")
        from pathlib import Path
        assets = Path(__file__).parent / "assets"
        self.root.iconbitmap(str(assets / "NeedleDive.ico"))
        self.logo = tk.PhotoImage(file=str(assets / "logo.png"))
        self.root.geometry("760x650")
        self.root.minsize(480, 450)
        self.root.protocol("WM_DELETE_WINDOW", self.close)
        self.build()
        self.animate()
        self.poll()
        self.check_updates()

    def build(self):
        r = self.root
        r.configure(bg="#090909")
        header = tk.Frame(r, bg="#090909")
        header.pack(fill="x", padx=24, pady=18)
        tk.Label(header, image=self.logo, bg="#090909").pack(side="left", padx=(0, 10))
        tk.Label(header, text="NeedleDive", font=("Segoe UI", 19, "bold"),
                 fg="#ffffff", bg="#090909").pack(side="left")
        tk.Button(header, text="Settings", command=self.settings_window).pack(side="right")
        self.history = tk.Button(header, text="History", command=self.show_history)
        self.history.pack(side="right", padx=8)
        self.transcript = tk.Label(r, text="", wraplength=620, fg="white", bg="#090909",
                                   font=("Segoe UI", 15))
        self.transcript.pack(fill="x", padx=24, pady=(24, 4))
        self.orb = tk.Canvas(r, height=180, bg="#090909", highlightthickness=0)
        self.orb.pack(fill="x")
        self.orb.bind("<ButtonPress-1>", self.press)
        self.orb.bind("<ButtonRelease-1>", self.release)
        self.orb.bind("<B1-Motion>", self.motion)
        self.status = tk.Label(r, text="Click or hold the orb to speak", fg="#ff5261",
                               bg="#090909", font=("Segoe UI", 12))
        self.status.pack(pady=8)
        self.result = tk.Label(r, text="", wraplength=620, fg="#eeeeee", bg="#090909")
        self.result.pack(fill="x", padx=24, pady=10)
        tk.Label(r, text="Or type a command", bg="#090909", fg="#aaaaaa").pack(pady=(16, 4))
        row = tk.Frame(r, bg="#090909")
        row.pack(fill="x", padx=32)
        self.entry = tk.Entry(row, font=("Segoe UI", 12))
        self.entry.pack(side="left", fill="x", expand=True)
        self.entry.bind("<Return>", lambda e: self.typed())
        tk.Button(row, text="Interpret", command=self.typed).pack(side="right", padx=(8, 0))
        tk.Label(r, text="Try: open Calculator or open Notepad", fg="#aaaaaa",
                 bg="#090909").pack(pady=8)
        self.orb.configure(takefocus=True)
        self.orb.bind("<space>", lambda e: self.toggle())
        self.orb.bind("<Return>", lambda e: self.toggle())

    def animate(self):
        c = self.orb
        c.delete("wire")
        cx, cy = c.winfo_width() / 2, 90
        self.angle += 0.10 if self.state in ("listening", "processing") else 0.018
        radius = 58 if self.state != "processing" else 48
        def project(lat, lon):
            x = math.cos(lat) * math.cos(lon + self.angle)
            y = math.sin(lat)
            z = math.cos(lat) * math.sin(lon + self.angle)
            tilt = 0.28
            return (cx + radius * x, cy + radius * (y * math.cos(tilt) - z * math.sin(tilt)))
        for i in range(1, 8):
            lat = -math.pi/2 + math.pi*i/8
            for j in range(16):
                lon = 2*math.pi*j/16
                a, b = project(lat, lon), project(lat, lon + 2*math.pi/16)
                c.create_line(*a, *b, fill="#f52339", width=1.4, tags="wire")
                b = project(lat + math.pi/8, lon + math.pi/16)
                c.create_line(*a, *b, fill="#a90018", width=1, tags="wire")
        self.root.after(33, self.animate)

    def press(self, event):
        self.origin = (event.x, event.y)
        self.held = False
        self.canceling = False
        if self.state == "idle":
            self.hold_timer = self.root.after(250, self.begin_hold)

    def begin_hold(self):
        self.hold_timer = None
        self.held = True
        self.start_listening()
        if self.state == "listening":
            self.status.config(text="Release to send · slide away to cancel")

    def motion(self, event):
        if self.held and self.origin and self.state == "listening":
            self.canceling = math.hypot(event.x-self.origin[0], event.y-self.origin[1]) > 90
            self.status.config(text="Release to cancel" if self.canceling else "Release to send")

    def release(self, event):
        if self.hold_timer:
            self.root.after_cancel(self.hold_timer)
            self.hold_timer = None
        if self.held:
            if self.state == "listening":
                self.stop_listening(self.canceling)
        else:
            self.toggle()
        self.held = False

    def toggle(self):
        if self.state == "idle":
            self.start_listening()
        elif self.state == "listening":
            self.stop_listening(False)

    def ready(self, roles):
        if all(models.selected(self.settings, role) for role in roles):
            return True
        messagebox.showinfo("Models needed", "Download or select the required models in Settings first.")
        self.settings_window()
        return False

    def start_listening(self):
        if self.state != "idle" or not self.ready(("speech", "command")):
            return
        try:
            self.mic.start()
        except Exception as exc:
            self.mic.cancel()
            self.result.config(text=f"Microphone unavailable: {exc}")
            return
        self.state = "listening"
        self.transcript.config(text="")
        self.result.config(text="")
        self.status.config(text="Listening · click to stop")
        self.root.after(30000, self.limit_recording)

    def limit_recording(self):
        if self.state == "listening" and self.mic.samples >= 16000 * 29:
            self.stop_listening(False)

    def stop_listening(self, cancel):
        samples = self.mic.stop()
        self.state = "idle"
        if cancel:
            self.status.config(text="Capture canceled")
            return
        if len(samples) == 0:
            self.status.config(text="No audio captured. Try again.")
            return
        self.state = "processing"
        self.status.config(text="Transcribing and interpreting…")
        speech = models.selected(self.settings, "speech")
        command = models.selected(self.settings, "command")
        def work():
            text = cactus_adapter.transcribe(samples, speech)
            self.events.put(("transcript", text))
            return text, cactus_adapter.propose(text, command) if text else None
        self.worker(work, "proposal")

    def typed(self):
        text = self.entry.get().strip()
        if not text or self.state != "idle" or not self.ready(("command",)):
            return
        self.state = "processing"
        self.transcript.config(text=text)
        self.status.config(text="Interpreting…")
        command = models.selected(self.settings, "command")
        self.worker(lambda: (text, cactus_adapter.propose(text, command)), "proposal")

    def worker(self, fn, kind):
        def run():
            try:
                self.events.put((kind, fn()))
            except Exception as exc:
                self.events.put(("error", str(exc)))
        threading.Thread(target=run, daemon=True).start()

    def poll(self):
        try:
            while True:
                kind, value = self.events.get_nowait()
                if kind == "transcript":
                    self.transcript.config(text=value)
                elif kind == "proposal":
                    self.state = "idle"
                    text, action = value
                    self.transcript.config(text=text)
                    self.status.config(text="Click or hold the orb to speak")
                    self.settings["last_command"] = text
                    models.save(self.settings)
                    self.history.config(text="History")
                    if action:
                        label = actions.ACTIONS[action][0]
                        if messagebox.askyesno("Confirm action", f"Open {label}?"):
                            try:
                                self.result.config(text=actions.execute(action))
                            except OSError as exc:
                                self.result.config(text=f"Action failed: {exc}")
                        else:
                            self.result.config(text="Action canceled.")
                    else:
                        self.result.config(text="No supported action identified.")
                elif kind == "error":
                    self.state = "idle"
                    self.status.config(text="Click or hold the orb to speak")
                    self.result.config(text=f"Could not complete request: {value}")
                elif kind == "updates":
                    self.updates = value
                    available = [role for role, rev in value.items()
                                 if self.settings.get("revisions", {}).get(role) != rev
                                 and (models.ROOT / "models" / models.DEFAULTS[role][1]).is_file()]
                    if available and self.state == "idle":
                        self.result.config(text="Recommended model updates available in Settings.")
                elif kind == "progress":
                    role, count, total = value
                    self.result.config(text=f"Downloading {role}: {count // 1024} KB" +
                                       (f" / {total // 1024} KB" if total else ""))
                elif kind == "downloaded":
                    role, revision = value
                    self.busy_downloads.discard(role)
                    self.settings.setdefault("revisions", {})[role] = revision
                    models.save(self.settings)
                    self.result.config(text=f"{role.title()} model downloaded.")
                elif kind == "download_error":
                    role, error = value
                    self.busy_downloads.discard(role)
                    self.result.config(text=f"Download failed: {error}")
        except queue.Empty:
            pass
        self.root.after(80, self.poll)

    def check_updates(self):
        def run():
            found = {}
            for role in models.DEFAULTS:
                try:
                    found[role] = models.revision(role)
                except Exception:
                    pass
            self.events.put(("updates", found))
        threading.Thread(target=run, daemon=True).start()

    def download(self, role):
        if role in self.busy_downloads:
            return
        if not messagebox.askyesno("Download model", f"Download the recommended {role} model from Hugging Face?"):
            return
        self.busy_downloads.add(role)
        def run():
            try:
                rev = models.revision(role)
                models.download(role, rev, lambda n, t: self.events.put(("progress", (role, n, t))))
                self.events.put(("downloaded", (role, rev)))
            except Exception as exc:
                self.events.put(("download_error", (role, str(exc))))
        threading.Thread(target=run, daemon=True).start()

    def settings_window(self):
        win = tk.Toplevel(self.root)
        win.title("NeedleDive settings")
        win.transient(self.root)
        for role, title in (("speech", "Speech · Whistle"), ("command", "Commands · Needle")):
            box = ttk.LabelFrame(win, text=title, padding=12)
            box.pack(fill="x", padx=16, pady=10)
            path = models.selected(self.settings, role)
            ttk.Label(box, text=path or "No model installed", wraplength=400).pack(anchor="w")
            latest = self.updates.get(role)
            current = self.settings.get("revisions", {}).get(role)
            if latest and latest != current:
                ttk.Label(box, text="Recommended download or update available").pack(anchor="w")
            ttk.Button(box, text="Download recommended", command=lambda x=role: self.download(x)).pack(side="left", pady=8)
            ttk.Button(box, text="Choose local .cact", command=lambda x=role: self.choose(x)).pack(side="left", padx=6)
            ttk.Button(box, text="Use recommended", command=lambda x=role: self.use_default(x)).pack(side="left")

    def choose(self, role):
        path = filedialog.askopenfilename(filetypes=[("Cactus model", "*.cact")])
        if path:
            self.settings[role] = path
            models.save(self.settings)

    def use_default(self, role):
        self.settings.pop(role, None)
        models.save(self.settings)

    def show_history(self):
        messagebox.showinfo("Recent command", self.settings.get("last_command") or "No commands yet.")

    def close(self):
        self.mic.cancel()
        self.root.destroy()


def main():
    root = tk.Tk()
    App(root)
    root.mainloop()
