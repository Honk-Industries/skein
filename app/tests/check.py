#!/usr/bin/env python3
"""Tests the interface of the application in a real terminal (a private tmux server) with demo data,
and checks the content of the screen. `real.py` tests it together with the real engine.

usage: check.py [FILE ...]     real threads, from `skein show -j NAME`
"""
from concurrent.futures import ThreadPoolExecutor
import atexit, json, os, random, re, shutil, signal, subprocess, sys, tempfile, time, unicodedata

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.realpath(os.path.join(HERE, "../.."))
BIN = os.path.join(ROOT, "target/pretend/release/skein-pretend")
AS_WRITTEN = "d9f36e4"  # The commit that the long demo conversation refers to.


def room():
    """One directory for all files of this run and its processes, and one for tmux sockets.

    The socket paths must be short. Both directories are deleted at the end, unless the run is killed.
    """
    ours, sockets = tempfile.mkdtemp(prefix="skein-check-"), tempfile.mkdtemp(prefix="sk-", dir="/tmp")
    os.environ["TMPDIR"] = tempfile.tempdir = ours
    os.environ["TMUX_TMPDIR"] = sockets
    # The user's editor, locale, theme, and color/terminal overrides must not affect isolated tests.
    for key in (
        "VISUAL",
        "EDITOR",
        "NO_COLOR",
        "SKEIN_ASCII",
        "COLORTERM",
        "COLORFGBG",
        "SKEIN_THEME",
        "SKEIN_GOOSE",
        "LC_ALL",
        "LC_CTYPE",
    ):
        os.environ.pop(key, None)
    if os.environ.get("TERM") in (None, "", "dumb"):
        os.environ["TERM"] = "xterm-256color"

    def clear():
        for d, _, names in os.walk(sockets):
            for n in names:
                subprocess.run(["tmux", "-S", os.path.join(d, n), "kill-server"], capture_output=True)
        for d in (ours, sockets):
            shutil.rmtree(d, ignore_errors=True)

    atexit.register(clear)
    # Trigger atexit cleanup on SIGTERM as well so tmux servers and temp dirs are removed.
    signal.signal(signal.SIGTERM, lambda *_: sys.exit(128 + signal.SIGTERM))


room()
FILES = os.path.realpath(tempfile.mkdtemp(prefix="files-"))
passed = 0
failed = []


def files():
    """The files to which the demo conversation refers, at the commit for which it was written."""
    tar = subprocess.run(["git", "-C", ROOT, "archive", AS_WRITTEN], capture_output=True, check=True).stdout
    subprocess.run(["tar", "-x", "-C", FILES], input=tar, check=True)
    os.mkdir(FILES + "/.git")


def ok(name, cond, detail=""):
    global passed
    print(("ok    " if cond else "FAIL  ") + name)
    if cond:
        passed += 1
    else:
        failed.append(name)
        if detail:
            print("      " + str(detail).replace("\n", "\n      ")[:3000])


def told(records):
    """Expand abbreviated records to the event lines printed by `skein show -j NAME`.

    Events are left unchanged.
    """
    out, model = [], None
    for r in records:
        e = r.get("effect", {})
        o = r.get("outcome", {})
        if "event" in r:
            out.append(r)
        elif r["kind"] == "open":
            out.append({"event": "began", "role": None})
        elif r["kind"] == "say":
            out.append({"event": "said", "text": r["text"]})
        elif e.get("effect") == "model":
            now = (e["params"]["model"], e["base_url"])
            if now != model:
                out.append({"event": "model", "model": now[0], "base_url": now[1]})
            model = now
            out.append({"event": "request", "id": r["id"], "payer": "not_recorded"})
        elif e.get("effect") == "tool":
            args = json.loads(e["function"]["arguments"])
            out.append({"event": "tool", "id": r["id"], "name": e["function"]["name"], "argument": args.get("command") or args.get("path")})
        elif o["outcome"] == "model":
            bill = o["billing"]
            cost = {"kind": bill["status"], **({"picos": bill["cost_picos"]} if "cost_picos" in bill else {})}
            out += [{"event": "reply", "id": r["id"], "ms": r["duration_ms"], "text": o["text"], "cost": cost}, {"event": "finished"}]
        else:
            c = json.loads(o["content"])
            text = next((c[k] for k in ("output", "content", "stdout") if k in c), "")
            cut = max(c.get("file_size", 0) - c.get("bytes_read", 0), 1) if c.get("truncated") else 0
            end = o["error"] or (f"exit {c['exit_code']}" if "exit_code" in c else "ok")
            out.append({"event": "tool_end", "id": r["id"], "ms": r["duration_ms"], "ok": not o["error"] and not c.get("exit_code"), "end": end, "output": text, "omitted_bytes": cut})
    return "".join(json.dumps({"v": 2, "thread": "0" * 32, **e}) + "\n" for e in out)


def keep(file, records):
    with open(file, "w") as f:
        f.write(told(records))


class T:
    """One instance of the application in its own terminal, with its own demo data."""

    def __init__(self, w=90, h=28, args="", env="", shell=False, home=False):
        self.dir = tempfile.mkdtemp(prefix="skein-check-")
        self.env = {**os.environ, "SKEIN_PRETEND_DIR": self.dir + "/w", "SKEIN_PRETEND_FILES": FILES, "LANG": "en_US.UTF-8", "SKEIN_BELL": "0"}
        # Never use the user's home directory: dismissing the goose is stored there.
        for k in ("HOME", "TMPDIR"):
            self.env[k] = f"{self.dir}/{k}"
            os.mkdir(self.env[k])
        if home:
            # The directory that the application uses by default.
            del self.env["SKEIN_PRETEND_DIR"]
        self.start(w, h, args, env, shell)

    def start(self, w, h, args="", env="", shell=False):
        self.sock = f"skein-check-{random.randrange(10**9)}"
        cmd = "exec bash --norc -i" if shell else f"{env} {BIN} {args}; echo EXIT $?; exec cat"
        subprocess.run(["tmux", "-L", self.sock, "-f", "/dev/null", "new-session", "-d", "-s", "t", "-x", str(w), "-y", str(h), cmd], env=self.env, cwd=FILES, check=True)
        self.tmux("set", "-g", "history-limit", "50000")
        time.sleep(0.4)

    def tmux(self, *a):
        return subprocess.run(["tmux", "-L", self.sock, *a], capture_output=True, text=True).stdout

    def cli(self, *a):
        r = subprocess.run([BIN, *a], env=self.env, cwd=FILES, capture_output=True, text=True, stdin=subprocess.DEVNULL)
        return r.returncode, r.stdout + r.stderr

    def code(self, name):
        found = re.search(r"NUMBER (\w+)", self.cli("answer", name)[1])
        return found[1] if found else ""

    def key(self, *keys, wait=0.15):
        for k in keys:
            self.tmux("send-keys", "-t", "t", k)
            time.sleep(0.03)
        time.sleep(wait)

    def on_page(self):
        """Whether a page has the keyboard focus.

        If it does, the cursor is at the selection, not in the input line.
        """
        return self.tmux("display-message", "-p", "-t", "t", "#{alternate_on} #{cursor_x}").split() == ["1", "0"]

    def type(self, text, wait=0.15):
        # Enter a command in any place: on a page, `/` starts a search and `:` starts a command.
        if text.startswith("/") and self.on_page():
            text = ":" + text[1:]
        self.tmux("send-keys", "-t", "t", "-l", "--", text)
        time.sleep(wait)

    def paste(self, text):
        subprocess.run(["tmux", "-L", self.sock, "load-buffer", "-"], input=text, text=True)
        self.tmux("paste-buffer", "-p", "-r", "-t", "t")
        time.sleep(0.2)

    def size(self, w, h, expect=None):
        self.tmux("resize-window", "-t", "t", "-x", str(w), "-y", str(h))
        if callable(expect):
            end = time.time() + 15
            while time.time() < end:
                if expect(self.screen()):
                    return
                time.sleep(0.05)
        elif expect is not None:
            self.until(expect)
        else:
            time.sleep(0.2)

    def screen(self):
        return self.tmux("capture-pane", "-p", "-t", "t").rstrip("\n")

    def history(self):
        return self.tmux("capture-pane", "-p", "-S", "-", "-t", "t").rstrip("\n")

    def settled(self):
        """The screen once it has remained unchanged briefly, even on a busy machine."""
        was, since, end = self.screen(), time.time(), time.time() + 10
        while time.time() < end and time.time() - since < 0.4:
            time.sleep(0.05)
            now = self.screen()
            if now != was:
                was, since = now, time.time()
        return was

    def until(self, pattern, seconds=15):
        end = time.time() + seconds
        while time.time() < end:
            s = self.screen()
            if re.search(pattern, s):
                return s
            time.sleep(0.05)
        return None

    def again(self, w=92, h=20, args="", env=""):
        """Quit and restart in the same directories."""
        self.key("C-d", wait=0.3)
        self.tmux("kill-server")
        self.start(w, h, args, env)
        self.until("What shall we do")
        time.sleep(1)

    def close(self):
        self.tmux("kill-server")
        shutil.rmtree(self.dir, ignore_errors=True)


CLOCK_TAIL = re.compile(r"\s+(?:(?:Sun|Mon|Tue|Wed|Thu|Fri|Sat) )?\d\d:\d\d$|\s+\d{4}-\d\d-\d\d$")


def conversation_text(history):
    """Non-empty scrollback lines with volatile trailing clock metadata removed."""
    out = []
    for line in body(history):
        if not line:
            continue
        cleaned = CLOCK_TAIL.sub("", line)
        if cleaned.startswith("── "):
            cleaned = re.sub(r" ─+$", "", cleaned)
        out.append(cleaned)
    return out


def body(history):
    """The scrollback: everything above the input line."""
    lines = [l.rstrip() for l in history.split("\n")]
    for i in range(len(lines) - 1, -1, -1):
        if lines[i].startswith(("% Say something to", "% Choose a number", "% What shall we do")):
            while i and lines[i - 1]:
                i -= 1  # Skip the status rows that describe what is happening right now.
            return lines[: i - 1]
    return lines


