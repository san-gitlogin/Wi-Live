"""Starting at login on a real Mac (D-13): SMAppService with an app signed exactly as a
release is, and the launch rules (write only when needed, never fight the person).

Opt-in: WILIVE_AUTOSTART_E2E=1 python3 tests/run.py -k autostart_mac
It needs the release certificate (~/.wilive-release) and registers a real login item for
a separate test copy, "Wi-Live Test" (live.wilive.apptest), which it removes again. The
installed Wi-Live (live.wilive.app) is never touched: every test checks its LaunchAgent and
its LaunchAgent is exactly as it was.

What cannot be done here: logging out of this Mac to watch the login item start the app
(the session runs on it). SMAppService's own status and macOS's background task database
stand in for it; the real login is tested in the Windows VM.
"""
import hashlib
import json
import os
import pathlib
import shutil
import signal
import subprocess
import sys
import tempfile
import time

import pytest

ROOT = pathlib.Path(__file__).resolve().parents[2]
pytestmark = [
    pytest.mark.e2e,
    pytest.mark.skipif(sys.platform != "darwin", reason="macOS only"),
    pytest.mark.skipif(not os.environ.get("WILIVE_AUTOSTART_E2E"), reason="opt-in: WILIVE_AUTOSTART_E2E=1"),
]
AGENTS = pathlib.Path.home() / "Library/LaunchAgents"
REAL_AGENT = AGENTS / "live.wilive.app.plist"
TEST_AGENT = AGENTS / "live.wilive.apptest.plist"


def digest(p):
    return hashlib.sha256(p.read_bytes()).hexdigest() if p.exists() else None


# Never call `sfltool dumpbtm` here: it asks for an administrator password every time
# (2026-12-04, it prompted the owner over and over). SMAppService's status, read by the
# app itself (`--autostart status`), needs no password.


@pytest.fixture(scope="module")
def app():
    d = pathlib.Path(tempfile.mkdtemp(prefix="wilive-autostart-"))
    pre = os.environ.get("WILIVE_TEST_APP")
    if pre:
        # A copy already built and signed this session (signing can show a keychain dialog: once is enough).
        shutil.copytree(pre, d / "Wi-Live Test.app", symlinks=True)
    else:
        subprocess.run(["cargo", "build", "--release", "-p", "wilive", "-q"], cwd=ROOT, check=True)
        subprocess.run(["bash", str(ROOT / "tests/support/mac_test_app.sh"), str(d)], check=True, capture_output=True)
    real = digest(REAL_AGENT)
    a = d / "Wi-Live Test.app"
    yield a
    cli(a, "off")
    TEST_AGENT.unlink(missing_ok=True)
    assert digest(REAL_AGENT) == real, "the installed Wi-Live's LaunchAgent changed"
    shutil.rmtree(d, ignore_errors=True)


@pytest.fixture(autouse=True)
def installed_app_untouched():
    before = digest(REAL_AGENT)
    yield
    assert digest(REAL_AGENT) == before, "the installed Wi-Live's LaunchAgent changed"


def cli(app, *args):
    r = subprocess.run([str(app / "Contents/MacOS/wilive"), "--autostart", *args], capture_output=True, text=True, timeout=30)
    return r.stdout.strip()


