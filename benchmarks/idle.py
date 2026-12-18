"""Measure resident memory for freshly started, hidden launchers."""
from pathlib import Path
import statistics
import subprocess
import time
root = Path(__file__).resolve().parents[1]
for name in ["Swift", "Rust", "AppKit"]:
    path = root / "build" / ("Wisp.app/Contents/MacOS/Wisp" if name == "AppKit" else f"Wisp {name}.app/Contents/MacOS/Wisp{name}")
    with subprocess.Popen([path]) as app:
        try:
            time.sleep(3)
            samples = []
            for _ in range(5):
                if app.poll() is not None:
                    raise RuntimeError(f"{name} exited with {app.returncode}")
                samples.append(int(subprocess.check_output(["ps", "-p", str(app.pid), "-o", "rss="])))
                time.sleep(0.5)
            print(name, "median resident MiB", round(statistics.median(samples)/1024, 1))
        finally:
            app.terminate()