# DESIGN.md WORK-05
def paging():
    """The two input modes: a conversation accepts text, and a page interprets letters as keys."""
    def said(t):
        try:
            return [d for d in map(json.loads, open(t.dir + "/w/did.jsonl")) if d["do"] in ("tell", "start", "ask")]
        except FileNotFoundError:
            return []
    top = lambda t: t.screen().split("\n")[0]
    t = T(100, 30, "open exec-limit")
    t.key("C-b", wait=0.3)
    ok("Ctrl-B on an empty line opens the conversation as a page", t.on_page() and " above · " in t.screen(), t.screen())
    t.key("q", wait=0.3)
    t.key("PageUp", wait=0.3)
    ok("PageUp in a conversation opens its scrollable page", t.on_page() and " above · " in t.screen() and "i write" in t.screen(), t.screen())
    # The keys work as they do in a pager.
    for forth, back in (("Space", "b"), ("d", "u"), ("C-d", "C-u"), ("PageDown", "PageUp"), ("C-e", "C-y"), ("G", "g"), ("End", "Home")):
        t.key("g")
        t.key("d", "d")
        was = top(t)
        t.key(forth)
        there = top(t)
        t.key(back)
        ok(f"{forth} scrolls forward and {back} scrolls back", there != was and (back in ("g", "Home") or top(t) == was), (was, there, t.screen()))
    t.key("g", "/")
    t.type("ulimit")
    n = re.search(r"1 of (\d+)", t.screen())
    ok("/ searches while the query is typed", n and int(n[1]) > 2 and "ulimit" in t.screen().split("\n/ ")[0], t.screen())
    t.key("Escape")
    ok("Esc ends the search and restores the position", top(t) != "" and "n N next" not in t.screen() and "/ search" in t.screen(), t.screen())
    first = top(t)
    t.key("/")
    t.type("ulimit")
    t.key("Enter", "n", "n", "n")
    third = top(t)
    t.key("N", "N", "N")
    ok("Enter keeps the search position, and n and N move between matches", "n N next" in t.screen() and third != first and t.on_page(), (first, third, t.screen()))
    t.key("z")
    ok("an unassigned key on a page shows a hint and is not typed", "z has no function here." in t.screen() and "i write to the thread" in t.screen() and t.on_page(), t.screen())
    t.key("i")
    t.type("half a word")
    t.key("Escape")
    ok("i moves to the input line, and Esc returns to the page", t.on_page() and "EXIT" not in t.screen(), t.screen())
    t.key("M-BSpace", "M-d", "Tab", "C-w", "C-k")
    t.key("q")
    ok("q goes back and preserves the draft", re.search("(?m)^% half a word", t.screen()), t.screen())
    t.key("C-u")
    # In a conversation, nothing is sent accidentally.
    t.key("Escape", "Escape", "Escape")
    ok("Esc does not leave a conversation", "Say something to exec-limit" in t.screen() and "← goes to the list" in t.screen(), t.screen())
    t.type("a draft")
    t.key("C-p", wait=0.2)
    old = re.search("(?m)^% (.*)", t.screen())[1]
    t.key("C-p", "Down", "Down", wait=0.2)
    ok("Ctrl-P and Up recall earlier messages, and Down restores the draft", old != "a draft" and re.search("(?m)^% a draft$", t.screen()), (old, t.screen()))
    t.key("C-u", "C-r", wait=0.3)
    ok("Ctrl-R searches earlier messages", re.search("(?m)^› ", t.screen()) and "Esc closes" in t.screen(), t.screen())
    t.key("Escape")
    t.type("begun")
    t.key("C-r", wait=0.3)
    t.type(old[:6])
    t.key("Enter", wait=0.3)
    ok("Enter inserts the recalled message without sending it", "% " + old[:20] in t.screen() and not said(t), t.screen())
    t.key("Up", wait=0.2)
    ok("the draft is restored after a recalled message", re.search("(?m)^% begun$", t.screen()), t.screen())
    t.key("C-u")
    t.type("begun again")
    t.key("Up", "C-c", "Up", "Up", wait=0.2)
    ok("an edited draft survives recalling another message", re.search("(?m)^% begun again$", t.screen()), t.screen())
    t.key("C-u", "?", wait=0.3)
    ok("? on an empty line opens help", "Help ›" in t.screen() and "On this page" in t.screen(), t.screen())
    t.type("reverted", wait=0.2)
    ok("help is searched by typing", "No matches" in t.screen(), t.screen())
    t.key("C-u", wait=0.2)
    t.type("provider and billing", wait=0.3)
    ok("help also finds words in the descriptions", re.search(r"(?m)^› /model", t.screen()) and "/archive" not in t.screen(), t.screen())
    t.key("Enter", wait=0.3)
    ok("Enter in help writes the command without running it", re.search(r"(?m)^model for|^Model for|^% /model", t.screen()), t.screen())
    t.key("Escape", wait=0.3)
    t.key("C-u", "Left", wait=0.3)
    ok("← on an empty line opens the list", "Enter opens exec-limit" in t.screen() and t.on_page(), t.screen())
    # Filtering by name in the list works as it does in other menus.
    t.key("G", "g", "j", "j", "k", wait=0.2)
    ok("j and k move the selection in the list", re.search(r"(?m)^› . exec-limit", t.screen()), t.screen())
    t.key("Escape", wait=0.3)
    ok("Esc returns from the list to the previous conversation", "Say something to exec-limit" in t.screen(), t.screen())
    t.key("Left", wait=0.3)
    t.type("yes, delete it")
    t.key("Enter", wait=0.4)
    ok("text typed on a page is not sent", not said(t) and "EXIT" not in t.screen(), (said(t), t.screen()))
    t.close()
    t = T(100, 30, "desk")
    t.type(":cost")
    ok(": on a page begins a command", "% /cost" in t.screen(), t.screen())
    t.key("C-u", "Escape")
    t.key("n", wait=0.2)
    ok("n opens a new thread", "What shall we do" in t.screen(), t.screen())
    t.key("Left", "q", wait=0.4)
    ok("q in the list quits", "EXIT 0" in t.screen(), t.screen())
    t.close()
    t = T(100, 30, "open exec-limit")
    t.key("C-c")
    ok("the first Ctrl-C asks for a second one to quit", "Press Ctrl-C again to quit" in t.screen() and "EXIT" not in t.screen(), t.screen())
    time.sleep(2.2)
    t.key("C-c")
    ok("a second Ctrl-C after the timeout does not quit", "EXIT" not in t.screen(), t.screen())
    t.key("C-c", wait=0.4)
    ok("two Ctrl-C in quick succession quit", "EXIT 0" in t.screen(), t.screen())
    t.close()


def starting():
    """The landing screen resumes the previous thread; an explicit new thread stays blank."""
    t = T(100, 34, "")
    flat = lambda: " ".join(t.screen().split())
    s = t.until("Enter continues with ")
    ok(
        "on landing, the hint continues the previous thread and the status line offers to resume it",
        s is not None
        and "not sure about?" in s
        and "Resume " in flat()
        and "with Enter, or type to start" in flat()
        and "a new thread" not in flat(),
        t.screen(),
    )
    t.type("x")
    ok(
        "typing flips the hint and the status line to a new thread together",
        t.until("Enter starts this as a new thread") is not None
        and "continues with" not in flat()
        and "Resume " not in flat(),
        t.screen(),
    )
    t.key("C-u", wait=0.3)
    ok("clearing the line returns to the previous thread offer", t.until("Enter continues with ") is not None, t.screen())
    t.key("Right", wait=0.4)
    ok("→ on landing opens the previous thread", "Say something to " in t.screen(), t.screen())

    t.type("/new", wait=0.3)
    ok("/new alone offers to open a blank new thread", "Enter opens a new thread" in flat(), t.screen())
    t.key("Enter", wait=0.4)
    ok(
        "/new opens a blank new-thread composer",
        "What shall we do" in flat()
        and "Type a question to start a new thread" in flat()
        and "Resume " not in flat()
        and "Enter continues with " not in flat(),
        t.screen(),
    )
    t.key("Right", wait=0.3)
    ok("→ does nothing in an explicit new thread", "What shall we do" in flat() and "Say something to " not in t.screen(), t.screen())
    t.key("Enter", wait=0.4)
    ok(
        "empty Enter in an explicit new thread stays blank",
        "What shall we do" in flat()
        and "Type a question to start a new thread" in flat()
        and "Say something to " not in t.screen(),
        t.screen(),
    )
    t.close()

    t = T(100, 30, "desk")
    t.key("n", wait=0.3)
    ok(
        "n in the list opens a new-thread composer",
        "Type a question to start a new thread" in flat()
        and "not sure about?" not in t.screen()
        and "Resume " not in flat(),
        t.screen(),
    )
    t.key("Enter", wait=0.4)
    ok(
        "empty Enter in a new thread from the list never opens the previous thread",
        "What shall we do" in flat()
        and "Type a question to start a new thread" in flat()
        and "Say something to " not in t.screen()
        and "Enter continues with " not in flat(),
        t.screen(),
    )
    t.close()


def talking():
    t = T(90, 28, "open mock-flake")
    ok("an opened conversation shows its answer", "0 of 120" in t.screen(), t.screen())
    t.type("do more")
    t.key("Enter")
    ok("a sent message starts work", t.until(r"since \d\d:\d\d"))
    t.type("and this too")
    ok("the hint says when a message sent during work is read", "gets this before its next step" in t.screen(), t.screen())
    t.key("Tab")
    ok("Tab queues a message until the work is finished", re.search(r"(?m)^% and this too +when it is done · /unsend", t.screen()), t.screen())
    t.type("/unsend")
    t.key("Enter")
    s = t.screen()
    ok("/unsend returns queued messages to the input line", "· /unsend" not in s and "% and this too" in s, s)
    t.key("C-c")
    ok("Ctrl-C clears a draft without stopping work", "Cleared" in t.screen() and "stopped" not in t.screen(), t.screen())
    t.key("C-c")
    s = t.screen()
    ok("Ctrl-C on an empty line offers to stop work", "% /stop" in s and "Ctrl-C again, stops mock-flake" in s, s)
    t.key("C-c")
    ok("another key withdraws the offer to stop", "% /stop" not in t.screen(), t.screen())
    ok("work continues to its end after the offer is withdrawn", t.until(r"● .*\n\n%"), t.screen())
    t.type("once more")
    t.key("Enter")
    t.until("closest to|found nothing|You are asking")
    t.key("C-c", "Enter")
    ok("stopping takes effect within a second", t.until("You stopped it", 1), t.screen())
    ok("an interrupted response is marked as not stored", "the response was interrupted here. This text is not stored in the thread." in t.history(), t.history()[-900:])
    t.close()


