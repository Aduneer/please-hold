//! Saying things in somebody else's terminal without getting in the way.

use std::io::{IsTerminal, Write};

/// Messages go to the terminal or nowhere. Never to a pipe or a file.
pub fn can_speak() -> bool {
    std::io::stderr().is_terminal() && std::env::var_os("TERM").is_none_or(|t| t != "dumb")
}

/// Puts a line of text above the line the command is currently writing.
///
/// The command may be halfway through a progress bar or a prompt. So: make sure there
/// is a row below, remember the cursor, push the current line down, write into the gap,
/// and put the cursor back exactly where it was in the text.
pub fn say(text: &str) {
    if keyboard_taken() {
        return;
    }
    let vt = Vt::on();
    if vt.is_some() {
        let s = format!("\x1bD\x1b[A\x1b7\x1b[0m\r\x1b[L\x1b[?7l\x1b[36m\u{266a} {text}\x1b[0m\x1b[?7h\x1b8\x1b[B");
        let _ = std::io::stderr().lock().write_all(s.as_bytes());
    }
}

/// True while a full-screen program, a pager or a password prompt owns the keyboard.
#[cfg(windows)]
fn keyboard_taken() -> bool {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::System::Console::*;
    if std::env::var_os("MSYSTEM").is_some() && git_bash_keyboard_taken() {
        return true;
    }
    let mut mode = 0;
    let Ok(con) = std::fs::OpenOptions::new().read(true).write(true).open("CONIN$") else {
        return false;
    };
    let ok = unsafe { GetConsoleMode(con.as_raw_handle() as _, &mut mode) } != 0;
    let normal = ENABLE_LINE_INPUT | ENABLE_ECHO_INPUT;
    ok && mode & normal != normal
}

/// Git Bash keeps its own idea of the terminal, which only its own `stty` knows.
#[cfg(windows)]
fn git_bash_keyboard_taken() -> bool {
    use std::os::windows::io::AsHandle;
    let Ok(terminal) = std::io::stderr().as_handle().try_clone_to_owned() else {
        return false;
    };
    let stty = std::process::Command::new("stty")
        .args(["-F", "/dev/tty", "-a"])
        .stdin(terminal)
        .stderr(std::process::Stdio::null())
        .output();
    stty.is_ok_and(|o| {
        let modes = String::from_utf8_lossy(&o.stdout);
        modes.split_whitespace().any(|m| m == "-icanon" || m == "-echo")
    })
}

#[cfg(unix)]
fn keyboard_taken() -> bool {
    use std::os::fd::AsRawFd;
    let Ok(tty) = std::fs::File::open("/dev/tty") else {
        return false;
    };
    unsafe {
        let mut t: libc::termios = std::mem::zeroed();
        let normal = libc::ICANON | libc::ECHO;
        libc::tcgetattr(tty.as_raw_fd(), &mut t) == 0 && t.c_lflag & normal != normal
    }
}

/// Turns on escape codes for the length of one message, if the console had them off,
/// and puts the setting back, because the command shares it.
#[cfg(windows)]
struct Vt(Option<u32>);

#[cfg(windows)]
impl Vt {
    fn on() -> Option<Vt> {
        use windows_sys::Win32::System::Console::*;
        unsafe {
            let h = GetStdHandle(STD_ERROR_HANDLE);
            let mut mode = 0;
            if GetConsoleMode(h, &mut mode) == 0 {
                return Some(Vt(None)); // Git Bash's own terminal: always speaks VT.
            }
            if mode & ENABLE_VIRTUAL_TERMINAL_PROCESSING != 0 {
                return Some(Vt(None));
            }
            let on = mode | ENABLE_PROCESSED_OUTPUT | ENABLE_VIRTUAL_TERMINAL_PROCESSING;
            (SetConsoleMode(h, on) != 0).then_some(Vt(Some(mode)))
        }
    }
}

#[cfg(windows)]
impl Drop for Vt {
    fn drop(&mut self) {
        use windows_sys::Win32::System::Console::*;
        if let Some(mode) = self.0 {
            unsafe { SetConsoleMode(GetStdHandle(STD_ERROR_HANDLE), mode) };
        }
    }
}

#[cfg(unix)]
struct Vt;

#[cfg(unix)]
impl Vt {
    fn on() -> Option<Vt> {
        Some(Vt)
    }
}
