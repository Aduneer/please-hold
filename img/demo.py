#!/usr/bin/env python3
"""Records the README's demo again. On Linux, or inside WSL:

    python3 img/demo.py            400 real calls at once, keeps the best one
    python3 img/demo.py --redraw   only draws demo.svg from demo.cast again

Every take is a real bash in a real terminal, running a real `hold --impatient`.
demo.cast is what came out of the best one, untouched, in asciinema's format.
Needs Rust and nothing else.
"""
import fcntl, json, os, pty, re, select, struct, subprocess, sys, tempfile, termios, threading, time
from html import escape
from pathlib import Path

IMG = Path(__file__).resolve().parent
CAST, SVG = IMG / "demo.cast", IMG / "demo.svg"
COLS, ROWS, TAKES = 76, 18, 400
COMMAND = "hold --impatient ./build.sh"

# What makes a take a good one: the queue should have a story. Points for each line heard.
STORY = {
    "You are number 1 in the queue": 100,
    "the only one in the queue": 100,
    "There was never a queue": 100,
    "escalated to a supervisor": 20,
    "the supervisor on hold": 20,
    "We only have the one song": 10,
    "Asking for the drummer": 10,
    "It gets very quiet here": 10,
}


def record(hold, folder):
    """One call, start to finish: [seconds, text] for everything the terminal received."""
    pid, tty = pty.fork()
    if pid == 0:
        os.chdir(folder)
        env = {"PATH": f"{hold.parent}:/usr/bin:/bin", "HOME": folder, "TERM": "xterm-256color",
               "LANG": "C.UTF-8", "PS1": "$ ", "HOLD_MUTE": "1"}  # 400 bands at once is too many
        os.execve("/bin/bash", ["bash", "--norc", "--noprofile"], env)
    fcntl.ioctl(tty, termios.TIOCSWINSZ, struct.pack("HHHH", ROWS, COLS, 0, 0))
    events, began, typed, seen = [], None, 0, ""
    while True:
        if select.select([tty], [], [], 0.005)[0]:
            text = os.read(tty, 65536).decode()
            began = began or time.time()
            events.append([time.time() - began, text])
            seen += text
        now = time.time() - (began or time.time())
        if typed < len(COMMAND) and now > 0.7 + typed * 0.05:
            os.write(tty, COMMAND[typed].encode())
            typed += 1
        elif typed == len(COMMAND) and now > 1.0 + typed * 0.05:
            os.write(tty, b"\r")
            typed += 1
        # A second after the prompt is back, we're done here.
        if "done" in seen and seen.endswith("$ ") and now > events[-1][0] + 1:
            break
    os.write(tty, b"exit\r")
    os.close(tty)
    os.waitpid(pid, 0)
    return began, events


def best_of(takes):
    target = Path(tempfile.gettempdir()) / "please-hold-demo"
    subprocess.run(["cargo", "build", "--release"], cwd=IMG.parent, check=True,
                   env={**os.environ, "CARGO_TARGET_DIR": str(target)})
    (target / "build.sh").write_text((IMG / "build.sh").read_text())
    (target / "build.sh").chmod(0o755)
    calls = []
    take = lambda: calls.append(record(target / "release" / "hold", str(target)))
    threads = [threading.Thread(target=take) for _ in range(takes)]
    for t in threads:
        t.start()
        time.sleep(0.02)
    for t in threads:
        t.join()
    score = lambda call: sum(p for line, p in STORY.items() if line in "".join(e[1] for e in call[1]))
    calls.sort(key=score, reverse=True)
    began, events = calls[0]
    head = {"version": 2, "width": COLS, "height": ROWS, "timestamp": began, "title": f"best of {len(calls)}"}
    with CAST.open("w", encoding="utf-8", newline="\n") as f:
        for row in [head] + [[round(t, 6), "o", text] for t, text in events]:
            f.write(json.dumps(row, ensure_ascii=False) + "\n")