def leaving():
    t = T(90, 28, "")
    t.type("count the stars")
    t.key("Enter")
    t.until(r"since \d\d:\d\d")
    t.key("C-d")
    ok("Ctrl-D quits and says which threads continue", t.until("without you") and "EXIT 0" in t.screen(), t.screen())
    time.sleep(1)
    code, out = t.cli("status")
    ok("work continues after the application has quit", "count-stars" in out and code == 3, out)
    procs = subprocess.run(["pgrep", "-f", t.dir], capture_output=True, text=True).stdout
    ok("no process remains after quitting", not procs.strip(), procs)
    code, out = t.cli("watch", "count-stars")
    ok("watch follows a thread to its end as text", code == 0 and "stand-in without a model" in out, out)
    t.close()


def deciding():
    t = T(80, 40, "open release-notes")
    ok("a question for the user is shown in full", "Cannot be undone" in t.screen() and "2  No" in t.screen(), t.screen())
    t.type("yes")
    ok("a question says that typed text does not answer it", "To decide, type a number" in t.screen(), t.screen())
    t.key("Enter")
    t.until("one of the numbers")
    ok("\"yes\" does not grant permission", "needs_you\": 3" in t.cli("status", "--json")[1].replace('":3', '": 3'), t.cli("status", "--json")[1])
    # All input in a single read, like a paste into a terminal without bracketed paste.
    t.tmux("send-keys", "-t", "t", "-H", "31", "0d")
    time.sleep(0.3)
    ok("a digit and Enter received together do not answer a question", "Not decided yet" in t.screen() and "Allowed" not in t.screen(), t.screen())
    t.key("Enter", wait=0.4)
    ok("a second Enter confirms the answer", t.until("Allowed: Reaches those two addresses"), t.screen())
    t.close()

    t = T(80, 40, "open photo-copy")
    t.type("1")
    t.cli("answer", "photo-copy", "3", t.code("photo-copy"))
    time.sleep(0.4)
    ok("a digit is ordinary text once the question was answered elsewhere", "Enter answers" not in t.screen(), t.screen())
    t.close()

    t = T(80, 20, "open release-notes")
    t.type("1")
    ok("a question that is partly out of view can't be answered", "shows the whole question again" in " ".join(t.screen().split()), t.screen())
    t.key("Enter", wait=0.3)
    ok("Enter scrolls back to the question and preserves the digit", "May I publish" in t.screen() and re.search(r"(?m)^% 1$", t.screen()) and "to the end first" in " ".join(t.screen().split()), t.screen())
    t.key("NPage", "NPage")
    ok("a question can be answered after it was shown in full", "Enter answers 1" in " ".join(t.screen().split()), t.screen())
    t.close()

    # The hint offers a decision only if the whole question is visible, whatever the window height.
    offered, wrong = 0, []
    for h in range(18, 36):
        t = T(80, h, "open release-notes")
        for keys in ("", "honk"):
            if keys:
                t.type("/honk")
                t.key("Enter", wait=0.3)
            t.type("1")
            screen = t.screen()
            if "Enter answers 1" in " ".join(screen.split()):
                offered += 1
                if "May I publish" not in screen or "2  No" not in screen or "when you stop it" not in screen:
                    wrong.append((h, keys, screen))
            t.key("BSpace")
        t.close()
    ok(f"heights 18 to 35: a question can be answered only if it was shown in full ({offered} offered)", offered > 5 and not wrong, wrong[:1])

    t = T(36, 16, "open heat-pumps/utility-rebate")
    t.type("2")
    t.key("Enter", wait=0.3)
    ok("a question can't be answered before its end was displayed", "Read it to the end first" in " ".join(t.screen().split()), t.screen())
    t.key("BSpace", "NPage", "NPage", "NPage", "NPage")
    t.type("2")
    ok("a question can be answered after its end was displayed", "Enter answers 2, No" in " ".join(t.screen().split()), t.screen())
    t.close()


def finding():
    t = T(100, 30, "desk")
    t.key("/")
    t.type("zebracrossing")
    before = t.screen()
    t.cli("tell", "exec-limit", "zebracrossing please")
    t.key("Enter", wait=0.5)
    ok("Enter does not open a search result that was not displayed", "No matches in threads" in before and "/search zebracrossing" in t.screen(), t.screen())
    t.key("Down", wait=0.3)
    ok("a displayed search result is named in the hint", "Enter opens exec-limit" in t.screen(), t.screen())
    t.key("Enter", wait=0.5)
    ok("Enter opens the displayed search result", "/search" not in t.screen() and "zebracrossing" in t.screen(), t.screen())
    t.close()


# DESIGN.md WORK-03
def refusing():
    t = T(90, 40, "open release-notes")
    t.type("/cost")
    t.key("Enter", "1", "i")
    t.type("1")
    ok("a question can't be answered from a page that does not show it", "Open it first" in t.screen(), t.screen())
    t.key("Enter", "Enter")
    ok("Enter on such a page leaves the question unanswered", "needs you" in t.cli("status")[1] and "release-notes  needs you" in t.cli("status")[1], t.cli("status")[1])
    code, out = t.cli("answer", "release-notes", "1")
    ok("the shell refuses to answer a question that was not read", code == 2 and "read the question first" in out, out)
    code, out = t.cli("answer", "release-notes", "1", "00000")
    ok("the shell refuses an answer with an invalid code", code == 2, out)
    seal = t.code("release-notes")
    for f in os.listdir(t.dir + "/w"):
        if f.startswith("shown-"):
            path = os.path.join(t.dir, "w", f)
            text = open(path).read()
            open(path, "w").write(text.replace("publish", "delete"))
            ok("the shell refuses the code of a different question text", t.cli("answer", "release-notes", "1", seal)[0] == 2, "")
            open(path, "w").write(text)
    code, out = t.cli("answer", "release-notes", "2", seal)
    ok("the shell accepts an answer with the code of the displayed text", code == 0 and "Decided: No" in out, out)
    code, out = t.cli("answer", "release-notes", "1", seal)
    ok("a question can't be answered twice", code == 2, out)
    # The next write fails. The terminal must still be restored.
    log = t.dir + "/w/did.jsonl"
    os.chmod(log, 0o400)
    t.key("C-u", "Escape", "Escape")
    t.type("hello")
    t.key("Enter", wait=0.5)
    ok("a storage error is shown and the draft is preserved", "Permission denied" in t.screen() and "hello" in t.screen() and "EXIT" not in t.screen(), t.screen())
    os.chmod(log, 0o600)
    with open(log, "a") as f:
        f.write('{"do":"stop","who":"heat-pumps"}\n')
    code, out = t.cli("status")
    ok("a damaged record is reported with its line number", code == 2 and re.search(r"line \d+: this record is damaged", out), out)
    t.close()


