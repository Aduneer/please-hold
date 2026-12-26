//! Running the command as if `hold` weren't there.

use std::ffi::OsString;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

/// Set when the caller pressed Ctrl+C.
pub static HUNG_UP: AtomicBool = AtomicBool::new(false);

pub enum Refused {
    NotFound,
    Other(std::io::Error),
}

#[cfg(unix)]
pub use unix::*;
#[cfg(windows)]
pub use windows::*;

#[cfg(unix)]
mod unix {
    use super::*;
    use std::sync::atomic::AtomicI32;

    static PID: AtomicI32 = AtomicI32::new(0);

    extern "C" fn on_signal(sig: libc::c_int) {
        crate::audio::STOP.store(true, Relaxed);
        HUNG_UP.store(true, Relaxed);
        // The terminal delivers Ctrl+C to the command as well; a plain `kill` doesn't.
        if sig == libc::SIGTERM || sig == libc::SIGHUP {
            let pid = PID.load(Relaxed);
            if pid > 0 {
                unsafe { libc::kill(pid, sig) };
            }
        }
    }

    pub fn catch_hangup() {
        for sig in [libc::SIGINT, libc::SIGQUIT, libc::SIGTERM, libc::SIGHUP] {
            unsafe {
                // Under `nohup` and friends a signal is ignored on purpose. Leave it so.
                let handler = on_signal as extern "C" fn(libc::c_int) as libc::sighandler_t;
                if libc::signal(sig, handler) == libc::SIG_IGN {
                    libc::signal(sig, libc::SIG_IGN);
                }
            }
        }
    }

    pub fn command(cmd: &[OsString], _at: usize) -> Result<Command, Refused> {
        let mut c = Command::new(&cmd[0]);
        c.args(&cmd[1..]);
        Ok(c)
    }

    pub fn started(child: &std::process::Child) {
        PID.store(child.id() as i32, Relaxed);
    }

    /// Exit the way the command did, down to the signal that killed it.
    pub fn leave(status: std::process::ExitStatus) -> ! {
        use std::os::unix::process::ExitStatusExt;
        if let Some(sig) = status.signal() {
            unsafe {
                let none = libc::rlimit { rlim_cur: 0, rlim_max: 0 };
                libc::setrlimit(libc::RLIMIT_CORE, &none); // One core dump is enough.
                libc::signal(sig, libc::SIG_DFL);
                libc::raise(sig);
            }
            std::process::exit(128 + sig);
        }
        std::process::exit(status.code().unwrap_or(1))
    }

    pub fn detach(c: &mut Command) {
        use std::os::unix::process::CommandExt;
        c.process_group(0);
    }
}

#[cfg(windows)]
mod windows {
    use super::*;
    use std::os::windows::ffi::OsStringExt;
    use std::os::windows::process::CommandExt;
    use std::path::{Path, PathBuf};
    use windows_sys::Win32::Foundation::{HANDLE_FLAG_INHERIT, SetHandleInformation};
    use windows_sys::Win32::System::Console::*;
    use windows_sys::Win32::System::Environment::GetCommandLineW;

    unsafe extern "system" fn on_ctrl(kind: u32) -> i32 {
        if kind != CTRL_C_EVENT && kind != CTRL_BREAK_EVENT {
            return 0;
        }
        crate::audio::STOP.store(true, Relaxed);
        HUNG_UP.store(true, Relaxed);
        1 // The command got the same event. What happens next is its decision.
    }

    pub fn catch_hangup() {
        unsafe { SetConsoleCtrlHandler(Some(on_ctrl), 1) };
    }

    /// `at` is where the command sits among our own arguments.
    pub fn command(cmd: &[OsString], at: usize) -> Result<Command, Refused> {
        let path = find(&cmd[0]).ok_or(Refused::NotFound)?;
        let args = &cmd[1..];
        let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        Ok(match ext.as_str() {
            "exe" | "com" => {
                let mut c = Command::new(path);
                if std::env::var_os("MSYSTEM").is_some() {
                    // Git Bash has expanded the wildcards already. Its programs would do
                    // it again when started from here, unless everything is quoted.
                    for a in args {
                        c.raw_arg(quoted(a));
                    }
                } else {
                    // Hand over the rest of the command line untouched, quotes and all.
                    c.raw_arg(raw_tail(at + 1));
                }
                c
            }
            "ps1" => {
                let shell = find("pwsh".as_ref()).or_else(|| find("powershell".as_ref())).ok_or(Refused::NotFound)?;
                let mut c = Command::new(shell);
                c.args(["-NoLogo", "-File"]).arg(path).args(args);
                c
            }
            "bat" | "cmd" => {
                let mut c = Command::new(path);
                c.args(args);
                c
            }
            _ => match interpreter(&path) {
                Some((shell, extra)) => {
                    let mut c = Command::new(shell);
                    c.args(extra).arg(path).args(args);
                    c
                }
                None => Command::new(path),
            },
        })
    }

