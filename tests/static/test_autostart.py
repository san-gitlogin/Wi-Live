"""Starting at login stays the kind of thing endpoint security does not flag (D-13).

2026-12-04 an organisation's security tool alerted on "Run key persistence written by
wilive": the old code ran reg.exe on every launch. These read the source so it never
comes back, and keep the tests from prompting the owner for a password."""
import pathlib
import re

import pytest

ROOT = pathlib.Path(__file__).resolve().parents[2]
pytestmark = pytest.mark.static
SRC = sorted((ROOT / "crates").rglob("*.rs"))


def test_no_rust_code_runs_a_registry_or_launchctl_tool():
    bad = []
    for f in SRC:
        t = f.read_text(errors="replace")
        for m in re.finditer(r'Command::new\(\s*"([^"]+)"', t):
            tool = m.group(1).lower().rsplit("/", 1)[-1].removesuffix(".exe")
            if tool in {"reg", "regedit", "schtasks", "powershell", "pwsh", "cmd", "launchctl", "osascript"}:
                bad.append(f"{f.relative_to(ROOT)}: Command::new(\"{m.group(1)}\")")
    assert not bad, "starting at login goes through the OS's API, never a spawned tool:\n" + "\n".join(bad)


def test_the_login_entry_is_only_written_in_autostart_rs():
    """One place decides about the login entry, with its rules (write only when needed,
    the OS's switch wins); nothing else names the Run key or LaunchAgents."""
    owners = {"crates/wilive/src/autostart.rs"}
    bad = [f.relative_to(ROOT).as_posix() for f in SRC
           if re.search(r"CurrentVersion\\+Run|LaunchAgents|SMAppService|autostart/wilive\.desktop", f.read_text(errors="replace"))
           and f.relative_to(ROOT).as_posix() not in owners]
    assert not bad, bad


def test_launching_never_writes_the_entry_unconditionally():
    m = (ROOT / "crates/wilive/src/main.rs").read_text()
    start = m.index("let mut settings = store.settings();")
    boot = m[start:m.index("let audio_settings", start)]
    assert "autostart::reconcile(" in boot, "a launch goes through autostart::reconcile"
    assert "autostart::set(" not in boot, "a launch never writes the entry unconditionally"


def test_no_test_runs_a_tool_that_asks_for_a_password():
    """sfltool dumpbtm asks for an administrator password every time (it did, over and
    over, 2026-12-04). Tests read state through the app instead."""
    bad = []
    for f in (ROOT / "tests").rglob("*"):
        if f.suffix in {".py", ".sh", ".ps1"} and f.name != "test_autostart.py":
            t = f.read_text(errors="replace")
            for line in t.splitlines():
                code = line.split("#", 1)[0]
                if re.search(r"\bsfltool\b|\bsudo\b", code):
                    bad.append(f"{f.relative_to(ROOT)}: {line.strip()}")
    assert not bad, bad