# DESIGN.md CMD-11
def hostile():
    """Model and command output that tries to control the terminal, at every width."""
    evil = "\x1b]2;owned\x07\n? forged\x1b]52;c;aGk=\x07\u202e\u061c"
    say = lambda model, text: [
        {"kind": "intent", "id": text, "effect": {"effect": "model", "base_url": "http://x", "params": {"model": model}}},
        {"kind": "receipt", "id": text, "duration_ms": 5, "outcome": {"outcome": "model", "text": text, "billing": {"status": "unknown", "reason": "x"}}}]
    tool = [{"kind": "intent", "id": "t", "effect": {"effect": "tool", "function": {"name": evil, "arguments": "{}"}}},
            {"kind": "receipt", "id": "t", "duration_ms": 5, "outcome": {"outcome": "tool", "ran": True, "error": evil, "content": json.dumps({"stdout": evil})}}]
    doc = [{"kind": "open"}, {"kind": "say", "text": evil}] + say("model-a", evil) + tool + say("model-b", "b")
    t = T(90, 30, shell=True)
    f = t.dir + "/evil.json"
    keep(f, doc)
    code, out = t.cli("read", f)
    ok("terminal control sequences in a thread are removed", code == 0 and not re.search(r"[\x00-\x09\x0b-\x1f\x7f\u202a-\u202e\u061c]", out), repr(out)[:600])
    ok("thread content can't imitate Skein's messages", not re.search(r"(?m)^\? forged", out), out)
    ok("a change of model within a thread is shown", "model-b" in out and "model-a" in out, out)
    # Wide characters at the end of a command in a narrow window, so that the terminal never has
    # to wrap a line itself.
    wide = [{**tool[0], "id": "w"}, {**tool[1], "id": "w", "outcome": {"outcome": "tool", "ran": True, "error": "? forged " * 7, "content": "{}"}}]
    keep(f, doc + wide)
    n = T(16, 24, f"real {f}")
    n.key("Enter", wait=0.5)
    joined = n.tmux("capture-pane", "-p", "-J", "-S", "-", "-t", "t").split("\n")
    joined = [l.rstrip() for l in joined]
    ok("16 columns: rows fit the terminal, and wrapped text can't imitate a mark", "forged" in "".join(joined) and max(map(len, joined)) <= 16 and not any(l.startswith("? f") for l in joined), "\n".join(joined))
    n.close()
    # As written by a model and as displayed: with color, without color, and in ASCII.
    keep(f, doc + say("m", "Set `a_name`, see [the notes](docs/notes.md) and [not a link](so).\n\n> Quoted.\n\n```sh\n# why\n    ls " + "long/" * 12 + "end\n```"))
    for env, tick, bar in ("", "", "│"), ("NO_COLOR=1", "`", "│"), ("SKEIN_ASCII=1", "", "|"):
        n = T(60, 34, f"real {f}", env=env)
        n.key("Enter", wait=0.5)
        screen, ansi = n.screen(), n.tmux("capture-pane", "-p", "-e", "-t", "t")
        ok(f"Markdown is rendered correctly: {env or 'in color'}", f"Set {tick}a_name{tick}, see the notes (docs/notes.md) and [not" in screen and f"  {bar} Quoted." in screen
           and "```" not in screen and re.search(r"\x1b\[[0-9;]*2m *# why", ansi) and ("38;5;66m" in ansi) == (not tick), ansi)
        ok("a long list item wraps with a hanging indent", re.search(r"(?m)^( +)ls (long/)+$\n^\1  (long/)+end$", screen), screen)
        n.close()
    odd = " ".join(["e\u0301" * 30, "\u4e2d" * 20, "\U0001f986" * 20, "\u2713\u0301" * 30, "a\u202e" * 30])
    keep(f, doc + say("m", odd))
    cols = lambda l: sum(0 if unicodedata.combining(c) else 2 if unicodedata.east_asian_width(c) in "WF" else 1 for c in l)
    for ascii in ("", "1"):
        out = subprocess.run([BIN, "read", f], env={**t.env, "COLUMNS": "24", "SKEIN_ASCII": ascii}, capture_output=True, text=True).stdout
        ok(f"wide, joined and replaced characters fit 24 columns{' in ASCII' if ascii else ''}", len(out) > 200 and max(map(cols, out.split("\n"))) <= 24, out)
    for what, line in [("different versions", {"v": 1, "event": "finished"}), ("an unknown event", {"event": "danced"}), ("unknown cost", {"event": "reply", "id": "z", "text": "", "cost": {"kind": "cheap"}}),
                       ("a sum left out", {"event": "reply", "id": "z", "text": "", "cost": {"kind": "settled"}}), ("a command without its end", {"event": "tool_end", "id": "t", "ok": True, "output": "", "omitted_bytes": 0})]:
        keep(f, doc + [line])
        code, out = t.cli("read", f)
        ok(f"{what} is rejected", code == 2 and "$" not in out, out)
    keep(f, [])
    code, out = t.cli("read", f)
    ok("an empty thread causes an error, not a crash", code == 2 and "nothing was said" in out, out)
    folder = tempfile.mkdtemp(prefix="skein-check-")
    os.mkdir(folder + "/.git")
    open(folder + "/big.rs", "w").write("x" * 2_000_001 + " unfindable\n")
    open(folder + "/small.rs", "w").write("fn main() {}\n")
    out = subprocess.run([BIN, "ask", "unfindable"], env=t.env, cwd=folder, capture_output=True, text=True).stdout
    ok("a file that is too large to search is reported", "through 1 file" in " ".join(out.split()) and "could not look into 1 file" in " ".join(out.split()), out)
    shutil.rmtree(folder)
    code, out = t.cli("ask", "src/exec.rs:999999 what")
    ok("a reference to a nonexistent line is reported", "there is no line 999999" in out, out)
    t.close()
    for w, h in [(5, 3), (15, 5), (17, 6), (24, 7)]:
        t = T(w, h, "")
        t.type("hi")
        t.key("Enter", "Left", "Right", "Enter", "Escape")
        alive = "EXIT" not in t.screen() and "panick" not in t.history()
        ok(f"{w}x{h}: the application does not crash", alive, t.history())
        t.close()


def goose():
    pixels = lambda t: bool(re.search("[▀▄█]", t.screen()))
    t = T(92, 20, "")
    ok("the goose appears", pixels(t), t.screen())
    t.close()
    t = T(92, 34, "open release-notes")
    ok("the goose is hidden while a question is shown", not pixels(t), t.screen())
    t.key("Left", "n")
    t.type("find the lock")
    t.key("Enter", wait=0.4)
    ok("the goose is visible while a thread is working", pixels(t), t.screen())
    t.type("/goose")
    t.key("Enter", wait=0.3)
    ok("the goose disappears when dismissed", not pixels(t), t.screen())
    t.close()
    t = T(100, 26, "")
    t.type("/dogs")
    t.key("Enter", wait=1.0)
    rows = lambda: sum(bool(re.search("[▀▄█]", l)) for l in t.screen().split("\n"))
    ok("Frank appears", rows() == 5, t.screen())
    time.sleep(20)
    a = t.screen()
    time.sleep(1.5)
    ok("the dogs settle and the screen stops redrawing", rows() >= 3 and t.screen() == a, t.screen())
    t.key("x", wait=0.3)
    ok("the dogs look up when the user returns", rows() == 5 and t.screen() != a, t.screen())
    time.sleep(4)
    a = t.screen()
    time.sleep(1)
    ok("the dogs settle again", t.screen() == a, t.screen())
    t.key("C-u")
    t.close()
    t = T(92, 20, "", env="SKEIN_GOOSE=0")
    ok("the dogs do not appear when disabled", not pixels(t), t.screen())
    t.close()
    t = T(92, 20, "", env="SKEIN_ASCII=1")
    ok("the goose is drawn in ASCII when Unicode is disabled", t.screen().isascii() and "##" in t.screen(), t.screen())
    t.close()


def dismissing():
    here = lambda t: bool(re.search("[▀▄█]", t.screen()))
    there = lambda t: "What shall we do" in t.screen()

    def say_goose(t):
        t.type("/goose")
        hint = t.screen()
        t.key("Enter", wait=0.4)
        return hint

    t = T(92, 20, home=True)
    ok("the goose is visible by default", there(t) and here(t), t.screen())
    ok("the /goose hint says how long she stays away", "away until you call her" in say_goose(t), t.screen())
    ok("/goose dismisses the goose", there(t) and not here(t), t.screen())
    t.again()
    ok("the goose stays dismissed after a restart", there(t) and not here(t), t.screen())
    t.cli("reset")
    t.again()
    ok("the goose stays dismissed on the next day", there(t) and not here(t), t.screen())
    shutil.rmtree(t.env["TMPDIR"])
    os.mkdir(t.env["TMPDIR"])
    t.again()
    ok("the goose stays dismissed after the temporary directory is emptied", there(t) and not here(t), t.screen())
    ok("the hint offers to call the goose back", "calls Gossamer back" in say_goose(t), t.screen())
    ok("/goose calls the goose back", here(t), t.screen())
    t.again()
    ok("the goose is still visible after a restart", there(t) and here(t), t.screen())
    t.again(env="SKEIN_GOOSE=0")
    ok("an environment variable hides the goose for one session", there(t) and not here(t), t.screen())
    t.again()
    ok("hiding the goose for one session is not stored", there(t) and here(t), t.screen())
    t.close()

    t = T(92, 20)
    say_goose(t)
    shutil.rmtree(t.env["SKEIN_PRETEND_DIR"])
    t.again()
    ok("the goose stays dismissed after the pretend directory is emptied", there(t) and not here(t), t.screen())
    state = t.env["HOME"] + "/.local/state/skein"
    os.chmod(state, 0)
    t.again()
    ok("the goose stays hidden if her stored state can't be read", there(t) and not here(t), t.screen())
    os.chmod(state, 0o700)
    t.close()

    t = T(92, 20, home=True)
    os.chmod(t.env["HOME"], 0o500)
    say_goose(t)
    ok("if her dismissal can't be stored, the goose leaves and a message says so", not here(t) and "only until you quit" in " ".join(t.screen().split()), t.screen())
    os.chmod(t.env["HOME"], 0o700)
    t.close()


