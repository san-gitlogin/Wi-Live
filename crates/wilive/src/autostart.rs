//! Starting at login (A16, D-13), the way each OS expects, with no admin rights.
//!   macOS 13+  SMAppService: Wi-Live is a Login Item, listed and switchable in
//!              System Settings > General > Login Items
//!   macOS 12   ~/Library/LaunchAgents/live.wilive.app.plist (12 has no SMAppService)
//!   Windows    HKCU\Software\Microsoft\Windows\CurrentVersion\Run, through the
//!              registry API (never by running reg.exe)
//!   Linux      ~/.config/autostart/wilive.desktop (XDG)
//!
//! Three rules (D-13, after an organisation's endpoint security alerted on "Run key
//! persistence written by wilive", 2026-12-04: the old code ran reg.exe on every launch):
//! 1. Write only when something must change: launching never rewrites an entry that is
//!    already right.
//! 2. The OS's own switch wins. Turned off in Task Manager, Login Items or the desktop's
//!    startup settings, Wi-Live shows "off" and never turns it back on by itself; only
//!    the person, from Wi-Live's own switch, can.
//! 3. Turning it off removes exactly what turning it on wrote.
//! 4. An entry Wi-Live wrote that has since disappeared was removed by the person (Login
//!    Items' minus button, an autoruns tool, the desktop's settings): it stays off. Only
//!    an entry that points to another copy of the app (moved, reinstalled) is rewritten.

use std::path::{Path, PathBuf};

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub const LABEL: &str = "live.wilive.app";
/// The name of the entry (Windows value, shown in Task Manager > Startup apps).
#[cfg_attr(not(windows), allow(dead_code))]
pub const NAME: &str = "Wi-Live";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// Wi-Live starts at login, as this copy of the app.
    On,
    /// Nothing starts Wi-Live.
    Off,
    /// Wi-Live's entry is there but starts another copy (the app was moved).
    Stale,
    /// The person turned it off in the OS's own settings.
    UserOff,
}

/// What the OS will do at the next login.
pub fn state() -> State {
    imp::state()
}

/// Turns starting at login on or off, writing only if needed; returns the result.
/// `on` comes from the person's own action in Wi-Live, so it may clear an "off" set
/// in the OS's settings (on macOS it can only open Login Items for them).
pub fn set(on: bool) -> std::io::Result<State> {
    imp::set(on)
}

/// What to do at launch, from the stored wish, whether Wi-Live wrote the entry, and
/// what the OS will do. Returns (write: None or Some(on), new wish, new written).
pub fn decide(wish: bool, written: bool, st: State) -> (Option<bool>, bool, bool) {
    match (st, wish) {
        (State::UserOff, _) => (None, false, false),
        (State::On, true) => (None, true, true),
        (State::On, false) | (State::Stale, false) => (Some(false), false, false),
        (State::Stale, true) => (Some(true), true, true),
        (State::Off, true) if !written => (Some(true), true, true),
        (State::Off, _) => (None, false, false),
    }
}

/// At launch: brings the OS in line with the stored wish without overriding the
/// person's choice in the OS's own settings. Returns the (wish, written) to store.
pub fn reconcile(wish: bool, written: bool) -> (bool, bool) {
    let (write, wish, written) = decide(wish, written, state());
    match write {
        Some(on) => match set(on) {
            Ok(st) => (wish && st == State::On, on && st == State::On),
            Err(e) => {
                log::warn!("start at login: {e}");
                (wish, false)
            }
        },
        None => (wish, written),
    }
}

fn exe() -> std::io::Result<PathBuf> {
    std::env::current_exe()
}

// ---------------------------------------------------------------- pure helpers (tested on every OS)

/// The Run value: the program's path in quotes (a path may contain spaces).
#[cfg_attr(not(windows), allow(dead_code))]
pub fn run_value(exe: &Path) -> String {
    format!("\"{}\"", exe.display())
}

/// Task Manager keeps its own switch per entry in Explorer\StartupApproved\Run: a binary
/// value whose first byte is even (2, 6) when enabled and odd (3, 7) when disabled.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn approved_disabled(data: &[u8]) -> bool {
    data.first().is_some_and(|b| b & 1 == 1)
}