class Screen:
    """As much of a terminal as this needs. Anything it doesn't know is an error, not a guess."""

    def __init__(self):
        self.rows = [[] for _ in range(ROWS)]
        self.x = self.y = 0
        self.ink, self.saved = "", None

    def feed(self, text):
        for esc, ch in re.findall(r"(\x1b\[[?\d;]*[A-Za-z]|\x1b[D78])|(.)", text, re.S):
            if esc in ("\x1bD", "\x1b[B") or ch == "\n":
                self.y += 1
                assert self.y < ROWS, "the demo no longer fits its window: raise ROWS"
            elif esc == "\x1b[A":
                self.y -= 1
            elif esc == "\x1b7":
                self.saved = self.x, self.y, self.ink
            elif esc == "\x1b8":
                self.x, self.y, self.ink = self.saved
            elif esc == "\x1b[K":
                del self.rows[self.y][self.x:]
            elif esc == "\x1b[L":
                self.rows.insert(self.y, [])
                self.rows.pop()
            elif esc in ("\x1b[0m", "\x1b[2m", "\x1b[36m"):
                self.ink = {"\x1b[0m": "", "\x1b[2m": "d", "\x1b[36m": "c"}[esc]
            elif esc.startswith("\x1b[?"):
                pass  # line wrapping and bracketed paste: nothing to see
            elif ch == "\r":
                self.x = 0
            elif ch >= " ":
                row = self.rows[self.y]
                row += [(" ", "")] * (self.x + 1 - len(row))
                row[self.x] = ch, self.ink
                self.x += 1
                assert self.x <= COLS, "a line is wider than the window: raise COLS"
            else:
                raise ValueError(f"unexpected {esc or ch!r}")

    def drawn(self):
        """Everything visible, as {(row, column, text, ink)}."""
        out = {(self.y, self.x, None, "k")}
        for y, row in enumerate(self.rows):
            x = 0
            for run in re.finditer(r"(.)\1*", "".join(ink or "-" for _, ink in row)):
                ink, text = run[1].strip("-"), "".join(c for c, _ in row[run.start():run.end()])
                # The note sits in its own box, because fonts disagree about its width.
                for part in re.finditer(r"♪|[^♪\s].*", text):
                    out.add((y, run.start() + part.start(), part[0].rstrip(), ink))
        return out