def following():
    """References to files that have changed since the model read them."""
    folder = tempfile.mkdtemp(prefix="skein-check-")
    os.makedirs(folder + "/.git")
    os.makedirs(folder + "/lib")
    step = lambda n: f"fn step_{n:02}() {{ does_{n * 7919 % 9973}(); }}"
    old = [step(n) for n in range(1, 41)]
    twin = ["fn opening() { begins(); }", "    if ready {", "        return Ok(finished);", "    }", "fn closing() { ends_here(); }"]
    nl = lambda lines, a=1, b=99: "".join(f"{i:6}\t{l}\n" for i, l in enumerate(lines, 1) if a <= i <= b)

    def write(name, lines):
        open(f"{folder}/lib/{name}", "w").write("\n".join(lines) + "\n")

    write("a.rs", ["// new", "// and new", "// and new again"] + [l if i != 12 else l.replace("does", "did") for i, l in enumerate(old, 1)])
    write("twin.rs", twin + twin)
    write("b.rs", old)
    text = "Moved `lib/a.rs:5`, changed `lib/a.rs:12`, partly `lib/a.rs:18-24`, unseen `lib/a.rs:30`, gone `lib/gone.rs:2`, twice `lib/twin.rs:2-4`, and still the very same `lib/b.rs:3-5, 9-12`."
    records = [{"kind": "open", "unix_ms": 1}, {"kind": "say", "text": "Where?"}]
    for i, (cmd, out) in enumerate([("nl -ba lib/a.rs | sed -n '1,20p'", nl(old, 1, 20)), ("nl -ba lib/gone.rs; nl -ba lib/twin.rs; nl -ba lib/b.rs", nl(old, 1, 4) + nl(twin) + nl(old))]):
        records += [{"kind": "intent", "id": f"t{i}", "effect": {"effect": "tool", "function": {"name": "exec", "arguments": json.dumps({"command": cmd})}}},
                    {"kind": "receipt", "id": f"t{i}", "duration_ms": 5, "outcome": {"outcome": "tool", "ran": True, "error": None, "content": json.dumps({"exit_code": 0, "output": out})}}]
    records += [{"kind": "intent", "id": "m", "effect": {"effect": "model", "base_url": "http://x", "params": {"model": "m"}}},
                {"kind": "receipt", "id": "m", "duration_ms": 5, "outcome": {"outcome": "model", "text": text, "billing": {"status": "unknown", "reason": "x"}}}]
    f = folder + "/thread.json"
    keep(f, records)

    t = T(100, 30, f"real {f}", env=f"cd {folder};")
    flat = lambda: " ".join(t.screen().split())
    r = subprocess.run([BIN, "refs", "--file", f], env={**t.env, "COLUMNS": "150"}, cwd=folder, capture_output=True, text=True)
    said = {k: " ".join(v.split()) for k, v in re.findall(r"(?m)^(\S+:[\d-]+)\n((?:  .*\n?)+)", r.stdout)}
    want = {
        "lib/a.rs:5": "now at line 8", "lib/a.rs:12": "no longer in this file", "lib/a.rs:18-24": "no longer in this file",
        "lib/a.rs:30": "No output in this thread shows line 30", "lib/gone.rs:2": "The file was not found", "lib/twin.rs:2-4": "It is unclear",
        "lib/b.rs:3-5": "The text is unchanged", "lib/b.rs:9-12": "The text is unchanged",
    }
    want["lib/a.rs:18-24"] = "The part of lines 18-24 shown to the model is now at lines 21-23. 4 of these 7 lines were never shown to the model."
    ok("refs reports the same result as the thread text for each kind of reference", said.keys() == want.keys() and all(want[k] in said[k] for k in want), r.stdout)
    ok("refs exits with 1 if a reference no longer matches", r.returncode == 1, r.returncode)

    t.key("Right")
    ok("the hint names the current target of a moved reference", "Enter opens lib/a.rs at 8, previously 5" in flat(), t.screen())
    t.key("Enter")
    ok("a moved reference opens at the new line and says so", re.search(r"(?m)^› +8 .*step_05", t.screen()) and "This was line 5 when the model read it. The same text is now at line 8." in flat(), t.screen())
    ok("the margin marks displayed lines at their new position, with gaps for others", all(re.search(p, t.screen()) for p in (r"(?m)^│ 21 .*step_18", r"(?m)^│ 23 ", r"(?m)^┊ 24 ", r"(?m)^  +5  ")), t.screen())
    t.key("Right")
    ok("→ on a moved line lists its mentions", "lib/a.rs:8 was mentioned once" in t.screen(), t.screen())
    t.key("Left", "Up", "Up", "Up")
    t.key("Right")
    ok("a moved line's old number is not listed as mentioned", "Line 5 has not been mentioned yet" in flat(), t.screen())
    t.key("Left", "Enter")
    write("a.rs", ["// newest"] + open(folder + "/lib/a.rs").read().split("\n")[:-1])
    t.size(100, 31)
    ok("editing an open file updates the reference and keeps the selected line", "now at line 9." in flat() and re.search(r"(?m)^› +9 .*step_05", t.screen()) and "i ask about a.rs:9" in flat(), t.screen())
    t.key("Left", "Down")
    ok("a changed line offers the version sent to the model", "Enter shows lib/a.rs:12 as sent to the model" in flat(), t.screen())
    t.key("Enter")
    ok("Enter opens the version sent to the model", re.search(r"(?m)^│ 12 .*does_\d+", t.screen()) and "as sent to the model" in flat() and "no longer in this file" in flat(), t.screen())
    ok("a recording says that the file may be a different one", "may be a different file with the same name" in flat(), t.screen())
    t.key("Right")
    ok("→ opens the current version at the same line number", re.search(r"(?m)^› 12 .*step_08", t.screen()) and "no longer in this file" in flat(), t.screen())
    t.key("Left", "Left", "Down")
    ok("a partly displayed range opens at the displayed lines", "Enter opens lib/a.rs at 22, previously 18" in flat(), t.screen())
    t.key("Enter")
    ok("lines that were never displayed are counted and not marked", "4 of these 7 lines were never shown to the model." in flat() and "i ask about a.rs:22 " in flat() + " ", t.screen())
    t.key("Left", "Down", "Enter")
    ok("a line that was never displayed opens by number only", "No output in this thread shows line 30" in flat() and re.search(r"(?m)^› 30 ", t.screen()), t.screen())
    t.key("Right")
    ok("a mention by number only is marked as uncertain", "was mentioned once, by line number only" in flat() and "may refer to a different line" in flat(), t.screen())
    t.key("Left", "Left", "Down", "Enter")
    ok("a deleted file still shows the content that was read", "step_02" in t.screen() and "The file was not found" in flat() and "current version" not in flat(), t.screen())
    t.key("Left", "Down", "Enter")
    ok("an ambiguous match is reported as unclear", "It is unclear whether this is still the text of lines 2-4." in flat(), t.screen())
    t.key("Left", "Down", "Enter")
    ok("an unchanged reference shows no notice", "current version" in flat() and "This was" not in flat() and "unclear" not in flat(), t.screen())
    t.key("Left", "Down")
    t.size(84, 31)
    ok("a second range on the next row is a separate link", "Enter opens lib/b.rs at 9" in flat() and re.search(r"3-5,\n +9-12", t.screen()), t.screen())
    t.size(100, 31)
    t.key("Enter")
    ok("the second range opens at its own line", re.search(r"(?m)^› +9 .*step_09", t.screen()), t.screen())
    os.remove(folder + "/lib/b.rs")
    t.size(100, 30)
    ok("a file deleted while open still shows the content that was read", "The file was not found" in flat() and "step_09" in t.screen(), t.screen())
    write("b.rs", old)
    t.close()
    n = T(36, 16, f"real {f}", env=f"cd {folder};")
    n.key("Right", "Enter")
    s = n.screen()
    ok("40 columns: the notice is shown in full above the line", "The same text is now at line 9." in " ".join(s.split()) and re.search(r"(?m)^› +9 ", s), s)
    n.key("Down", "Down", "Down", "Down", "Down", "Down", "Down", "Down")
    ok("the notice stays visible while the file scrolls", "now at line 9." in " ".join(n.screen().split()), n.screen())
    n.close()

    # Claims that must never be made, each tested in a separate thread.
    call = lambda i, name, args, content: [
        {"kind": "intent", "id": f"c{i}", "effect": {"effect": "tool", "function": {"name": name, "arguments": json.dumps(args)}}},
        {"kind": "receipt", "id": f"c{i}", "duration_ms": 5, "outcome": {"outcome": "tool", "ran": True, "error": None, "content": json.dumps(content)}}]
    ran = lambda i, cmd, out: call(i, "exec", {"command": cmd}, {"exit_code": 0, "output": out})

    def thread(steps, text):
        end = [{"kind": "intent", "id": "m", "effect": {"effect": "model", "base_url": "http://x", "params": {"model": "m"}}},
               {"kind": "receipt", "id": "m", "duration_ms": 5, "outcome": {"outcome": "model", "text": text, "billing": {"status": "unknown", "reason": "x"}}}]
        keep(f, [{"kind": "open"}, {"kind": "say", "text": "Where?"}] + sum(steps, []) + end)
        r = subprocess.run([BIN, "refs", "--file", f], env={**t.env, "COLUMNS": "200"}, cwd=folder, capture_output=True, text=True)
        return r.returncode, r.stdout + r.stderr

    write("c.rs", old)
    write("empty.rs", old)
    whole = ran(0, "nl -ba lib/c.rs", nl(old))
    same = "The text is unchanged."
    cases = [
        ("output of a second command is not attributed to the search", [ran(0, "rg -n foo .; printf 'x'", f"lib/c.rs:9:{old[8]}\nlib/c.rs:10:{old[9]}\n")], "lib/c.rs:9-10", 1, "may or may not show"),
        ("output is not attributed to an empty file", [ran(0, "nl -ba lib/empty.rs; nl -ba lib/other.rs", nl(old, 1, 9) + "[900 bytes omitted]\nx\n" + nl(old, 12, 40))], "lib/empty.rs:2-3", 1, "may or may not show"),
        ("a line truncated by head -c does not count as displayed", [ran(0, "rg -n 'step' lib/c.rs | head -c 40", f"3:{old[2]}\n4:fn st")], "lib/c.rs:4", 1, "may or may not show"),
        ("a line truncated at the end of a read does not count as displayed", [call(0, "read", {"path": "lib/c.rs"}, {"path": "lib/c.rs", "truncated": True, "file_size": 900, "bytes_read": 40, "content": old[0] + "\nfn st"})], "lib/c.rs:2", 1, "may or may not show"),
        ("output of cat without line numbers is reported as uncertain", [ran(0, "cat lib/c.rs", "\n".join(old))], "lib/c.rs:5", 1, "may or may not show"),
        ("output of echo is not attributed to the search", [ran(0, "rg -n step lib/c.rs; echo '9:x'; echo '10:y'", f"9:{old[8]}\n10:{old[9]}\n")], "lib/c.rs:9-10", 1, "may or may not show"),
        ("numbered lines are not attributed to a file printed by cat", [ran(0, "nl -ba lib/c.rs; cat lib/other", nl(old))], "lib/c.rs:9-10", 1, "may or may not show"),
        ("consecutive line numbers from two files are not attributed to one file", [ran(0, "nl -ba lib/c.rs | sed -n '2,10p'; nl -ba lib/other.rs | sed -n '5,7p'", nl(old, 2, 7))], "lib/c.rs:2-7", 1, "It is unclear whether 3 of these 6 lines"),
        ("a line next to omitted output is reported as uncertain", [ran(0, "nl -ba lib/c.rs", nl(old, 1, 9) + "[900 bytes omitted]\n" + nl(old, 20, 40))], "lib/c.rs:18-22", 1, "2 of these 5 lines were never shown to the model. It is unclear whether 1 of"),
        ("a deleted file that only cat printed is reported", [ran(0, "cat lib/gone.rs", "\n".join(old))], "lib/gone.rs:5", 1, "may or may not show"),
        ("the value of a command option is not treated as a path", [ran(0, "rg -n -g '*.rs' step lib/c.rs", "".join(f"{i}:{l}\n" for i, l in enumerate(old, 1)))], "lib/c.rs:5", 0, same),
        ("a later reading without line numbers makes a change uncertain", [ran(0, "nl -ba lib/c.rs", nl([l.replace("does", "did") for l in old])), ran(1, "cat lib/c.rs", "\n".join(old))], "lib/c.rs:5", 1, "It is unclear"),
        ("sed output is matched in file order, not in the order of its ranges", [ran(0, "nl -ba lib/other.rs | sed -n '3,4p;1,2p'; nl -ba lib/c.rs | sed -n '3,4p'", nl(old, 1, 4))], "lib/c.rs:3-4", 1, "may or may not show"),
        ("a deleted file known only from a line next to omitted output is reported", [ran(0, "nl -ba lib/gone.rs", nl(old, 1, 1) + "[9 bytes omitted]\nx\n")], "lib/gone.rs:1", 1, "may or may not show"),
        ("a later reading next to omitted output makes a change uncertain", [ran(0, "nl -ba lib/c.rs", nl([l.replace("does", "did") for l in old])), ran(1, "nl -ba lib/c.rs", nl(old, 1, 5) + "[9 bytes omitted]\nx\n")], "lib/c.rs:5", 1, "It is unclear"),
        ("a read that returned more than the requested range is reported as uncertain", [call(0, "read", {"path": "lib/c.rs:5-6"}, {"truncated": False, "content": "\n".join(old[4:9])})], "lib/c.rs:5-8", 1, "may or may not show"),
        ("a range that begins at line 1 is accepted", [whole], "lib/c.rs:1-3", 0, same),
        ("a list of ranges continues in the next row", [ran(0, "nl -ba lib/c.rs | sed -n '1,8p'", nl(old, 1, 8))], "lib/c.rs:2-3,\n  20-21", 1, "lib/c.rs:20-21"),
        ("different spellings of a path refer to the same file", [ran(0, "nl -ba ./lib//c.rs", nl(old))], "./lib//c.rs:4", 0, "lib/c.rs:4\n  " + same),
        ("an impossibly large line number is not a reference", [whole], "lib/c.rs:3-18446744073709551615", 0, "The answers contain no references to source lines"),
    ] + [(f"`{bad}` is not interpreted as a reference", [whole], f"lib/c.rs:{bad}", 0, "The answers contain no references") for bad in ("0-2", "2-0", "2-foo", "1-3-5", "9-3")]
    for name, steps, text, code, words in cases:
        got = thread(steps, f"See {text}")
        ok(name, got[0] == code and words in got[1], got)
    write("c.rs", ["// new"] + old)
    thread([ran(0, "nl -ba lib/c.rs | sed -n '1,8p'", nl(old, 1, 8))], "See `lib/c.rs:7` and `lib/c.rs:9`. Then `lib/c.rs:8`.")
    m = T(100, 30, f"real {f}", env=f"cd {folder};")
    m.key("Right", "Enter", "Right")
    ok("a mention at one place is reported without qualification", re.search(r"lib/c.rs:8 was mentioned once\n", m.screen()), m.screen())
    m.key("Left", "Down", "Right")
    ok("a certain mention and a mention by number are reported separately", "lib/c.rs:9 was mentioned once, and once by line number only" in m.screen() and "another is unclear" in m.screen(), m.screen())
    # Output with a truncation in the middle: lines 3 and 6 are next to it, and lines 4 and 5
    # were omitted.
    thread([ran(0, "nl -ba lib/c.rs", nl([l.replace("does", "did") for l in old], 1, 3) + "[90 bytes omitted]\n" + nl(old, 6, 9))], "See `lib/c.rs:2-7`.")
    g = T(100, 30, f"real {f}", env=f"cd {folder};")
    g.key("Right", "Enter")
    ok("lines between displayed ranges are marked as possibly not displayed", re.search(r"lines 3-6 not all certainly shown", g.screen()) and "lines 3-6 not shown" not in g.screen(), g.screen())
    g.close()
    # At line 8, the target of the reference, with a selection that starts three lines above.
    m.key("Left", "Up", "Up", "Up", "Up", "Tab", "Down", "Down", "Down")
    before = " ".join(m.screen().split())
    write("c.rs", ["// newer", "// new"] + old)
    m.size(100, 31)
    ok("lines marked by the user do not move when the file changes", "i ask about c.rs:5-8" in before and "i ask about c.rs:5-8" in " ".join(m.screen().split()), before + m.screen())
    m.close()
    write("c.rs", ["// late"] + old)
    read = lambda i, lines: call(i, "read", {"path": "lib/c.rs"}, {"path": "lib/c.rs", "truncated": False, "content": "\n".join(lines)})
    code, out = thread([read(0, old), read(1, ["// late"] + old)], "See `lib/c.rs:7`.")
    ok("the last reading before the answer determines the comparison", code == 0 and same in out, out)
    part = lambda i, lines: call(i, "read", {"path": "lib/c.rs:2-9"}, {"truncated": False, "content": "\n".join(lines[1:9])})
    write("c.rs", ["// late"] + [l.replace("does", "did") for l in old])
    thread([part(0, old), part(1, open(folder + "/lib/c.rs").read().split("\n"))], "Nothing to see.")
    m = T(100, 30, f"real {f}", env=f"cd {folder};")
    m.key("Right")
    first = m.screen()
    m.key("Down")
    ok("two files read in one row each open their own version", "Enter shows lib/c.rs:2 as sent to the model" in first and "Enter opens lib/c.rs at 2" in m.screen(), first + m.screen())
    m.close()
    shutil.rmtree(folder)