def launch(app, home, seconds=6):
    """Starts the app as a person would (its own folder), lets it settle, stops it.
    Returns its log and saved settings."""
    p = subprocess.Popen([str(app / "Contents/MacOS/wilive")], env=dict(os.environ, WILIVE_HOME=str(home)),
                         stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    deadline = time.time() + 30
    log = home / "wilive.log"
    while time.time() < deadline and not (log.exists() and "listening on port" in log.read_text(errors="replace")):
        time.sleep(0.2)
    time.sleep(seconds)
    p.send_signal(signal.SIGTERM)
    try:
        p.wait(10)
    except subprocess.TimeoutExpired:
        p.kill()
        p.wait()
    return log.read_text(errors="replace"), json.loads((home / "settings.json").read_text())


def test_status_on_off_and_idempotent(app):
    cli(app, "off")
    assert cli(app, "status") == "Off"
    assert cli(app, "on") == "On"
    assert cli(app, "on") == "On", "turning on twice is harmless"
    assert cli(app, "status") == "On"
    assert cli(app, "off") == "Off"
    assert cli(app, "status") == "Off"
    assert cli(app, "off") == "Off", "turning off twice is harmless"


def test_first_launch_turns_it_on_and_records_it(app, tmp_path):
    cli(app, "off")
    log, s = launch(app, tmp_path)
    assert cli(app, "status") == "On", log[-2000:]
    assert s["start_at_login"] is True and s["autostart_written"] is True


def test_a_second_launch_changes_nothing(app, tmp_path):
    cli(app, "off")
    launch(app, tmp_path)
    log, s = launch(app, tmp_path)
    assert cli(app, "status") == "On"
    assert s["start_at_login"] is True and s["autostart_written"] is True


def test_removed_outside_wi_live_stays_off(app, tmp_path):
    """The person removes Wi-Live from Login Items (SMAppService then reports it
    unregistered): the next launch must not put it back."""
    cli(app, "off")
    launch(app, tmp_path)
    assert cli(app, "status") == "On"
    cli(app, "off")  # what the minus button in Login Items leaves behind
    log, s = launch(app, tmp_path)
    assert cli(app, "status") == "Off", "Wi-Live put back an entry the person removed"
    assert s["start_at_login"] is False and s["autostart_written"] is False
    log, s = launch(app, tmp_path)
    assert cli(app, "status") == "Off", "and stays off on later launches"


def test_switched_off_in_wi_live_stays_off(app, tmp_path):
    cli(app, "off")
    launch(app, tmp_path)
    s = json.loads((tmp_path / "settings.json").read_text())
    s["start_at_login"] = False
    (tmp_path / "settings.json").write_text(json.dumps(s))
    log, s = launch(app, tmp_path)
    assert cli(app, "status") == "Off", "the stored 'off' removed the entry"
    assert s["start_at_login"] is False


def test_no_autostart_touches_nothing(app, tmp_path):
    cli(app, "off")
    p = subprocess.Popen([str(app / "Contents/MacOS/wilive")], env=dict(os.environ, WILIVE_HOME=str(tmp_path), WILIVE_NO_AUTOSTART="1"),
                         stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    time.sleep(6)
    p.terminate()
    p.wait(10)
    assert cli(app, "status") == "Off"


def test_upgrade_from_a_launch_agent_moves_to_login_items(app, tmp_path):
    """Wi-Live 0.2 wrote a LaunchAgent. The new version registers with SMAppService and
    removes that file, so it never starts twice."""
    cli(app, "off")
    exe = app / "Contents/MacOS/wilive"
    TEST_AGENT.write_text(plist(str(exe)))
    (tmp_path / "settings.json").write_text(json.dumps({"start_at_login": True, "sound": True, "mic": False, "port": None}))
    log, s = launch(app, tmp_path)
    assert cli(app, "status") == "On"
    assert not TEST_AGENT.exists(), "the old LaunchAgent is gone"


def test_another_copys_launch_agent_is_left_alone(app, tmp_path):
    cli(app, "off")
    other = tmp_path / "Other.app/Contents/MacOS/wilive"
    other.parent.mkdir(parents=True)
    other.write_bytes(b"x")
    TEST_AGENT.write_text(plist(str(other)))
    try:
        assert cli(app, "on") == "On"
        assert TEST_AGENT.exists() and str(other) in TEST_AGENT.read_text(), "another copy's entry was removed"
    finally:
        TEST_AGENT.unlink(missing_ok=True)


def test_a_moved_app_still_starts_at_login(app, tmp_path):
    """Moved to another folder (as dragging it to Applications does): the login item
    follows the app (macOS tracks the bundle) or is put back by the next launch."""
    cli(app, "off")
    launch(app, tmp_path / "home")
    moved = tmp_path / "moved"
    moved.mkdir()
    shutil.copytree(app, moved / app.name, symlinks=True)
    m = moved / app.name
    st = cli(m, "status")
    log, s = launch(m, tmp_path / "home")
    assert cli(m, "status") == "On", f"status from the moved copy before launch: {st}\n{log[-1500:]}"
    cli(m, "off")


def plist(exe):
    return f"""<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key><string>live.wilive.apptest</string>
  <key>ProgramArguments</key><array><string>{exe}</string></array>
  <key>RunAtLoad</key><true/>
</dict>
</plist>
"""
