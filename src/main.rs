//! Please Hold: hold music for slow commands.

mod audio;
mod child;
mod lines;
mod music;
mod synth;
mod term;

use audio::{PLAYING, STOP};
use child::{HUNG_UP, Refused};
use music::{Band, Mood};
use std::ffi::OsString;
use std::path::Path;
use std::process::{Command, Stdio, exit};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const HELP: &str = "\
Please Hold. Hold music for slow commands.

Usage: hold [options] <command> [arguments]

  hold cargo build
  hold --mute npm install

Options (before the command):
  -m, --mute          no music, just the announcements
  -q, --hush          no announcements, just the music
  -v, --volume <0-100>  how loud the music is (50)
  -w, --wait <secs>   how long to wait before picking up (2)
      --impatient     lose hope ten times faster
      --render <dir>  write the music to sound files instead
  -h, --help          this
  -V, --version       that

Always the same? Set HOLD_MUTE=1, HOLD_HUSH=1, HOLD_VOLUME=30 or HOLD_WAIT=5.
With CI set, hold only runs the command: no music, no announcements.
";

struct Options {
    mute: bool,
    hush: bool,
    volume: f32,
    wait: f32,
    speed: f32,
}

fn main() {
    // Nothing that goes wrong on the music side may ever reach the user's terminal.
    std::panic::set_hook(Box::new(|_| {}));

    let args: Vec<OsString> = std::env::args_os().collect();
    let on = |name: &str| std::env::var_os(name).is_some_and(|v| !v.is_empty() && v != "0" && v != "false");
    let number = |name: &str, or: f32| std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(or);
    let mut o = Options {
        mute: on("HOLD_MUTE"),
        hush: on("HOLD_HUSH"),
        volume: number("HOLD_VOLUME", 50.0),
        wait: number("HOLD_WAIT", 2.0),
        speed: 1.0,
    };

    let mut i = 1;
    while i < args.len() {
        let arg = args[i].to_string_lossy();
        if !arg.starts_with('-') {
            break;
        }
        i += 1;
        let mut value = || {
            let v = args.get(i).cloned().unwrap_or_else(|| usage(&format!("{arg} needs a value")));
            i += 1;
            v
        };
        let as_number = |v: OsString| -> f32 {
            v.to_string_lossy().parse().unwrap_or_else(|_| usage(&format!("{arg} needs a number")))
        };
        match &*arg {
            "--" => break,
            "-m" | "--mute" => o.mute = true,
            "-q" | "--hush" => o.hush = true,
            "-v" | "--volume" => o.volume = as_number(value()),
            "-w" | "--wait" => o.wait = as_number(value()),
            "--impatient" => o.speed = 10.0,
            "--render" => exit(render(Path::new(&value()))),
            "--ending" => {
                // Internal: hold starts itself like this so the last chord doesn't keep you.
                let ok = value() == "ok";
                let volume = as_number(value());
                audio::play(volume, move |sr| one_shot(music::ending(ok, sr)));
                exit(0)
            }
            "-h" | "--help" => {
                print!("{HELP}");
                exit(0)
            }
            "-V" | "--version" => {
                println!("hold {}", env!("CARGO_PKG_VERSION"));
                exit(0)
            }
            _ => usage(&format!("unknown option {arg}")),
        }
    }
    if i >= args.len() {
        eprint!("{HELP}");
        exit(2)
    }
    hold(&args[i..], i, o)
}

fn usage(problem: &str) -> ! {
    eprintln!("hold: {problem}. Try: hold --help");
    exit(2)
}

fn hold(cmd: &[OsString], at: usize, o: Options) -> ! {
    child::catch_hangup();
    let began = Instant::now();
    let spawned = child::command(cmd, at).and_then(|mut c| {
        c.spawn().map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => Refused::NotFound,
            _ => Refused::Other(e),
        })
    });
    let mut child = match spawned {
        Ok(c) => c,
        Err(Refused::NotFound) => {
            eprintln!(
                "hold: the command you have dialled, '{}', is not in service (not found).",
                cmd[0].to_string_lossy()
            );
            if cfg!(windows) {
                eprintln!("      If it is built into your shell: hold powershell -c \"...\" or hold cmd /c \"...\"");
            }
            exit(127)
        }
        Err(Refused::Other(e)) => {
            eprintln!("hold: could not start '{}': {e}", cmd[0].to_string_lossy());
            exit(126)
        }
    };
    child::started(&child);

    let ci = std::env::var_os("CI").is_some_and(|v| !v.is_empty() && v != "false" && v != "0");
    let ssh = std::env::var_os("SSH_CONNECTION").is_some();
    // Over SSH the loudspeaker is in another building.
    let music = !(ci || ssh || o.mute || o.volume <= 0.0);
    let talk = !(ci || o.hush) && term::can_speak();
    // Even steps on the dial should sound like even steps.
    let volume = (o.volume.clamp(0.0, 100.0) / 100.0).powi(2);

    let name = nickname(cmd);
    let mood_now = move || Mood::after(began.elapsed().as_secs_f32() * o.speed);
    let picked_up = Arc::new(AtomicBool::new(false));
    // Locked while talking; true once the call is over.
    let over = Arc::new(Mutex::new(false));
    static CHIME: AtomicBool = AtomicBool::new(false);

    {
        let (picked_up, over, name) = (picked_up.clone(), over.clone(), name.clone());
        std::thread::spawn(move || {
            std::thread::sleep(Duration::try_from_secs_f32(o.wait).unwrap_or(Duration::ZERO));
            if STOP.load(Relaxed) {
                return;
            }
            picked_up.store(true, Relaxed);
            let seed = std::time::UNIX_EPOCH.elapsed().map_or(1, |t| t.subsec_nanos());
            if music {
                std::thread::spawn(move || {
                    audio::play(volume, |sr| {
                        let mut band = Band::new(sr, seed, (seed % 5) as i32 - 2);
                        Box::new(move |out| {
                            if CHIME.swap(false, Relaxed) {
                                band.chime();
                            }
                            band.render(out, mood_now());
                            true
                        })
                    })
                });
            }
            if !talk {
                return;
            }
            let mut script = lines::Script::new(seed);
            loop {
                let mood = mood_now();
                {
                    let over = over.lock().unwrap();
                    if *over || STOP.load(Relaxed) {
                        return;
                    }
                    let waited = began.elapsed().as_secs_f32() * o.speed;
                    CHIME.store(true, Relaxed);
                    term::say(&lines::fill(script.next(mood), &name, waited as u64, 0));
                }
                let pause = lines::Script::pause(mood, began.elapsed().as_secs_f32() * o.speed);
                std::thread::sleep(Duration::from_secs_f32((pause / o.speed).max(3.0)));
            }
        });
    }

    let status = match child.wait() {
        Ok(s) => s,
        Err(_) => exit(1),
    };

    let was_playing = PLAYING.load(Relaxed);
    let hung_up = HUNG_UP.load(Relaxed);
    STOP.store(true, Relaxed);
    let mut over = over.lock().unwrap_or_else(|e| e.into_inner());
    *over = true;
    if picked_up.load(Relaxed) {
        if was_playing && !hung_up {
            play_ending(status.success(), volume);
        }
        if talk {
            let code = (!hung_up).then(|| status.code().unwrap_or(-1));
            let line = lines::goodbye(code, mood_now());
            let waited = began.elapsed().as_secs_f32() * o.speed;
            term::say(&lines::fill(line, &name, waited as u64, code.unwrap_or(0)));
        }
        if was_playing {
            // Long enough for the music to fade instead of clicking off.
            std::thread::sleep(Duration::from_millis(50));
        }
    }
    child::leave(status)
}