/// XML-escape for the plist: a path can contain & or <.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// The plist Wi-Live 0.2 wrote (label live.wilive.app); kept for the tests.
#[cfg(test)]
pub fn plist(exe: &Path) -> String {
    plist_for(LABEL, exe)
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn plist_for(label: &str, exe: &Path) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key><string>{}</string>
  <key>ProgramArguments</key><array><string>{}</string></array>
  <key>RunAtLoad</key><true/>
  <key>KeepAlive</key><dict><key>SuccessfulExit</key><false/></dict>
  <key>ThrottleInterval</key><integer>10</integer>
  <key>ProcessType</key><string>Interactive</string>
</dict>
</plist>
"#,
        esc(label),
        esc(&exe.display().to_string())
    )
}

#[cfg_attr(not(all(unix, not(target_os = "macos"))), allow(dead_code))]
pub fn desktop_entry(exe: &Path) -> String {
    format!(
        "[Desktop Entry]\nType=Application\nName=Wi-Live\nComment=Shows this computer's screen on devices in your home network\nExec=\"{}\"\nX-GNOME-Autostart-enabled=true\nNoDisplay=true\n",
        exe.display().to_string().replace('"', "\\\"")
    )
}

/// A desktop's startup settings turn an entry off with Hidden=true or
/// X-GNOME-Autostart-enabled=false (XDG Autostart spec; GNOME, KDE, XFCE).
#[cfg_attr(not(all(unix, not(target_os = "macos"))), allow(dead_code))]
pub fn desktop_disabled(contents: &str) -> bool {
    contents.lines().map(str::trim).any(|l| {
        let l = l.to_ascii_lowercase().replace(' ', "");
        l == "hidden=true" || l == "x-gnome-autostart-enabled=false"
    })
}

/// The program a LaunchAgent plist starts (the first ProgramArguments string).
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn plist_program(c: &str) -> Option<String> {
    let a = c.find("<key>ProgramArguments</key>")?;
    let rest = &c[a..];
    let s = rest.find("<string>")? + "<string>".len();
    let e = rest[s..].find("</string>")?;
    Some(
        rest[s..s + e]
            .replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&amp;", "&"),
    )
}

/// An old LaunchAgent may be removed only if it starts this copy, or nothing that exists.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn legacy_is_ours_or_gone(c: &str, exe: &Path) -> bool {
    match plist_program(c) {
        Some(p) => Path::new(&p) == exe || !Path::new(&p).exists(),
        None => false,
    }
}

/// A file-based entry: its state from what is on disk, and the content it should have.
#[cfg_attr(windows, allow(dead_code))]
fn file_state(p: &Path, want: &str, disabled: impl Fn(&str) -> bool) -> State {
    match std::fs::read_to_string(p) {
        Ok(c) if disabled(&c) => State::UserOff,
        Ok(c) if c == want => State::On,
        Ok(_) => State::Stale,
        Err(_) => State::Off,
    }
}

/// Writes the file only when its content differs.
#[cfg_attr(windows, allow(dead_code))]
fn file_set(p: &Path, want: Option<&str>) -> std::io::Result<()> {
    match want {
        Some(w) => {
            if std::fs::read_to_string(p).ok().as_deref() == Some(w) {
                return Ok(());
            }
            std::fs::create_dir_all(p.parent().unwrap_or(Path::new(".")))?;
            std::fs::write(p, w)
        }
        None => match std::fs::remove_file(p) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        },
    }
}

// ---------------------------------------------------------------- Linux

#[cfg(all(unix, not(target_os = "macos")))]
mod imp {
    use super::*;

    fn path() -> PathBuf {
        dirs::config_dir()
            .unwrap_or_default()
            .join("autostart/wilive.desktop")
    }
    pub fn state() -> State {
        match exe() {
            Ok(e) => file_state(&path(), &desktop_entry(&e), desktop_disabled),
            Err(_) => State::Off,
        }
    }
    pub fn set(on: bool) -> std::io::Result<State> {
        let want = if on {
            Some(desktop_entry(&exe()?))
        } else {
            None
        };
        file_set(&path(), want.as_deref())?;
        Ok(state())
    }
}

// ---------------------------------------------------------------- macOS

#[cfg(target_os = "macos")]
mod imp {
    use super::*;
    use objc2_service_management::{SMAppService, SMAppServiceStatus};

