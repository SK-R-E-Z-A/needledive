"""Windows model preferences and user-initiated downloads."""
import json
import os
from pathlib import Path
from urllib.request import urlopen
from urllib.parse import quote

ROOT = Path(os.environ.get("LOCALAPPDATA", Path.home())) / "NeedleDive" / "Windows"
DEFAULTS = {
    "speech": ("Cactus-Compute/whistle", "whistle.cact"),
    "command": ("Cactus-Compute/needle3", "needle3.cact"),
}


def load():
    try:
        return json.loads((ROOT / "settings.json").read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return {}


def save(settings):
    ROOT.mkdir(parents=True, exist_ok=True)
    (ROOT / "settings.json").write_text(json.dumps(settings, indent=2), encoding="utf-8")


def selected(settings, role):
    custom = settings.get(role)
    path = Path(custom) if custom else ROOT / "models" / DEFAULTS[role][1]
    return str(path) if path.is_file() else None


def revision(role):
    repo, _ = DEFAULTS[role]
    with urlopen("https://huggingface.co/api/models/" + repo, timeout=15) as response:
        return json.load(response)["sha"]


def download(role, commit, progress):
    repo, filename = DEFAULTS[role]
    folder = ROOT / "models"
    folder.mkdir(parents=True, exist_ok=True)
    destination = folder / filename
    partial = folder / (filename + ".part")
    url = f"https://huggingface.co/{repo}/resolve/{quote(commit, safe='')}/{filename}"
    try:
        with urlopen(url, timeout=60) as response, partial.open("wb") as output:
            total = int(response.headers.get("Content-Length", 0))
            count = 0
            while block := response.read(256 * 1024):
                output.write(block)
                count += len(block)
                progress(count, total)
            if not count or (total and count != total):
                raise OSError("The model download was incomplete.")
        partial.replace(destination)
    finally:
        partial.unlink(missing_ok=True)
    return str(destination)