def typing():
    t = T(60, 24, "desk")
    t.paste("first line\nsecond line\nthird")
    s = t.screen()
    ok("pasted newlines do not send the message", "% first line\n  second line\n  third" in s, s)
    t.key("Up", "Up")
    t.type("X")
    ok("arrow keys move within pasted text", "firstX line" in t.screen(), t.screen())
    t.key("C-u", "C-k", "C-c")
    t.type("e\u0301 한국 👨‍👩‍👧‍👦 नमस्ते x")
    t.key("BSpace", "BSpace")
    t.key("BSpace")
    ok("Backspace deletes one grapheme cluster in any script", "नमस्ते" not in t.screen() and "नम" in t.screen(), t.screen())
    t.key("C-c")
    t.type("\x1b[31mred\x1b[2J")
    ok("escape sequences in typed text have no effect", "3 need you" in t.screen(), t.screen())
    t.close()


def hints():
    t = T(100, 34, "open mock-flake")
    for typed, meant in (("/retyr", "/retry"), ("/serach the lock", "/search"), ("/lsit", "/list")):
        t.type(typed)
        ok(f"{typed}: suggests the closest command", f"Did you mean {meant}?" in t.screen(), t.screen())
        t.key("Enter")
        ok(f"{typed}: Enter does not run the suggestion", f"% {typed}" in t.screen() and f"Did you mean {meant}?" in t.screen(), t.screen())
        t.key("Tab")
        ok(f"{typed}: Tab inserts the suggestion and keeps the arguments", "% " + (meant + typed[typed.find(" "):] if " " in typed else meant) in t.screen(), t.screen())
        t.key("C-u")
    for typed, meant in (("/compact", "/omit-output"), ("/resume", "/list"), ("/tokens", "/cost")):
        t.type(typed)
        ok(f"{typed}: a name used by other programs suggests the Skein command", f"Did you mean {meant}?" in t.screen(), t.screen())
        t.key("C-u")
    t.type("/q")
    ok("/q quits, although /queue also matches", "Enter quits" in t.screen(), t.screen())
    t.key("C-u")
    for typed in ("/zebra", "/cist", "/x"):
        t.type(typed)
        ok(f"{typed}: no suggestion without a single close match", "Unknown command. /help lists all commands." in t.screen(), t.screen())
        t.key("C-u")
    ok("all hints are shown if there is enough space", all(x in t.screen() for x in ("← list", "→ choose what to open", "needs you", "? help")), t.screen())
    below = lambda: t.screen().split("% Say something to")[1].split("\n")[1:]
    said = " ".join(" ".join(below()[1:]).split())
    for w in (60, 44):
        t.size(w, 34)
        rows = below()
        ok(f"{w} columns: the hints use one row and include who needs the user", "needs you" in rows[0] and "needs you" not in rows[1] and "? help" not in rows[1], t.screen())
        ok(f"{w} columns: the model, billing and cost are shown in full", " ".join(" ".join(rows[1:]).split()) == said, (rows, said))
    t.size(100, 34)
    t.type("?", wait=0.3)
    s = t.screen()
    here = s.split("\n  Threads\n")[0]
    ok("help for a finished thread begins with its applicable commands", "On this page" in s and "/copy" in here and "/archive" in here and "/stop" not in here, s)
    ok("help lists the remaining commands further down", "/stop" in s.split("\n  Threads\n")[1], s)
    t.close()
    t = T(100, 34, "desk")
    t.type("?", wait=0.3)
    here = t.screen().split("\n  Threads\n")[0]
    ok("help for the list begins with the list's commands", "/archive" in here and "/copy" not in here, t.screen())
    t.close()


def still():
    t = T(90, 28, "desk")
    time.sleep(4)
    before, wrote = t.screen(), t.dir + "/wrote"
    t.tmux("pipe-pane", "-t", "t", f"cat > {wrote}")
    time.sleep(5)
    t.tmux("pipe-pane", "-t", "t")
    ok("a change that is not visible in the list draws nothing", t.screen() == before and os.path.getsize(wrote) == 0, open(wrote, "rb").read()[:300])
    t.key("Up")
    ok("a key press redraws the list", t.screen() != before, t.screen())
    t.close()


def has_rule(screen, w):
    """Whether the application drew a single full-width separator at width `w`.

    A rule that tmux wrapped from a wider window has a different length and is not counted.
    """
    rules = [l for l in screen.splitlines() if l and set(l) == {"─"}]
    return rules == ["─" * w]


