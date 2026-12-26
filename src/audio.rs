//! Getting samples to a loudspeaker, or quietly giving up.

use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

/// Shared with the signal handler, so that hanging up is immediate.
pub static STOP: AtomicBool = AtomicBool::new(false);
/// Set once a loudspeaker has really been found.
pub static PLAYING: AtomicBool = AtomicBool::new(false);

/// Fills an interleaved stereo buffer; returns false when it has nothing more to play.
pub type Source = Box<dyn FnMut(&mut [f32]) -> bool>;

/// Plays until the source ends or `STOP` is set. Blocks. Any problem means silence.
#[cfg(any(windows, target_os = "macos"))]
pub fn play(volume: f32, make: impl FnOnce(f32) -> Source) -> Option<()> {
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    use cpal::{Device, FromSample, SampleFormat, SizedSample, Stream, StreamConfig};
    use std::collections::VecDeque;
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    type Ring = Arc<Mutex<VecDeque<f32>>>;

    fn open<T: SizedSample + FromSample<f32>>(d: &Device, c: StreamConfig, ring: Ring, volume: f32) -> Option<Stream> {
        let channels = c.channels as usize;
        let fade = 1.0 / (c.sample_rate as f32 * 0.03);
        let mut gain = 1.0f32;
        d.build_output_stream(
            c,
            move |data: &mut [T], _: &cpal::OutputCallbackInfo| {
                let mut ring = ring.lock().unwrap();
                for frame in data.chunks_mut(channels) {
                    let l = ring.pop_front().unwrap_or(0.0);
                    let r = ring.pop_front().unwrap_or(0.0);
                    if STOP.load(Relaxed) {
                        gain = (gain - fade).max(0.0);
                    }
                    let g = gain * volume;
                    if channels == 1 {
                        frame[0] = T::from_sample((l + r) * 0.5 * g);
                        continue;
                    }
                    for (i, s) in frame.iter_mut().enumerate() {
                        *s = T::from_sample(match i {
                            0 => l * g,
                            1 => r * g,
                            _ => 0.0,
                        });
                    }
                }
            },
            |_| {},
            None,
        )
        .ok()
    }

    let device = cpal::default_host().default_output_device()?;
    let config = device.default_output_config().ok()?;
    let (format, config) = (config.sample_format(), StreamConfig::from(config));
    let ring: Ring = Arc::default();
    let r = ring.clone();
    let stream = match format {
        SampleFormat::F32 => open::<f32>(&device, config, r, volume),
        SampleFormat::I16 => open::<i16>(&device, config, r, volume),
        SampleFormat::I32 => open::<i32>(&device, config, r, volume),
        SampleFormat::U8 => open::<u8>(&device, config, r, volume),
        _ => None,
    }?;

    // Render well ahead: the machine is presumably busy, that's why we're here.
    let rate = config.sample_rate as usize;
    let mut source = make(rate as f32);
    let mut chunk = vec![0.0; 1024];
    let mut more = true;
    let mut started = false;
    while !STOP.load(Relaxed) {
        let queued = ring.lock().unwrap().len();
        if more && queued < rate * 2 * 3 / 10 {
            more = source(&mut chunk);
            ring.lock().unwrap().extend(&chunk);
            continue;
        }
        if !started {
            stream.play().ok()?;
            PLAYING.store(true, Relaxed);
            started = true;
        }
        if !more && queued == 0 {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    std::thread::sleep(Duration::from_millis(80));
    Some(())
}

/// On Linux, borrow whichever sound player is installed. Linking to ALSA would make
/// `hold` refuse to start on machines without it, and that's the one thing it may not do.
#[cfg(not(any(windows, target_os = "macos")))]
pub fn play(volume: f32, make: impl FnOnce(f32) -> Source) -> Option<()> {
    use std::io::Write;
    use std::os::unix::process::CommandExt;
    use std::process::{Command, Stdio};

    let players: [&[&str]; 2] = [
        &["pacat", "--raw", "--format=s16le", "--rate=44100", "--channels=2", "--latency-msec=150"],
        &["aplay", "-q", "-t", "raw", "-f", "S16_LE", "-r", "44100", "-c", "2", "-B", "150000", "-"],
    ];
    let mut source = make(44100.0);
    let mut chunk = vec![0.0; 1024];
    for player in players {
        let Ok(mut p) = Command::new(player[0])
            .args(&player[1..])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .process_group(0)
            .spawn()
        else {
            continue;
        };
        let mut pipe = p.stdin.take()?;
        let began = std::time::Instant::now();
        let mut written = 0u64;
        loop {
            if STOP.load(Relaxed) {
                let _ = p.kill();
                let _ = p.wait();
                return Some(());
            }
            let more = source(&mut chunk);
            let bytes: Vec<u8> =
                chunk.iter().flat_map(|s| ((s * volume * 32767.0) as i16).to_le_bytes()).collect();
            if pipe.write_all(&bytes).is_err() {
                break; // No sound server behind this one; try the next.
            }
            written += 512;
            if !more {
                drop(pipe);
                let _ = p.wait();
                return Some(());
            }
            // Stay about 0.3 s ahead rather than filling the pipe.
            let ahead = written as f64 / 44100.0 - began.elapsed().as_secs_f64();
            if ahead > 0.3 {
                PLAYING.store(true, Relaxed);
                std::thread::sleep(std::time::Duration::from_secs_f64(ahead - 0.28));
            }
        }
        PLAYING.store(false, Relaxed);
        let _ = p.wait();
    }
    None
}