    /// The app's bundle identifier (live.wilive.app for the real app), so a test copy
    /// with its own identifier never touches the installed app's files.
    fn bundle_id() -> String {
        objc2_foundation::NSBundle::mainBundle()
            .bundleIdentifier()
            .map(|s| s.to_string())
            .unwrap_or_else(|| LABEL.to_string())
    }
    fn legacy() -> PathBuf {
        dirs::home_dir()
            .unwrap_or_default()
            .join("Library/LaunchAgents")
            .join(format!("{}.plist", bundle_id()))
    }
    fn modern() -> bool {
        objc2::available!(macos = 13.0)
    }
    fn legacy_state() -> State {
        match exe() {
            Ok(e) => file_state(&legacy(), &plist_for(&bundle_id(), &e), |_| false),
            Err(_) => State::Off,
        }
    }
    pub fn state() -> State {
        if !modern() {
            return legacy_state();
        }
        // SAFETY: plain ServiceManagement calls on the app's own login item.
        let st = unsafe { SMAppService::mainAppService().status() };
        if st == SMAppServiceStatus::Enabled {
            State::On
        } else if st == SMAppServiceStatus::RequiresApproval {
            State::UserOff
        } else {
            State::Off
        }
    }
    pub fn set(on: bool) -> std::io::Result<State> {
        if !modern() {
            let want = if on {
                Some(plist_for(&bundle_id(), &exe()?))
            } else {
                None
            };
            file_set(&legacy(), want.as_deref())?;
            return Ok(legacy_state());
        }
        // A LaunchAgent written by Wi-Live 0.2 and earlier would start it a second way:
        // removed, but only if it starts this copy or a copy that no longer exists (it
        // must never take away another installed copy's entry).
        if let Ok(c) = std::fs::read_to_string(legacy()) {
            if legacy_is_ours_or_gone(&c, &exe()?) {
                file_set(&legacy(), None)?;
            }
        }
        // SAFETY: as above.
        unsafe {
            let svc = SMAppService::mainAppService();
            let st = svc.status();
            if on {
                if st == SMAppServiceStatus::RequiresApproval {
                    // Turned off in Login Items: only the person can turn it back on there.
                    SMAppService::openSystemSettingsLoginItems();
                } else if st != SMAppServiceStatus::Enabled {
                    svc.registerAndReturnError()
                        .map_err(|e| std::io::Error::other(e.localizedDescription().to_string()))?;
                }
            } else if st == SMAppServiceStatus::Enabled
                || st == SMAppServiceStatus::RequiresApproval
            {
                svc.unregisterAndReturnError()
                    .map_err(|e| std::io::Error::other(e.localizedDescription().to_string()))?;
            }
        }
        Ok(state())
    }
}

// ---------------------------------------------------------------- Windows

#[cfg(windows)]
mod imp {
    use super::*;

    pub fn state() -> State {
        match exe() {
            Ok(e) => reg::state(&reg::REAL, &run_value(&e)),
            Err(_) => State::Off,
        }
    }
    pub fn set(on: bool) -> std::io::Result<State> {
        let want = run_value(&exe()?);
        reg::set(&reg::REAL, on.then_some(want.as_str()))?;
        Ok(reg::state(&reg::REAL, &want))
    }
}

/// The registry, through the Win32 API. Keys are parameters so tests use their own.
#[cfg(windows)]
pub mod reg {
    use super::{approved_disabled, State};
    use std::io;
    use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
    use windows_sys::Win32::System::Registry::*;

    pub struct Keys {
        pub run: &'static str,
        pub approved: &'static str,
        pub name: &'static str,
    }
    pub const REAL: Keys = Keys {
        run: r"Software\Microsoft\Windows\CurrentVersion\Run",
        approved: r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run",
        name: super::NAME,
    };