/// The last chord gets its own process, so your prompt comes back straight away.
fn play_ending(ok: bool, volume: f32) {
    let Ok(me) = std::env::current_exe() else { return };
    let mut c = Command::new(me);
    c.arg("--ending").arg(if ok { "ok" } else { "sorry" }).arg(volume.to_string());
    c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    child::detach(&mut c);
    let _ = c.spawn();
}

fn one_shot(sound: Vec<f32>) -> audio::Source {
    let mut at = 0;
    Box::new(move |out| {
        let n = out.len().min(sound.len() - at);
        out[..n].copy_from_slice(&sound[at..at + n]);
        out[n..].fill(0.0);
        at += n;
        at < sound.len()
    })
}

/// `C:\bin\cargo.exe build --release` is "cargo build" to its friends.
fn nickname(cmd: &[OsString]) -> String {
    let stem = Path::new(&cmd[0]).file_stem().unwrap_or(&cmd[0]).to_string_lossy();
    let mut name: String = stem.chars().filter(|c| !c.is_control()).take(24).collect();
    if let Some(sub) = cmd.get(1).map(|s| s.to_string_lossy()) {
        // Only an ordinary word: file names and flags make for clumsy conversation.
        if (2..=12).contains(&sub.len()) && sub.chars().all(|c| c.is_ascii_lowercase() || c == '-') && !sub.starts_with('-') {
            name = format!("{name} {sub}");
        }
    }
    name
}

/// Writes the soundtrack to WAV files, for people who want to judge it.
fn render(dir: &Path) -> i32 {
    const SR: f32 = 44100.0;
    let tune = |mood: Mood, secs: f32| {
        let mut out = vec![0.0; (SR * secs) as usize * 2];
        let mut band = Band::new(SR, 7, 0);
        band.render(&mut out, mood);
        let fade = SR as usize * 2 * 2;
        let len = out.len();
        for (i, s) in out[len - fade..].iter_mut().enumerate() {
            *s *= 1.0 - i as f32 / fade as f32;
        }
        out
    };
    let files = [
        ("1-calm", tune(Mood::Calm, 42.0)),
        ("2-restless", tune(Mood::Restless, 30.0)),
        ("3-desperate", tune(Mood::Desperate, 40.0)),
        ("4-delirious", tune(Mood::Delirious, 40.0)),
        ("5-success", music::ending(true, SR)),
        ("6-failure", music::ending(false, SR)),
    ];
    for (name, sound) in files {
        let path = dir.join(name).with_extension("wav");
        if let Err(e) = std::fs::create_dir_all(dir).and_then(|_| write_wav(&path, &sound, SR as u32)) {
            eprintln!("hold: could not write {}: {e}", path.display());
            return 1;
        }
        println!("{}", path.display());
    }
    0
}

fn write_wav(path: &Path, sound: &[f32], rate: u32) -> std::io::Result<()> {
    let size = sound.len() as u32 * 2;
    let mut b = Vec::with_capacity(size as usize + 44);
    b.extend(b"RIFF");
    b.extend((36 + size).to_le_bytes());
    b.extend(b"WAVEfmt ");
    b.extend(16u32.to_le_bytes());
    b.extend(1u16.to_le_bytes());
    b.extend(2u16.to_le_bytes());
    b.extend(rate.to_le_bytes());
    b.extend((rate * 4).to_le_bytes());
    b.extend(4u16.to_le_bytes());
    b.extend(16u16.to_le_bytes());
    b.extend(b"data");
    b.extend(size.to_le_bytes());
    b.extend(sound.iter().flat_map(|s| ((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes()));
    std::fs::write(path, b)
}