def draw():
    events = [json.loads(line) for line in CAST.read_text(encoding="utf-8").splitlines()][1:]
    enter = next(t for t, _, s in events if "\n" in s)
    pickup = next(t for t, _, s in events if "♪" in s)
    end = next(t for t, _, s in reversed(events) if "♪" in s)
    total = end + 8

    # What is on the screen from when until when.
    shows, since, screen = [], {}, Screen()
    for t, _, text in events:
        screen.feed(text)
        now = screen.drawn()
        for gone in since.keys() - now:
            shows.append((since.pop(gone), t, gone))
        for new in now - since.keys():
            since[new] = t
    shows += [(t, None, what) for what, t in since.items()]

    CW, RH, LEFT, TOP = 10.8, 22.4, 31, 58
    rules, body = [], []

    def show(a, b, svg):
        """Puts something on stage from a to b. Without animation you see how it ended."""
        n = f"s{len(body)}"
        rule = f"@keyframes {n}{{0%{{visibility:hidden}}{a / total:.4%}{{visibility:visible}}"
        rule += f"{b / total:.4%}{{visibility:hidden}}" if b else ""
        rules.append(f"{rule}}}.{n}{{animation:{n} {total:.2f}s step-end infinite{';visibility:hidden' if b else ''}}}")
        body.append(svg.replace("<", f'<g class="{n}"><', 1) + "</g>")

    for a, b, (y, x, text, ink) in sorted(shows, key=str):
        px, py = LEFT + x * CW, TOP + y * RH
        if text is None:
            if b is None or b - a > 0.02:
                show(a, b, f'<rect x="{px:.1f}" y="{py - 16:.1f}" width="10" height="20" fill="#fff4e6" opacity=".7"/>')
        elif text == "♪":
            show(a, b, f'<text class="c" x="{px:.1f}" y="{py:.1f}">♪</text>')
        else:
            show(a, b, f'<text class="{ink}" x="{px:.1f}" y="{py:.1f}" textLength="{len(text) * CW:.1f}" '
                       f'lengthAdjust="spacingAndGlyphs" xml:space="preserve">{escape(text)}</text>')

    # Subtitles for the band, when you'd hear it: moods turn at 6 and 18 impatient seconds
    # (see Mood::after), but the band is polite enough to finish its bar first.
    cues = [(pickup, "a pleasant little bossa"), (enter + 7, "the band has noticed the clock"),
            (enter + 19.7, "minor key. faster. up a key."), (end, "one proud chord")]
    for (a, text), b in zip(cues, [c[0] for c in cues[1:]] + [None]):
        show(a, b, f'<text class="b" x="74" y="479">[ {text} ]</text>')
    waited = re.search(r"After ([\dms ]+)!", "".join(e[2] for e in events))[1]
    ticks = [(0, "0m 00s")] + [(enter + s, f"{s * 10 // 60}m {s * 10 % 60:02}s") for s in range(1, int(end - enter) + 1)] + [(end, waited)]
    for (a, text), b in zip(ticks, [t[0] for t in ticks[1:]] + [None]):
        show(a, b, f'<text class="t" x="808" y="478.5">{text}</text>')

    # The phone jumps whenever somebody comes on the line.
    rings = "".join(f"{(t + d) / total:.3%}{{transform:rotate({r}deg)}}" for t, _, s in events if "♪" in s
                    for d, r in [(0, 0), (.06, -9), (.14, 9), (.22, -9), (.3, 9), (.38, -5), (.46, 0)])
    SVG.write_text(f"""<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 880 495" role="img" aria-label="A recorded run of {COMMAND}">
<style>
text{{font-family:ui-monospace,SFMono-Regular,Menlo,"Cascadia Mono",Consolas,"DejaVu Sans Mono",monospace;font-size:18px;font-variant-ligatures:none;fill:#fff4e6}}
.d{{fill:#b3a09b}}.c{{fill:#63e6dc}}.b{{font-size:17px;font-weight:700}}.t{{font-size:17px;font-weight:700;fill:#1f2a12;text-anchor:middle}}.i{{font-size:12px;text-anchor:end}}
.r{{transform-origin:43px 473px;animation:r {total:.2f}s infinite}}@keyframes r{{0%{{transform:none}}{rings}100%{{transform:none}}}}
{chr(10).join(rules)}
@media(prefers-reduced-motion:reduce){{*{{animation:none!important}}}}
</style>
<rect width="880" height="495" rx="20" fill="#d7352b"/>
<rect x="14" y="16" width="852" height="434" rx="12" fill="#8d1a14"/><rect x="14" y="12" width="852" height="434" rx="12" fill="#2a1512"/>
<circle cx="34" cy="27" r="5" fill="#f4574b"/><circle cx="50" cy="27" r="5" fill="#ffd23f"/><circle cx="66" cy="27" r="5" fill="#fff4e6"/>
<g class="r"><path d="M24 476Q23 463 34 463H52Q63 463 62 476Q62 480 58 480H54Q50 480 50 475Q50 472 47 472H39Q36 472 36 475Q36 480 32 480H28Q24 480 24 476Z" fill="#fff4e6"/></g>
<text class="i" x="742" y="477">on hold, in impatient minutes</text><rect x="750" y="460" width="116" height="26" rx="6" fill="#c9d6a3"/>
{chr(10).join(body)}
</svg>
""", encoding="utf-8", newline="\n")
    print(f"{SVG.name}: {SVG.stat().st_size / 1024:.0f} KB, {total:.0f} s")


if "--redraw" not in sys.argv:
    best_of(TAKES)
draw()
