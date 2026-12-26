# Please Hold

**Your build is important to us. You are number 1 in the queue.**

Put `hold` in front of any slow command and it plays hold music until the command is done.

```
hold cargo build
```

```
   Compiling please-hold v0.1.0
♪ Your cargo build is important to us. You are number 1 in the queue.
♪ This call may be recorded for training purposes. Nobody has been trained.
♪ You are now number 2 in the queue. We don't know either.
    Finished `release` profile [optimized] target(s) in 1m 14s
♪ Thank you for holding. Your cargo build finished after 1m 14s, and we never doubted it.
```

The longer it takes, the worse everybody copes:

| after | the band |
|---|---|
| 2 seconds | a pleasant little bossa |
| 1 minute | has noticed the clock |
| 3 minutes | plays it in minor, faster, one key higher every four bars |
| 10 minutes | has gone home, except for the kazoo |

If the command works you get a proud chord. If it fails you get a trombone, and then they hang up on you.
To hear it all without waiting, open [samples](samples).

## Install

With [Rust](https://rustup.rs) installed, in this folder:

```
cargo install --path .
```

Tried on Windows 11 (PowerShell and Git Bash) and Linux (needs `pacat` or `aplay` for sound).
macOS should work, but nobody has tried it yet.

## Options

They go before the command.

| | |
|---|---|
| `-m`, `--mute` | no music, just the announcements |
| `-q`, `--hush` | no announcements, just the music |
| `-v`, `--volume 30` | quieter or louder, 0 to 100 (normally 50) |
| `-w`, `--wait 10` | seconds before the music starts (normally 2) |
| `--impatient` | lose hope ten times faster |

To make a choice permanent, set `HOLD_MUTE=1`, `HOLD_HUSH=1`, `HOLD_VOLUME=30` or `HOLD_WAIT=10`.

## What it doesn't touch

- The command gets the real terminal: its output, colours, prompts, input and exit code are its own.
- Announcements only go to a terminal, never into a pipe or a file. They squeeze in above the
  line being written, and keep quiet while a password prompt or a full-screen program is open.
- Commands that finish within 2 seconds never hear from us.
- Ctrl+C stops the command and the music together.
- No loudspeaker, a CI machine (`CI` is set) or SSH: no music, no fuss.

`hold` can't see things that exist only inside your shell, such as aliases. Wrap those:
`hold powershell -c "..."` or `hold bash -c "..."`.

## The music

One original 16-bar tune, played by a small synthesiser in [src/synth.rs](src/synth.rs). No recordings,
no samples. The score is in [src/music.rs](src/music.rs) and the jokes are in [src/lines.rs](src/lines.rs).
`hold --render some-folder` writes the music to WAV files.
