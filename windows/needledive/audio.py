"""Windows microphone capture."""
import threading


class Microphone:
    def __init__(self):
        self.stream = None
        self.frames = []
        self.lock = threading.Lock()
        self.samples = 0

    def start(self):
        import sounddevice as sd
        self.frames = []
        self.samples = 0

        def callback(data, frames, timing, status):
            with self.lock:
                if self.samples < 16000 * 30:
                    block = data[:min(frames, 16000 * 30 - self.samples)].copy()
                    self.frames.append(block)
                    self.samples += len(block)

        self.stream = sd.InputStream(samplerate=16000, channels=1, dtype="float32", callback=callback)
        self.stream.start()

    def stop(self):
        if self.stream:
            self.stream.stop()
            self.stream.close()
            self.stream = None
        with self.lock:
            frames, self.frames = self.frames, []
        if not frames:
            return []
        import numpy as np
        return np.concatenate(frames).reshape(-1)

    def cancel(self):
        self.stop()
