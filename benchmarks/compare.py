"""Measure physical footprint and time to initial app scan, using only child processes."""
import ctypes
from pathlib import Path
import select
import statistics
import subprocess
import time

root = Path(__file__).resolve().parents[1]
lib = ctypes.CDLL(None)
names = ["Swift", "Rust", "AppKit"]

def footprint(pid):
    # Darwin rusage_info_v2 begins with a 16-byte UUID followed by eight
    # uint64 fields through ri_phys_footprint. Reserve space for trailing fields.
    buf = (ctypes.c_uint64 * 64)()
    if lib.proc_pid_rusage(pid, 2, ctypes.byref(buf)) != 0:
        raise RuntimeError(f"Unable to sample {pid}")
    return buf[9] / 2**20

def measure(name):
    exe = root / "build" / ("Wisp.app/Contents/MacOS/Wisp" if name == "AppKit" else f"Wisp {name}.app/Contents/MacOS/Wisp{name}")
    start = time.monotonic()
    with subprocess.Popen([exe,"--profile"], stderr=subprocess.PIPE, bufsize=0) as app:
        try:
            def marker(tag):
                while select.select([app.stderr],[],[],8)[0]:
                    line = app.stderr.readline()
                    if not line:
                        raise RuntimeError(f"{name} exited before {tag}")
                    if line.strip() == tag:
                        return time.monotonic()
                    print(line.decode().strip())
                raise TimeoutError(tag)
            ready = marker(b"WISP READY")
            time.sleep(.65)
            cold = footprint(app.pid)
            marker(b"WISP HIDDEN")
            time.sleep(.6)
            warm = footprint(app.pid)
            return (round((ready-start)*1000,1),round(cold,2),round(warm,2))
        finally:
            app.terminate()
            try:
                app.wait(3)
            except subprocess.TimeoutExpired:
                app.kill()

samples = {name:[] for name in names}
print("variant / ms to initial scan / MiB before opening / MiB after hiding")
for i in range(len(names)):
    for name in names[i:]+names[:i]:
        result = measure(name)
        samples[name].append(result)
        print(name,*result,flush=True)
for name,rows in samples.items():
    print("median",name,*map(statistics.median,zip(*rows)))