    fn w(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }
    struct Key(HKEY);
    impl Drop for Key {
        fn drop(&mut self) {
            // SAFETY: the handle came from RegOpenKeyExW / RegCreateKeyExW.
            unsafe { RegCloseKey(self.0) };
        }
    }
    fn err(code: u32) -> io::Error {
        io::Error::from_raw_os_error(code as i32)
    }
    /// Opens a key under HKCU; None if it does not exist (and `create` is false).
    fn open(sub: &str, create: bool) -> io::Result<Option<Key>> {
        let mut hk: HKEY = std::ptr::null_mut();
        let access = KEY_QUERY_VALUE | KEY_SET_VALUE;
        // SAFETY: valid NUL-terminated wide strings and out pointers.
        let rc = unsafe {
            if create {
                RegCreateKeyExW(
                    HKEY_CURRENT_USER,
                    w(sub).as_ptr(),
                    0,
                    std::ptr::null(),
                    REG_OPTION_NON_VOLATILE,
                    access,
                    std::ptr::null(),
                    &mut hk,
                    std::ptr::null_mut(),
                )
            } else {
                RegOpenKeyExW(HKEY_CURRENT_USER, w(sub).as_ptr(), 0, access, &mut hk)
            }
        };
        match rc {
            ERROR_SUCCESS => Ok(Some(Key(hk))),
            ERROR_FILE_NOT_FOUND if !create => Ok(None),
            e => Err(err(e)),
        }
    }
    /// A value's type and bytes; None if absent.
    fn get(k: &Key, name: &str) -> io::Result<Option<(u32, Vec<u8>)>> {
        let n = w(name);
        let (mut ty, mut len) = (0u32, 0u32);
        // SAFETY: size query with a null buffer, then a read into a buffer of that size.
        let rc = unsafe {
            RegQueryValueExW(
                k.0,
                n.as_ptr(),
                std::ptr::null(),
                &mut ty,
                std::ptr::null_mut(),
                &mut len,
            )
        };
        if rc == ERROR_FILE_NOT_FOUND {
            return Ok(None);
        }
        if rc != ERROR_SUCCESS {
            return Err(err(rc));
        }
        let mut buf = vec![0u8; len as usize];
        let rc = unsafe {
            RegQueryValueExW(
                k.0,
                n.as_ptr(),
                std::ptr::null(),
                &mut ty,
                buf.as_mut_ptr(),
                &mut len,
            )
        };
        if rc != ERROR_SUCCESS {
            return Err(err(rc));
        }
        buf.truncate(len as usize);
        Ok(Some((ty, buf)))
    }
    fn sz(bytes: &[u8]) -> String {
        let u: Vec<u16> = bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_le_bytes(*c))
            .collect();
        String::from_utf16_lossy(&u)
            .trim_end_matches('\0')
            .to_string()
    }
    fn delete(k: &Key, name: &str) -> io::Result<()> {
        // SAFETY: valid key and NUL-terminated name.
        match unsafe { RegDeleteValueW(k.0, w(name).as_ptr()) } {
            ERROR_SUCCESS | ERROR_FILE_NOT_FOUND => Ok(()),
            e => Err(err(e)),
        }
    }

    /// The Run value as text; None if absent or not a string.
    pub fn run(keys: &Keys) -> Option<String> {
        let k = open(keys.run, false).ok()??;
        match get(&k, keys.name).ok()?? {
            (REG_SZ, b) | (REG_EXPAND_SZ, b) => Some(sz(&b)),
            _ => None,
        }
    }
    /// Turned off in Task Manager.
    pub fn disabled(keys: &Keys) -> bool {
        open(keys.approved, false)
            .ok()
            .flatten()
            .and_then(|k| get(&k, keys.name).ok().flatten())
            .is_some_and(|(_, b)| approved_disabled(&b))
    }
    pub fn state(keys: &Keys, want: &str) -> State {
        match run(keys) {
            Some(_) if disabled(keys) => State::UserOff,
            Some(v) if v.eq_ignore_ascii_case(want) => State::On,
            Some(_) => State::Stale,
            None => State::Off,
        }
    }
    /// Some(value): start this; None: start nothing. Writes only what differs. Either way
    /// Task Manager's own "disabled" mark for this entry is cleared: the person has just
    /// chosen, in Wi-Live.
    pub fn set(keys: &Keys, want: Option<&str>) -> io::Result<()> {
        if let Some(k) = open(keys.approved, false)? {
            if get(&k, keys.name)?.is_some() {
                delete(&k, keys.name)?;
            }
        }
        match want {
            Some(v) => {
                if run(keys).is_some_and(|cur| cur == v) {
                    return Ok(());
                }
                let k = open(keys.run, true)?.ok_or_else(|| err(ERROR_FILE_NOT_FOUND))?;
                let data = w(v);
                // SAFETY: REG_SZ data as UTF-16 with its NUL, length in bytes.
                let rc = unsafe {
                    RegSetValueExW(
                        k.0,
                        w(keys.name).as_ptr(),
                        0,
                        REG_SZ,
                        data.as_ptr() as *const u8,
                        (data.len() * 2) as u32,
                    )
                };
                if rc != ERROR_SUCCESS {
                    return Err(err(rc));
                }
                Ok(())
            }
            None => match open(keys.run, false)? {
                Some(k) => delete(&k, keys.name),
                None => Ok(()),
            },
        }
    }
    #[cfg(test)]
    /// Test helper: sets the Task Manager mark the way Task Manager does (12 bytes,
    /// first 3 = disabled, 2 = enabled).
    pub fn set_approved(keys: &Keys, disabled: bool) -> io::Result<()> {
        let k = open(keys.approved, true)?.ok_or_else(|| err(ERROR_FILE_NOT_FOUND))?;
        let mut data = [0u8; 12];
        data[0] = if disabled { 3 } else { 2 };
        // SAFETY: binary data with its length.
        let rc =
            unsafe { RegSetValueExW(k.0, w(keys.name).as_ptr(), 0, REG_BINARY, data.as_ptr(), 12) };
        if rc == ERROR_SUCCESS {
            Ok(())
        } else {
            Err(err(rc))
        }
    }
    #[cfg(test)]
    /// Test helper: removes a whole test tree under HKCU.
    pub fn delete_tree(sub: &str) {
        // SAFETY: valid NUL-terminated string.
        unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, w(sub).as_ptr()) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_plist_is_well_formed_and_escapes_the_path() {
        let p = plist(Path::new(
            "/Applications/A & B <x>.app/Contents/MacOS/wilive",
        ));
        assert!(p.contains("A &amp; B &lt;x&gt;.app"));
        assert!(p.contains("<key>RunAtLoad</key><true/>"));
        assert!(
            p.contains("<key>SuccessfulExit</key><false/>"),
            "a quit stays quit"
        );
        assert_eq!(p.matches("<dict>").count(), p.matches("</dict>").count());
    }

    #[test]
    fn an_old_launch_agent_is_removed_only_if_it_is_this_copys_or_dead() {
        let me = std::env::current_exe().unwrap();
        let mine = plist(&me);
        assert_eq!(plist_program(&mine).as_deref(), Some(me.to_str().unwrap()));
        assert!(legacy_is_ours_or_gone(&mine, &me), "this copy's own entry");
        let other = std::env::temp_dir().join(format!("wilive-other-{}", std::process::id()));
        std::fs::write(&other, b"x").unwrap();
        assert!(
            !legacy_is_ours_or_gone(&plist(&other), &me),
            "another installed copy's entry is left alone"
        );
        std::fs::remove_file(&other).unwrap();
        assert!(
            legacy_is_ours_or_gone(&plist(&other), &me),
            "an entry for a copy that is gone"
        );
        assert!(
            !legacy_is_ours_or_gone("<plist>no program</plist>", &me),
            "unreadable: left alone"
        );
        let odd = plist(Path::new("/A & B <x>/wilive"));
        assert_eq!(plist_program(&odd).as_deref(), Some("/A & B <x>/wilive"));
    }

    #[test]
    fn the_desktop_entry_quotes_the_path() {
        let d = desktop_entry(Path::new("/opt/wi live/wilive"));
        assert!(d.contains("Exec=\"/opt/wi live/wilive\""));
        assert!(d.starts_with("[Desktop Entry]\n"));
        assert!(!desktop_disabled(&d), "Wi-Live's own entry is enabled");
    }

    #[test]
    fn a_desktop_turned_off_is_recognised() {
        for off in [
            "Hidden=true",
            "X-GNOME-Autostart-enabled=false",
            "  hidden = TRUE  ",
            "X-GNOME-Autostart-enabled = False",
        ] {
            assert!(
                desktop_disabled(&format!("[Desktop Entry]\nExec=x\n{off}\n")),
                "{off}"
            );
        }
        for on in [
            "Hidden=false",
            "X-GNOME-Autostart-enabled=true",
            "Comment=Hidden=true is not this",
        ] {
            assert!(
                !desktop_disabled(&format!("[Desktop Entry]\n{on}\n")),
                "{on}"
            );
        }
    }

    #[test]
    fn launch_never_fights_the_person_and_writes_only_when_needed() {
        use State::*;
        // (wish, written, state) -> (write, wish, written)
        let table = [
            ((true, false, Off), (Some(true), true, true)), // first run: turn it on
            ((true, true, Off), (None, false, false)), // it was removed outside Wi-Live: stays off
            ((true, false, On), (None, true, true)),   // already right: write nothing
            ((true, true, On), (None, true, true)),    // already right: write nothing
            ((true, true, Stale), (Some(true), true, true)), // the app moved: point it here
            ((true, false, Stale), (Some(true), true, true)), // an older copy's entry: point it here
            ((true, true, UserOff), (None, false, false)),    // off in the OS's settings: respected
            ((false, false, UserOff), (None, false, false)),
            ((false, false, Off), (None, false, false)), // off and off: nothing
            ((false, true, On), (Some(false), false, false)), // off in Wi-Live, entry left over: remove
            ((false, false, Stale), (Some(false), false, false)),
        ];
        for ((wish, written, st), want) in table {
            assert_eq!(decide(wish, written, st), want, "{wish} {written} {st:?}");
        }
    }

    #[test]
    fn the_run_value_quotes_paths_with_spaces() {
        assert_eq!(
            run_value(Path::new(r"C:\Users\A B\Wi-Live\wilive.exe")),
            r#""C:\Users\A B\Wi-Live\wilive.exe""#
        );
    }

    #[test]
    fn task_managers_mark_reads_odd_as_disabled() {
        for (d, off) in [
            (vec![2u8, 0, 0], false),
            (vec![6], false),
            (vec![3, 0], true),
            (vec![7], true),
            (vec![], false),
        ] {
            assert_eq!(approved_disabled(&d), off, "{d:?}");
        }
    }

    #[test]
    fn a_file_is_written_only_when_it_changes_and_removed_exactly() {
        let dir = std::env::temp_dir().join(format!("wilive-autostart-{}", std::process::id()));
        let p = dir.join("sub/entry");
        assert_eq!(file_state(&p, "A", |_| false), State::Off);
        file_set(&p, Some("A")).unwrap();
        assert_eq!(file_state(&p, "A", |_| false), State::On);
        let t1 = std::fs::metadata(&p).unwrap().modified().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        file_set(&p, Some("A")).unwrap();
        assert_eq!(
            std::fs::metadata(&p).unwrap().modified().unwrap(),
            t1,
            "an unchanged entry is not rewritten"
        );
        assert_eq!(
            file_state(&p, "B", |_| false),
            State::Stale,
            "an entry for another copy is stale"
        );
        file_set(&p, Some("B")).unwrap();
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "B");
        assert_eq!(file_state(&p, "B", |c| c == "B"), State::UserOff);
        file_set(&p, None).unwrap();
        assert!(!p.exists());
        file_set(&p, None).unwrap();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[cfg(windows)]
    #[test]
    fn the_registry_entry_follows_every_rule() {
        use reg::*;
        let root = format!(r"Software\Wi-Live-tests\{}", std::process::id());
        let run_key: &'static str = Box::leak(format!(r"{root}\Run").into_boxed_str());
        let approved_key: &'static str = Box::leak(format!(r"{root}\Approved").into_boxed_str());
        let k = Keys {
            run: run_key,
            approved: approved_key,
            name: "Wi-Live",
        };
        let want = r#""C:\Program Files\Wi Live\wilive.exe""#;
        assert_eq!(state(&k, want), State::Off, "no key at all");
        set(&k, None).unwrap();
        set(&k, Some(want)).unwrap();
        assert_eq!(run(&k).as_deref(), Some(want));
        assert_eq!(state(&k, want), State::On);
        set(&k, Some(want)).unwrap();
        assert_eq!(
            state(&k, &want.to_uppercase()),
            State::On,
            "paths compare without case on Windows"
        );
        assert_eq!(
            state(&k, r#""D:\other\wilive.exe""#),
            State::Stale,
            "another copy's entry is stale"
        );
        set_approved(&k, true).unwrap();
        assert!(disabled(&k));
        assert_eq!(state(&k, want), State::UserOff, "Task Manager's off wins");
        set_approved(&k, false).unwrap();
        assert_eq!(state(&k, want), State::On);
        set_approved(&k, true).unwrap();
        set(&k, Some(want)).unwrap();
        assert!(
            !disabled(&k),
            "turning it on in Wi-Live clears Task Manager's off"
        );
        assert_eq!(state(&k, want), State::On);
        set(&k, None).unwrap();
        assert_eq!(run(&k), None);
        assert_eq!(state(&k, want), State::Off);
        set(&k, None).unwrap();
        delete_tree(&root);
    }
}
