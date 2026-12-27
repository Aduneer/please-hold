<p align="center">
  <img src="img/hero.svg" width="880" alt="A red desk phone plays music beside a terminal running hold cargo build. Please hold. Do not press 1. There is no 1. Nine minutes later: It finished! The pianist is crying!">
</p>

<h1 align="center">Please Hold</h1>

<p align="center">
  <b>Hold music for slow commands.</b><br>
  Your build is important to us. You are number 1 in the queue.
</p>

https://github.com/user-attachments/assets/a099576f-d8bd-4bc7-ac1c-45f1be204620

<p align="center">
  <sub>Our advert. Sound on. The kazoo paid for it.</sub>
</p>

---

Put `hold` in front of anything slow:

```
hold cargo build
```

A small band plays until it's done, and somebody comes on the line now and then to thank you for your patience.

<p align="center">
  <img src="img/demo.svg" width="880" alt="A terminal runs hold --impatient ./build.sh. The build fetches left-pad, then the 1,203 things left-pad needs. In between, the voice on the line says: You are number 1 in the queue. Then: You are now number 2 in the queue, we don't know either. Your patience is escalated to a supervisor. The band goes from a pleasant bossa to a minor key, the build has been linking for a while, and the voice gives up pretending: We only have the one song. We lied about the queue. There was never a queue. Please don't hang up. Then: It finished! After 5m 57s! The pianist is crying!"><br>
  <sub>A real call, the best of 400. <code>--impatient</code> makes the minutes ten times shorter; the recording itself isn't sped up. <a href="img/demo.py">Call again</a>.</sub>
</p>

## The longer you wait, the worse they cope

| You've waited | The band | The voice on the line |
|---|---|---|
| **2 seconds** | plays a pleasant little bossa · [listen](samples/1-calm.mp3) | *"This call may be recorded for training purposes. Nobody has been trained."* |
| **1 minute** | has noticed the clock · [listen](samples/2-restless.mp3) | *"You are now number 2 in the queue. We don't know either."* |
| **3 minutes** | goes minor, faster, and up a key every four bars · [listen](samples/3-desperate.mp3) | *"We lied about the queue. There was never a queue."* |
| **10 minutes** | has gone home, except for the kazoo · [listen](samples/4-delirious.mp3) | *"The new hires think you're a myth."* |

And then, finally:

- **It worked:** a [proud chord](samples/5-success.mp3).
- **It failed:** a [sad trombone](samples/6-failure.mp3), and then they hang up on you.
- **You pressed Ctrl+C:** *"You hung up after 4m 10s. We'll tell the band."*

No time to wait for your music? `hold --impatient` loses hope ten times faster.

## Install

You need [Rust](https://rustup.rs). Then:

```
cargo install --git https://github.com/Aduneer/please-hold
```

| | |
|---|---|
| **Windows 11** | works in PowerShell and Git Bash |
| **Linux** | works; needs `pacat` or `aplay` for the sound |
| **macOS** | should work, but nobody has picked up yet |

## Menu options

Please listen carefully. They go before the command.

| Press | For |
|---|---|
| `-m`, `--mute` | no music, just the announcements |
| `-q`, `--hush` | no announcements, just the music |
| `-v`, `--volume 30` | quieter or louder, 0 to 100 (normally 50) |
| `-w`, `--wait 10` | seconds before the music starts (normally 2) |
| `--impatient` | despair, sooner |

To make a choice permanent, set `HOLD_MUTE=1`, `HOLD_HUSH=1`, `HOLD_VOLUME=30` or `HOLD_WAIT=10`.

## The joke stays out of your way

- **Your command doesn't notice.** Its output, colours, prompts, input and exit code are its own.
- **Pipes and files stay clean.** Announcements only ever go to a terminal, squeezed in above the line being written.
- **It knows when to shut up.** Nothing is said during a password prompt or a full-screen program.
- **Quick commands stay quiet.** Done within 2 seconds? You never hear from us.
- **Ctrl+C stops everything**, music included.
- **No loudspeaker, no fuss.** On CI (`CI` is set) and over SSH there's no music, and CI gets no announcements either.

<details>
<summary><b>"The command you have dialled is not in service"</b></summary>

`hold` can't see things that only exist inside your shell, such as aliases. Wrap those:

```
hold powershell -c "..."
hold bash -c "..."
```

</details>

## The band

One original 16-bar tune, worked out note by note by a small synthesiser. No recordings, no samples, and nobody was put on hold to make it.

- [src/music.rs](src/music.rs) is the score.
- [src/synth.rs](src/synth.rs) is the orchestra.
- [src/lines.rs](src/lines.rs) is everything they say. New excuses go there.

`hold --render some-folder` writes the music to WAV files.

## License

[MIT](LICENSE). Your rights are important to us.