    pub fn started(_: &std::process::Child) {}

    pub fn leave(status: std::process::ExitStatus) -> ! {
        std::process::exit(status.code().unwrap_or(1))
    }

    /// The helper must outlive us without keeping `$(hold ...)` waiting for its pipe.
    pub fn detach(c: &mut Command) {
        const DETACHED_PROCESS: u32 = 0x8;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x200;
        for id in [STD_INPUT_HANDLE, STD_OUTPUT_HANDLE, STD_ERROR_HANDLE] {
            unsafe { SetHandleInformation(GetStdHandle(id), HANDLE_FLAG_INHERIT, 0) };
        }
        c.creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP);
    }

    /// Finds a program the way a shell would, including `npm` meaning `npm.cmd`.
    fn find(name: &std::ffi::OsStr) -> Option<PathBuf> {
        let in_bash = std::env::var_os("MSYSTEM").is_some();
        let exts: Vec<String> = std::env::var("PATHEXT")
            .unwrap_or_else(|_| ".COM;.EXE;.BAT;.CMD".into())
            .split(';')
            .map(|e| e.trim_start_matches('.').to_lowercase())
            .filter(|e| ["com", "exe", "bat", "cmd"].contains(&e.as_str()))
            .chain(["ps1".to_string()])
            .collect();
        // Not `is_file`: Store apps such as winget are links that can't be followed.
        let there = |p: &Path| p.symlink_metadata().is_ok_and(|m| !m.is_dir());
        let try_at = |base: PathBuf| -> Option<PathBuf> {
            let own = base.extension().map(|e| e.to_string_lossy().to_lowercase());
            if own.is_some_and(|e| exts.contains(&e)) && there(&base) {
                return Some(base);
            }
            for e in &exts {
                let mut p = base.clone().into_os_string();
                p.push(".");
                p.push(e);
                if there(Path::new(&p)) {
                    return Some(p.into());
                }
            }
            (in_bash && there(&base) && interpreter(&base).is_some()).then_some(base)
        };
        if name.to_string_lossy().contains(['/', '\\', ':']) {
            return try_at(std::path::absolute(name).ok()?);
        }
        std::env::split_paths(&std::env::var_os("PATH")?)
            .filter(|d| !d.as_os_str().is_empty())
            .find_map(|d| try_at(d.join(name)))
    }

    /// Reads `#!/usr/bin/env python3` and finds that python3.
    fn interpreter(script: &Path) -> Option<(PathBuf, Vec<String>)> {
        use std::io::Read;
        let mut head = Vec::new();
        std::fs::File::open(script).ok()?.take(256).read_to_end(&mut head).ok()?;
        let head = String::from_utf8_lossy(&head);
        let mut words = head.lines().next()?.strip_prefix("#!")?.split_whitespace();
        let mut shell = words.next()?.rsplit('/').next()?;
        if shell == "env" {
            shell = words.find(|w| *w != "-S")?;
        }
        Some((find(shell.as_ref())?, words.map(String::from).collect()))
    }

    fn quoted(arg: &OsString) -> OsString {
        let s = arg.to_string_lossy();
        let plain = |c: char| c.is_alphanumeric() || "-_=+:/.,%\\".contains(c);
        if !s.is_empty() && s.chars().all(plain) {
            return arg.clone();
        }
        let mut out = String::from("\"");
        let mut slashes = 0;
        for c in s.chars() {
            match c {
                '\\' => slashes += 1,
                '"' => {
                    out.extend(std::iter::repeat_n('\\', slashes + 1));
                    slashes = 0;
                }
                _ => slashes = 0,
            }
            out.push(c);
        }
        out.extend(std::iter::repeat_n('\\', slashes));
        out.push('"');
        out.into()
    }

    /// Our command line with the first `skip` arguments cut off, by the usual C rules.
    fn raw_tail(skip: usize) -> OsString {
        let line: Vec<u16> = unsafe {
            let p = GetCommandLineW();
            let len = (0..).take_while(|&i| *p.add(i) != 0).count();
            std::slice::from_raw_parts(p, len).to_vec()
        };
        let (quote, slash) = (b'"' as u16, b'\\' as u16);
        let blank = |c: u16| c == b' ' as u16 || c == b'\t' as u16;
        let mut i = 0;
        for n in 0..skip {
            let mut inside = false;
            let mut slashes = 0;
            while i < line.len() && (inside || !blank(line[i])) {
                // In the program name itself, a backslash is only ever a backslash.
                if line[i] == quote && (n == 0 || slashes % 2 == 0) {
                    inside = !inside;
                }
                slashes = if line[i] == slash { slashes + 1 } else { 0 };
                i += 1;
            }
            while i < line.len() && blank(line[i]) {
                i += 1;
            }
        }
        OsString::from_wide(&line[i..])
    }
}