def sizes():
    t = T(100, 30, "open mock-flake")
    t.until(r"(?m)^" + "─" * 100 + "$")
    before = conversation_text(t.history())
    for w, h in [(50, 30), (100, 30), (40, 12), (100, 30), (63, 20), (100, 30)]:
        t.size(w, h, expect=lambda s, w=w: has_rule(s, w))
    h = t.history()
    ok("resizing leaves one input line and one hint", h.count("% Say something to") == 1 and h.count("← list") == 1, h[-1500:])
    after = conversation_text(h)
    ok("resizing preserves the conversation text", after == before, "\n".join(after))
    t.type("this draft is long enough to need two or three rows once the window is as narrow as a phone")
    for w in (38, 100, 52, 100):
        t.size(w, 24, expect=lambda s, w=w: has_rule(s, w))
    ok("resizing prints a draft only once", t.history().count("this draft is long") == 1, t.history()[-1200:])
    t.close()
    used = {}
    for w, h in [(20, 8), (36, 12), (40, 12), (80, 24), (130, 18), (160, 50), (200, 60), (420, 100)]:
        t = T(w, h, "desk")
        s = used[w] = t.screen()
        ok(f"{w}x{h}: the start screen says whether the user is needed and what Enter does", ("need you" in s or w == 20) and "Enter opens" in s, s)
        for page in ("/subagents heat", "/cost heat", "/show exec-limit", "/show"):
            t.type(page, wait=0.05)
            t.key("Enter", wait=0.1)
            lines = t.screen().split("\n")
            if not re.search(r"(?m)^%|─|←", t.screen()) or max(map(len, lines)) > w:
                ok(f"{w}x{h}: {page} is displayed correctly", False, t.screen())
            t.key("Escape", wait=0.1)
        t.close()
    count = lambda s: sum(1 for l in s.split("\n") if l.strip())
    ok("a larger window shows more of a thread", count(used[80]) < count(used[160]) and "I never ran the change" in used[200] and "I never ran" not in used[80], used[200])
    line = next(i for i, l in enumerate(used[420].split("\n")) if "Enter opens" in l)
    ok("in a tall window the hint is at the bottom", line > 95, line)
    t = T(100, 24, "desk")
    t.type("/subagents heat")
    t.key("Enter", wait=0.3)
    t.type(":", wait=0.2)
    covered = re.search(r"\d below", t.screen())
    t.key("PageDown", "PageDown", "PageDown", wait=0.2)
    ok("content hidden by suggestions can be scrolled into view", covered and " above" in t.screen() and not re.search(r"\d below", t.screen()), t.screen())
    t.close()


def filling():
    """Content uses the full width of the window."""
    def short(at):
        w, h, args = at
        t = T(w, h, args)
        if args.startswith("open"):
            t.type("/show")
            t.key("Enter", wait=0.4)
        s = t.screen()
        t.close()
        lines = s.split("\n")
        rule = [len(l) for l in lines if l.endswith("───")]
        words = max((len(l.rstrip()) for l in lines if "──" not in l), default=0)
        # The start page contains little text. Other pages have text or a time that reaches the
        # right edge.
        return [] if rule[-1:] == [w] and (not args or words >= w - 15) else [(args, rule, words, s)]

    sizes = [(84, 30), (130, 40), (200, 58), (420, 100)]
    with ThreadPoolExecutor(4) as pool:
        found = {size: [pool.submit(short, (*size, args)) for args in ("", "open exec-limit", "desk")] for size in sizes}
        for (w, h), each in found.items():
            bad = [b for f in each for b in f.result()]
            ok(f"{w}x{h}: text uses the full width of the window", not bad, bad[:1])
    # A prose sentence of 139 characters stays on one row at 200 columns.
    t = T(200, 58, "open exec-limit")
    ok("a sentence that fits the window is on one row", re.search(r"(?m)^  - What available_parallelism\(\) .* though much later than now\.$", t.screen()), t.screen())
    t.close()


def moving():
    """The current position stays visible when the window is resized."""
    around = [(60, 24), (420, 100), (90, 30), (130, 18), (200, 58)]
    t = T(200, 58, "open exec-limit")
    t.type("/sources")
    t.key("Enter", "Enter", wait=0.4)
    s = t.screen()
    ok("the question is shown next to the source line it refers to", re.search(r"(?m)^› 230 .*why does watch\(\) compute", s), s)
    t.key("i")
    t.type("why", wait=0.1)
    lost = []
    for w, h in around:
        t.size(w, h)
        s = t.screen()
        lost += [(w, h, s)] if not re.search(r"(?m)^. 230 ", s) or "% why" not in s else []
    ok("the selected line and the draft are preserved at every size", not lost, lost[:1])
    t.close()
    # Without a selection: a page that is only read.
    t = T(100, 30, "open exec-limit")
    t.type("/show")
    t.key("Enter", wait=0.4)
    t.key("PageUp", "PageUp", "PageUp", wait=0.2)
    words = " ".join(l.strip() for l in t.settled().split("\n")[:8]).split()
    for w, h in around + [(100, 30)]:
        t.size(w, h)
    again = " ".join(l.strip() for l in t.settled().split("\n")[:12])
    ok("the reading position is preserved when resizing", " ".join(words[4:9]) in " ".join(again.split()), (words, t.screen()))
    t.close()


def looks():
    t = T(80, 24, "desk", env="NO_COLOR=1")
    ansi = t.tmux("capture-pane", "-p", "-e", "-t", "t")
    ok("NO_COLOR: no color sequences are written", not re.search(r"\x1b\[[0-9;]*(3[0-7]|38)[;m]", ansi), ansi[:500])
    t.close()
    t = T(100, 30, "open exec-limit", env="COLORTERM=truecolor SKEIN_THEME=dark")
    ansi = t.tmux("capture-pane", "-p", "-e", "-t", "t")
    ok("truecolor: model accent renders with 24-bit SGR", "\x1b[38;2;" in ansi and "deepseek-v4.1-flash" in t.screen(), ansi[:500])
    t.close()
    t = T(100, 30, "open exec-limit", env="COLORTERM= TERM_PROGRAM= SKEIN_THEME=light")
    ansi = t.tmux("capture-pane", "-p", "-e", "-t", "t")
    ok(
        "256-color fallback: model accent renders with 256-color SGR",
        "\x1b[38;2;" not in ansi and re.search(r"\x1b\[38;5;\d+mdeepseek-v4\.1-flash", ansi),
        ansi[:500],
    )
    t.close()
    t = T(90, 60, "all exec-limit", env="SKEIN_ASCII=1")
    # The multiplication sign is part of the agent's text.
    ok("ASCII: only ASCII characters are written", t.screen().replace("\u00d7", "").isascii(), t.screen())
    t.close()


def terminal():
    t = T(90, 24, shell=True)
    sane = lambda: "icanon" in t.screen().split("SANE")[-1]
    def signal_on_tty(tty, sig):
        out = subprocess.run(["ps", "-t", tty, "-o", "pid=,comm="], capture_output=True, text=True).stdout
        for line in out.splitlines():
            parts = line.split(None, 1)
            if len(parts) == 2 and "skein-pretend" in parts[1]:
                os.kill(int(parts[0]), sig)
    for name, stop in [
        ("Ctrl-D", lambda: t.key("C-d")),
        ("SIGTERM", lambda: signal_on_tty(tty, signal.SIGTERM)),
        ("SIGHUP", lambda: signal_on_tty(tty, signal.SIGHUP)),
    ]:
        tty = t.tmux("display", "-p", "-t", "t", "#{pane_tty}").strip().removeprefix("/dev/")
        t.type(BIN)
        t.key("Enter", wait=0.5)
        stop()
        time.sleep(0.4)
        t.type("clear; echo SANE; stty -a | tr ' ' '\\n' | grep -x icanon")
        t.key("Enter", wait=0.3)
        ok(f"{name} restores the terminal settings", re.search(r"(?m)^icanon", t.screen()), t.screen())
    t.type(BIN + " open nas-scrub")
    t.key("Enter", wait=0.5)
    t.key("C-z", wait=0.4)
    ok("Ctrl-Z suspends the application", "Stopped" in t.screen(), t.screen())
    t.type("fg")
    t.key("Enter", wait=0.5)
    ok("fg redraws the input line", re.search(r"(?m)^%", t.screen()), t.screen())
    t.close()


def subagents():
    t = T(100, 40, "open heat-pumps")
    s = t.screen()
    ok("each working subagent has a row, and a subagent that needs the user is marked", re.search(r"(?m)^  \? utility-rebate +needs you: May I", s) and "waiting for 6 of 7 subagents" in s and "→ subagents" in s, s)
    t.key("Right")
    s = t.screen()
    ok("→ lists the subagents with task, state, model and cost", "The subagents of heat-pumps" in s and "contract-traps  failed" in s and "needs a membership" in s and "gpt-6-luna · 3 requests" in s, s)
    for _ in range(8):
        if "Enter opens heat-pumps/contract-traps" in t.screen():
            break
        t.key("Down", wait=0.05)
    t.key("Enter")
    s = t.screen()
    ok("a finished subagent opens as a page, and its task is not shown as the user's message", "> Find what quotes" in s and "% Find" not in s and "contract-traps › turn" in s, s)
    t.key("Left")
    ok("← returns to the list of subagents", "The subagents of heat-pumps" in t.screen(), t.screen())
    t.key("Left")
    ok("← returns to the lead", "Say something to heat-pumps" in t.screen() and "waiting for 6 of 7 subagents" in t.screen(), t.screen())
    t.cli("stop", "heat-pumps/utility-rebate")
    t.cli("stop", "heat-pumps/quotes")
    ok("a stopped subagent is marked, and the others continue", t.until(r"quotes +stopped"), t.screen())
    t.close()
    t = T(80, 20, "open heat-pumps")
    ok("a small window shows one summary row for all subagents", re.search(r"(?m)^  7 subagents  \? 1 needs you", t.screen()), t.screen())
    t.close()
    # Sibling subagent cycling with [ and ].
    t = T(100, 40, "open heat-pumps")
    t.key("Right", wait=0.3)
    t.until("The subagents of heat-pumps")
    t.key("Enter", wait=0.4)
    ok("the first subagent opens before cycling", t.until("heat-pumps/quotes") is not None, t.screen())
    t.type("]", wait=0.3)
    ok("] switches to the next sibling subagent and names its position", "Subagent 2 of 7: state-rebate" in t.screen() and "heat-pumps/state-rebate" in t.screen(), t.screen())
    t.type("[", wait=0.3)
    ok("[ returns to the previous sibling subagent", "Subagent 1 of 7: quotes" in t.screen() and "heat-pumps/quotes" in t.screen(), t.screen())
    t.type("[", wait=0.3)
    ok("[ wraps to the last sibling subagent", "Subagent 7 of 7: town-code" in t.screen() and "heat-pumps/town-code" in t.screen(), t.screen())
    t.type("]", wait=0.3)
    ok("] wraps to the first sibling subagent", "Subagent 1 of 7: quotes" in t.screen() and "heat-pumps/quotes" in t.screen(), t.screen())
    t.key("Left", wait=0.4)
    ok("← returns straight to the list of subagents without piled-up frames", "The subagents of heat-pumps" in t.screen(), t.screen())
    t.key("Left", wait=0.4)
    ok("← again returns to the lead thread", "Say something to heat-pumps" in t.screen(), t.screen())
    t.close()


