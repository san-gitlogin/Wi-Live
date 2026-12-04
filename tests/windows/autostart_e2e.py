"""Starting at login on Windows, with the real app (D-13). Run in the Windows VM's
logged-on session (vm.sh desktop), as the app runs for a person:

    python autostart_e2e.py C:\\path\\to\\wilive.exe

Every rule, against the real registry: written through the API only when it must
change, Task Manager's "disabled" respected, an entry removed outside Wi-Live left
removed, an entry for a moved copy repointed, "off" removing exactly what "on" wrote.
Any Wi-Live entry already there is put back afterwards. The reboot test is separate
(tests/windows/README, "autostart_reboot").
"""
import json
import os
import pathlib
import shutil
import subprocess
import sys
import tempfile
import time
import winreg

EXE = pathlib.Path(sys.argv[1]).resolve()
RUN = r"Software\Microsoft\Windows\CurrentVersion\Run"
APPROVED = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run"
NAME = "Wi-Live"
results = []


def get(sub):
    try:
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, sub) as k:
            return winreg.QueryValueEx(k, NAME)
    except FileNotFoundError:
        return None


def put(sub, value, kind):
    with winreg.CreateKey(winreg.HKEY_CURRENT_USER, sub) as k:
        winreg.SetValueEx(k, NAME, 0, kind, value)


def delete(sub):
    try:
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, sub, 0, winreg.KEY_SET_VALUE) as k:
            winreg.DeleteValue(k, NAME)
    except FileNotFoundError:
        pass


def stamp():
    """The Run key's last-write time: unchanged means nothing was written."""
    with winreg.OpenKey(winreg.HKEY_CURRENT_USER, RUN) as k:
        return winreg.QueryInfoKey(k)[2]


def cli(exe, arg):
    r = subprocess.run([str(exe), "--autostart", arg], capture_output=True, text=True, timeout=30)
    return r.stdout.strip()


def launch(exe, home, env_extra=None):
    """The app as a person starts it, in its own folder; stopped once it listens."""
    env = dict(os.environ, WILIVE_HOME=str(home), **(env_extra or {}))
    p = subprocess.Popen([str(exe)], env=env)
    log = pathlib.Path(home) / "wilive.log"
    end = time.time() + 40
    while time.time() < end and not (log.exists() and "listening on port" in log.read_text(errors="replace")):
        time.sleep(0.25)
    time.sleep(2)
    p.kill()
    p.wait()
    s = pathlib.Path(home) / "settings.json"
    return json.loads(s.read_text()) if s.exists() else {}


def check(name, ok, detail=""):
    results.append((name, bool(ok)))
    print(("ok   " if ok else "FAIL ") + name + (f"  [{detail}]" if detail and not ok else ""), flush=True)


def want(exe):
    return f'"{exe}"'


saved = (get(RUN), get(APPROVED))
work = pathlib.Path(tempfile.mkdtemp(prefix="wilive-autostart-"))
try:
    delete(RUN)
    delete(APPROVED)

    check("status with nothing written is Off", cli(EXE, "status") == "Off")
    check("on -> On", cli(EXE, "on") == "On")
    v = get(RUN)
    check("the Run value is this program, quoted, as REG_SZ", v == (want(EXE), winreg.REG_SZ), str(v))
    t = stamp()
    time.sleep(1.1)
    check("on again writes nothing", cli(EXE, "on") == "On" and stamp() == t)
    check("off -> Off and the value is gone", cli(EXE, "off") == "Off" and get(RUN) is None)
    check("off again is harmless", cli(EXE, "off") == "Off")

    h = work / "home1"
    s = launch(EXE, h)
    check("first launch turns it on and records it", get(RUN) == (want(EXE), winreg.REG_SZ)
          and s.get("start_at_login") is True and s.get("autostart_written") is True, json.dumps(s))
    t = stamp()
    time.sleep(1.1)
    s = launch(EXE, h)
    check("an ordinary launch writes nothing", stamp() == t and s.get("start_at_login") is True)

    put(APPROVED, bytes([3] + [0] * 11), winreg.REG_BINARY)  # what Task Manager's Disable writes
    check("disabled in Task Manager reads UserOff", cli(EXE, "status") == "UserOff")
    t = stamp()
    time.sleep(1.1)
    s = launch(EXE, h)
    check("a launch respects Task Manager's off (no write, switch off)", stamp() == t
          and get(APPROVED) is not None and s.get("start_at_login") is False, json.dumps(s))
    s = launch(EXE, h)
    check("and keeps respecting it", s.get("start_at_login") is False and get(APPROVED)[0][0] == 3)
    check("turning it on in Wi-Live clears Task Manager's off", cli(EXE, "on") == "On" and get(APPROVED) is None)

    h2 = work / "home2"
    launch(EXE, h2)
    delete(RUN)  # removed outside Wi-Live (an autoruns tool, or by hand)
    s = launch(EXE, h2)
    check("an entry removed outside Wi-Live stays removed", get(RUN) is None and s.get("start_at_login") is False, json.dumps(s))
    s = launch(EXE, h2)
    check("and stays removed on later launches", get(RUN) is None)

    put(RUN, r'"C:\an old place\wilive.exe"', winreg.REG_SZ)  # a moved or reinstalled copy
    check("an entry for another copy reads Stale", cli(EXE, "status") == "Stale")
    h3 = work / "home3"
    launch(EXE, h3)
    check("a launch repoints a stale entry to this copy", get(RUN) == (want(EXE), winreg.REG_SZ))

    s3 = json.loads((h3 / "settings.json").read_text())
    s3["start_at_login"] = False
    (h3 / "settings.json").write_text(json.dumps(s3))
    s = launch(EXE, h3)
    check("switched off in Wi-Live: a launch removes exactly its value", get(RUN) is None and s.get("start_at_login") is False)

    t0 = (get(RUN), get(APPROVED))
    launch(EXE, work / "home4", {"WILIVE_NO_AUTOSTART": "1"})
    check("WILIVE_NO_AUTOSTART touches nothing", (get(RUN), get(APPROVED)) == t0)

    spaced = work / "a folder with spaces" / "wi live.exe"
    spaced.parent.mkdir(parents=True)
    shutil.copy2(EXE, spaced)
    check("a path with spaces: on -> On", cli(spaced, "on") == "On")
    check("and the value quotes it", get(RUN) == (want(spaced), winreg.REG_SZ), str(get(RUN)))
    check("the original copy sees it as Stale (not its own)", cli(EXE, "status") == "Stale")
    cli(spaced, "off")

    old = r'"' + str(EXE) + r'"'
    put(RUN, old, winreg.REG_SZ)  # exactly what Wi-Live 0.2 wrote with reg.exe
    t = stamp()
    time.sleep(1.1)
    s = launch(EXE, work / "home5")
    check("upgrading from 0.2: its entry is recognised, nothing rewritten", stamp() == t
          and get(RUN) == (old, winreg.REG_SZ) and s.get("autostart_written") is True, json.dumps(s))
finally:
    delete(RUN)
    delete(APPROVED)
    if saved[0]:
        put(RUN, saved[0][0], saved[0][1])
    if saved[1]:
        put(APPROVED, saved[1][0], saved[1][1])
    shutil.rmtree(work, ignore_errors=True)

bad = [n for n, ok in results if not ok]
print(f"\n{len(results) - len(bad)}/{len(results)} passed" + (f"; failed: {bad}" if bad else ""))
sys.exit(1 if bad else 0)
