"""Approved Windows actions."""
import subprocess

ACTIONS = {
    "open_calculator": ("Calculator", "calc.exe"),
    "open_notepad": ("Notepad", "notepad.exe"),
}


def execute(action):
    label, executable = ACTIONS[action]
    subprocess.Popen([executable])
    return f"Opened {label}."
