"""Real upgrade on Windows: the released 0.2.1 writes its Run entry with reg.exe, then the
new build replaces it at the same path (as the updater does) and must write nothing."""
import json, os, pathlib, shutil, subprocess, sys, tempfile, time, winreg
OLD, NEW = pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2])
RUN = r"Software\Microsoft\Windows\CurrentVersion\Run"
d = pathlib.Path(os.environ["LOCALAPPDATA"]) / "Wi-Live Upgrade Test"; d.mkdir(exist_ok=True)
exe = d / "wilive.exe"; home = pathlib.Path(tempfile.mkdtemp())
def get():
    try:
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, RUN) as k: return winreg.QueryValueEx(k, "Wi-Live")[0]
    except FileNotFoundError: return None
def stamp():
    with winreg.OpenKey(winreg.HKEY_CURRENT_USER, RUN) as k: return winreg.QueryInfoKey(k)[2]
def run(seconds=12):
    p = subprocess.Popen([str(exe)], env=dict(os.environ, WILIVE_HOME=str(home)))
    log = home / "wilive.log"; end = time.time() + 40
    while time.time() < end and not (log.exists() and "listening on port" in log.read_text(errors="replace")): time.sleep(0.25)
    time.sleep(2); p.kill(); p.wait()
ok = True
def check(n, c, x=""):
    global ok; ok &= bool(c); print(("ok   " if c else "FAIL ") + n, x if not c else "", flush=True)
shutil.copy2(OLD, exe); run()
v = get(); check("0.2.1 wrote its entry (with reg.exe)", v == f'"{exe}"', v)
t = stamp(); time.sleep(1.1)
shutil.copy2(NEW, exe); run()
s = json.loads((home / "settings.json").read_text())
check("the new build recognises it: nothing rewritten", stamp() == t and get() == f'"{exe}"')
check("and records it as its own", s.get("autostart_written") is True and s.get("start_at_login") is True, json.dumps(s))
st = subprocess.run([str(exe), "--autostart", "status"], capture_output=True, text=True).stdout.strip()
check("status On", st == "On", st)
subprocess.run([str(exe), "--autostart", "off"]); check("off removes it", get() is None)
shutil.rmtree(d, ignore_errors=True); shutil.rmtree(home, ignore_errors=True)
print("ALL PASSED" if ok else "FAILED"); sys.exit(0 if ok else 1)