def reading():
    cited = re.findall(r"((?:src|tests)/\w+\.rs):(\d+)", open(os.path.join(HERE, "../pretend/afternoon.txt")).read())
    bad = [f"{f}:{n}" for f, n in cited if int(n) > len(open(os.path.join(FILES, f)).readlines())]
    ok(f"all {len(set(cited))} source references in the long conversation exist", not bad, bad)
    t = T(100, 34, "")
    ok("the application starts with a greeting and an empty input line", ("Good " in t.screen() or "Hello. " in t.screen()) and "% What shall we do?" in t.screen(), t.screen())
    t.key("Right")
    ok("→ opens the last conversation", "not sure about?" in t.screen(), t.screen())
    t.key("Right")
    ok("→ in a conversation shows its text and the neighboring thread", "I never ran the change" in t.screen() and "before  commit message" in t.screen(), t.screen())
    t.key("C-f")
    t.type("has no unit")
    ok("Ctrl-F searches while typing and keeps the thread visible", "Enter opens exec-limit" in t.screen() and "I never ran the change" in t.screen(), t.screen())
    t.key("Enter")
    ok("Enter opens the matching turn", "has no unit. I measured it" in t.screen(), t.screen())
    for _ in range(12):
        if "Enter opens src/exec.rs at 258" in t.screen():
            break
        t.key("Down", wait=0.03)
    t.key("Enter")
    ok("a source reference opens the file at its line", re.search(r"(?m)^› 258 .*ulimit", t.screen()), t.screen())
    t.key("Right")
    ok("→ on a source line lists its mentions", re.search(r"src/exec.rs:258 was mentioned \d times", t.screen()) and "Two places enforce" in t.screen(), t.screen())
    t.key("Left")
    t.key("Tab", "Down", "Down")
    ok("v and arrow keys mark a range of lines", "i ask about exec.rs:258-260" in t.screen(), t.screen())
    t.key("i")
    ok("i moves to the input line and names the marked lines", "% Ask about exec.rs:258-260" in t.screen(), t.screen())
    t.type("what is this")
    ok("the hint says that the question refers to the marked lines", "Enter asks this about src/exec.rs:258-260" in t.screen(), t.screen())
    t.key("Enter")
    t.until("stand-in without a model. A real")
    t.until(r"● .*\n\n%")
    h = t.history()
    ok("the answer is printed once in the conversation", h.count("You are asking about") == 1 and "response was interrupted here" not in h, h[-2500:])
    t.key("C-t")
    ok("Ctrl-T lists the turns by the user's messages", "src/exec.rs:258-260 what is this" in t.screen() and "later" in t.screen(), t.screen())
    t.key("Left")
    t.type("where is the journal locked")
    t.key("Enter")
    t.until(r"since \d\d:\d\d", 5)
    t.type("quickly please")
    t.key("Enter")
    ok("Enter offers to interrupt the current step", "Enter again: stop this step and read it now" in t.screen(), t.screen())
    t.key("Enter")
    ok("interrupting a step ends it immediately", t.until("quickly please\n(.*\n)*.*(read that too|You said|stand-in|closest|found nothing)", 8), t.screen())
    t.type("/model ", wait=0.3)
    ok("/model lists the models that the role allows", all(m in t.screen() for m in ("deepseek-v4.1-flash", "gpt-6-luna", "gpt-6.3-astra")), t.screen())
    t.tmux("send-keys", "-t", "t", "-H", "20", "6c", "75", "0d")
    time.sleep(0.3)
    ok("a model name and Enter received together change nothing", "now gpt-6-luna" not in t.history() and "Check the selected entry" in t.screen(), t.screen())
    t.key("C-c")
    t.type("/model astra", wait=0.3)
    ok("before a model change, the menu says who will receive the thread", "hasn't received this thread before and will be sent all of it" in " ".join(t.screen().split()), t.screen())
    t.key("Enter")
    ok("the thread shows the model change", t.until("now gpt-6.3-astra"), t.screen())
    t.type("see @src/spa")
    ok("the hint says that Tab completes a file name", "src/spawn.rs" in t.screen() and "Tab completes" in t.screen(), t.screen())
    t.key("Tab")
    ok("Tab completes a file name after @", "% see @src/spawn.rs" in t.screen(), t.screen())
    t.close()


def workflow():
    """The quick Ctrl-X background and restore keeps the draft and the reading position.

    Ctrl-B and the shell editing keys continue to work in the same window.
    """
    t = T(100, 30, "open exec-limit")
    # Shell editing (Alt-B / Ctrl-W) still works normally.
    t.type("hello world", wait=0.1)
    t.key("C-w", wait=0.1)
    ok("Ctrl-W still deletes the previous word", "% hello" in t.screen() and "world" not in t.screen(), t.screen())
    # Ctrl-B on an empty line still opens the whole thread for paging.
    t.key("C-u", wait=0.1)
    t.key("C-b", wait=0.2)
    ok("Ctrl-B still opens the whole thread for paging", "whole thread" in t.screen(), t.screen())
    t.key("PageUp", "PageUp", wait=0.15)
    before = " ".join(l.strip() for l in t.settled().split("\n")[:6])
    # Ctrl-X backgrounds the thread and shows the restore hint.
    t.key("C-x", wait=0.2)
    s = t.screen()
    ok("Ctrl-X backgrounds the thread with a restore hint", "Backgrounded exec-limit" in s or "Ctrl-X restore exec-limit" in s, s)
    # Ctrl-X again restores the exact saved reading page and scroll position.
    t.key("C-x", wait=0.2)
    after = " ".join(l.strip() for l in t.settled().split("\n")[:6])
    ok("Ctrl-X restores the exact saved reading position", "whole thread" in t.screen() and before[:30] == after[:30], (before, after, t.screen()))
    t.close()
    # Over SSH, /copy uses OSC 52 cleanly without relying on pbcopy.
    t = T(90, 26, "open exec-limit", env="SSH_CONNECTION=1.2.3.4")
    t.type("/copy")
    t.key("Enter", wait=0.2)
    ok("SSH: /copy falls back to terminal clipboard cleanly", "terminal's clipboard" in t.screen(), t.screen())
    t.close()


def real(files):
    """Compare a live replay of each thread with the text that `skein read` prints for it."""
    for f in files:
        text = open(f).read()
        name = os.path.basename(f)
        for w in (100, 44):
            env = {**os.environ, "COLUMNS": str(w), "LANG": "en_US.UTF-8"}
            want = subprocess.run([BIN, "read", f], env=env, capture_output=True, text=True).stdout.rstrip("\n").split("\n")
            want = [l.rstrip() for l in want]
            t = T(w, 30, f"real --play 12 {f}")
            dried, changed = [], None
            end = time.time() + 40
            while time.time() < end:
                h = body(t.history())
                live = re.search(r"since \d\d:\d\d", t.screen())
                # Only lines that have left the screen cannot be told apart from live lines.
                gone = h[: max(0, len(h) - 30)]
                if gone[: len(dried)] != dried:
                    changed = (dried, gone)
                dried = gone
                if not live and len(h) > 5:
                    break
                time.sleep(0.05)
            # Finished once nothing changes for a second, even on a busy machine.
            got, still = [], time.time()
            while time.time() - still < 1 and time.time() < end + 20:
                now = body(t.history())
                if now != got:
                    got, still = now, time.time()
                time.sleep(0.05)
            # Ignore the shell output and the thread list above. The header holds the time.
            strip = lambda ls: [l for l in ls if l and not l.startswith("── ")]
            got, want = strip(got), strip(want)
            more = [l for l in got if "before this" in l]
            if more:
                got = got[got.index(more[-1]) + 1 :]
                want = want[len(want) - len(got) :]
            durations = lambda ls: [re.sub(r"( · )?\d+( h| min)?[ .\d]* (s|ms|min)\b", "", l).replace("─", "").rstrip() for l in ls]
            g, k = durations(got), durations(want)
            first = next((i for i, (a, b) in enumerate(zip(g, k)) if a != b), min(len(g), len(k)))
            ok(f"real {name} at {w}: {len(g)} rows match between live output and later display", g == k, f"line {first}\n" + "\n".join(g[max(0, first - 2) : first + 4]) + "\n--- wanted\n" + "\n".join(k[max(0, first - 2) : first + 4]))
            ok(f"real {name} at {w}: printed rows do not change", changed is None, changed)
            t.close()


if __name__ == "__main__":
    files()
    # Each has its own terminals and spends most of its time waiting.
    with ThreadPoolExecutor(4) as pool:
        for done in [pool.submit(part) for part in (goose, reading, following, paging, dismissing, sizes, filling, moving, hints, still, starting, talking, leaving, deciding, finding, refusing, hostile, typing, looks, terminal, subagents, workflow)]:
            done.result()
    real(sys.argv[1:])
    shutil.rmtree(FILES)
    if not passed and not failed:
        failed.append("no checks ran")
    print(f"\n{len(failed)} failed" if failed else "\nall passed")
    sys.exit(bool(failed))
