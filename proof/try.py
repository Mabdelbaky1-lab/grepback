"""Runs the tour in a real terminal device with real keys: python3 -I proof/try.py REPOSITORY
It looks for what a person must see, and that nothing that is typed is run as a command."""
import fcntl, os, pty, re, select, struct, sys, termios, time
here = os.path.dirname(os.path.abspath(__file__)); trap = os.path.join(here, "..", "lab", "trap")
if os.path.exists(trap): os.remove(trap)
pid, fd = pty.fork()
if pid == 0:
    os.environ["TERM"] = "xterm-256color"; os.execv("/bin/bash", ["bash", os.path.join(here, "tour.command"), sys.argv[1]])
fcntl.ioctl(fd, termios.TIOCSWINSZ, struct.pack("HHHH", 45, 90, 0, 0))
out = b""
def read(until, most=20):
    """Reads until this text stands behind what was seen before."""
    global out
    start, end = len(out), time.time() + most
    while until not in out[start:] and time.time() < end:
        if select.select([fd], [], [], .1)[0]:
            try: out += os.read(fd, 65536)
            except OSError: return
for key in ["\n"] * 3: read(b"the next one"); os.write(fd, key.encode())
read(b"now you"); os.write(fd, b"\n"); read(b"$ grepback ")
for line in ["donwload\n", "`touch %s` $(id) *\n" % trap, "raise ValueError(\n", "\n"]: os.write(fd, line.encode()); read(b"$ grepback " if line != "\n" else b"someWord")
read(b"nothing says this", 5)  # to its end: the tour can only end when somebody has read its last letters
os.waitpid(pid, 0)
text = " ".join(re.sub(r"\x1b\[[0-9;]*[A-Za-z]", "", out.decode("utf-8", "replace")).split())
want = ["Gone 3 May 2026, 526 to 0", "Gone with 8a28e38", "No date: it is becoming more", "donwload was here for", "raise ValueError("]
# How many words are new since version 2.2 depends on the day on which the project was fetched.
missing = [w for w in want if w not in text] + ([] if re.search(r"Here for the first time: \d+ words", text) else ["Here for the first time: N words"]) + (["a typed line was run as a command"] if os.path.exists(trap) or "uid=" in text else [])
print("missing: " + ", ".join(missing) if missing else "%d things seen, nothing that was typed was run" % (len(want) + 1))
sys.exit(1 if missing else 0)
