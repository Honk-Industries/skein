#!/usr/bin/env python3
"""End-to-end tests with the real `skein`, the real application and a mock model on this computer.
All files are in a temporary home directory.

usage: real.py [DIRECTORY]     the directory of both programs; default: target/release
"""
import fcntl, http.server, json, os, re, shutil, signal, struct, subprocess, sys, tempfile, threading, time
sys.dont_write_bytecode = True
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import check
from check import ok
if sys.platform == "darwin":
    import measure

BIN = os.path.realpath(sys.argv[1] if len(sys.argv) > 1 else os.path.join(check.ROOT, "target/release"))
SKEIN = BIN + "/skein"


class Model(http.server.BaseHTTPRequestHandler):
    """Returns the next of `replies`: a text, or a command to run. The first part of a pair is sent
    immediately and the second when `hold` is set. Conversations that start with a task in `to` have
    their own replies, because several can send requests concurrently."""
    replies, asked, hold, bodies, wrote, cache, to, where, looked = [], 0, threading.Event(), [], 0, {}, {}, [], []

    def do_POST(self):
        body = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        Model.bodies.append(body)
        Model.where.append((self.server.server_port, body["model"], body.get("reasoning_effort")))
        self.model = body["model"] if Model.to or body["model"] == "paid-mock" else "mock"
        Model.asked += 1
        first = next((m["content"] for m in body["messages"] if m["role"] == "user" and isinstance(m["content"], str)), "")
        say = Model.to.get(first, Model.replies).pop(0)
        first = ""
        split = False
        if isinstance(say, tuple):
            first, say = say
            split = True
        if say in ("FAIL", "BUSY"):
            self.send_response(500 if say == "FAIL" else 429)
            self.send_header("Retry-After", "2")
            self.send_header("Content-Length", "0")
            return self.end_headers()
        if say == "TOO LONG":
            why = b'{"error": {"message": "maximum context length exceeded", "code": 400}}'
            self.send_response(400)
            self.send_header("Content-Length", str(len(why)))
            self.end_headers()
            return self.wfile.write(why)
        self.send_response(200)
        self.send_header("Content-Type", "text/event-stream")
        self.end_headers()
        call = {"index": 0, "id": f"c{Model.asked}", "type": "function", "function": {"name": "delegate" if "subagents" in say else "open" if "number" in say else "search" if "queries" in say else "ask_user" if "title" in say else "exec", "arguments": json.dumps(say)}}
        if isinstance(say, dict):
            parts = ([{"content": first}] if split else []) + [{"tool_calls": [call]}]
        else:
            parts = [{"content": first}, {"content": say}] if first else [{"content": say}]
        usage = {"prompt_tokens": 1200, "completion_tokens": 34, "total_tokens": 1234, "prompt_tokens_details": Model.cache}
        if self.model == "paid-mock":
            usage["cost"] = Model.cost
        try:
            for i, d in enumerate(parts):
                if i:
                    Model.hold.wait(30)
                self.piece({"choices": [{"index": 0, "delta": d}]})
                Model.wrote = time.time()
            self.piece({"choices": [{"index": 0, "delta": {}, "finish_reason": "tool_calls" if isinstance(say, dict) else "stop"}], "usage": usage})
            self.wfile.write(b"data: [DONE]\n\n")
        except (BrokenPipeError, ConnectionResetError):
            pass

    def do_GET(self):
        """OpenRouter's public lists, without a key."""
        Model.looked.append((self.path, self.headers.get("Authorization")))
        price = {"prompt": "0.000001", "completion": "0.000002"}
        served = lambda tag, by: {"tag": tag, "provider_name": by, "context_length": 9000, "pricing": price, "supported_parameters": ["tools"]}
        path = self.path.split("?")[0]
        if path.endswith("/endpoints"):
            say = {"data": {"endpoints": [served("acme", "Acme"), served("acme/flex", "Acme"), served("bolt", "Bolt")]}}
        elif path.endswith("/models"):
            say = {"data": [{"id": f"acme/{n}", "name": n, "context_length": 9000, "pricing": price, "supported_parameters": ["tools"]} for n in ("swift", "slow")]}
        else:
            say = {"data": {"id": "acme/swift", "reasoning": {"supported_efforts": ["high", "low"]}}}
        body = json.dumps(say).encode()
        self.send_response(200)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def piece(self, v):
        self.wfile.write(b"data: " + json.dumps({"model": self.model, **v}).encode() + b"\n\n")
        self.wfile.flush()

    def log_message(self, *a):
        pass


class Home:
    def __init__(self, url):
        self.dir = os.path.realpath(tempfile.mkdtemp(prefix="skein-real-"))
        self.work = self.dir + "/work"
        self.state = self.dir + "/.local/state/skein"
        for d in ("work/lib", "work/.git", ".config/skein/roles", ".config/skein/routes"):
            os.makedirs(f"{self.dir}/{d}")
        json.dump({"base_url": url, "model": "mock", "billing": "local", "stream": True}, open(self.dir + "/.config/skein/routes/mock.json", "w"))
        json.dump({"routes": ["mock"], "system_prompt": "Be brief.", "view": {"read": ["."]}}, open(self.dir + "/.config/skein/roles/look.json", "w"))
        self.env = {**os.environ, "HOME": self.dir, "LANG": "en_US.UTF-8", "COLUMNS": "100", "SKEIN_BELL": "0"}

    def run(self, *a, wait=True, words=None):
        p = subprocess.Popen([SKEIN, *a], env=self.env, cwd=self.work, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
        if not wait:
            return p
        out, err = p.communicate(timeout=60)
        return p.returncode, out, err

    def ask(self, *a, replies, word="ask"):
        Model.replies[:] = replies
        code, out, err = self.run(word, *a)
        found = re.search(r"thread ([\w-]+)", err)
        return found and found[1], code, out, err

    def worker_pid(self, name, role="look"):
        """The PID holding the thread's `live` lock, or None if idle."""
        path = f"{self.state}/threads/{role}/{name}/live"
        if not os.path.exists(path):
            return None
        fd = os.open(path, os.O_RDONLY)
        try:
            fmt = "qqihh" if sys.platform == "darwin" else "hhqqixxxx"
            args = (0, 0, 0, fcntl.F_WRLCK, os.SEEK_SET) if sys.platform == "darwin" else (fcntl.F_WRLCK, os.SEEK_SET, 0, 0, 0)
            res = fcntl.fcntl(fd, fcntl.F_GETLK, struct.pack(fmt, *args))
            fields = struct.unpack(fmt, res)
            ltype, pid = (fields[3], fields[2]) if sys.platform == "darwin" else (fields[0], fields[4])
            return None if ltype == fcntl.F_UNLCK or pid <= 0 else pid
        finally:
            os.close(fd)

    def kill_worker(self, name, follower=None, role="look"):
        """Send SIGKILL to the thread's detached worker and (if given) its follower process."""
        pid = self.worker_pid(name, role=role)
        if pid is not None:
            try:
                os.kill(pid, signal.SIGKILL)
            except ProcessLookupError:
                pass
        if follower is not None:
            try:
                follower.kill()
            except ProcessLookupError:
                pass
            follower.wait(timeout=10)
        deadline = time.time() + 5
        while self.worker_pid(name, role=role) is not None and time.time() < deadline:
            time.sleep(0.02)

    def everything(self):
        out = {}
        for d, _, files in os.walk(self.dir):
            for f in files:
                s = os.stat(os.path.join(d, f))
                out[os.path.join(d, f)] = (s.st_size, s.st_mtime_ns)
        return out


def unwrap_soft_wrapped(text):
    """Reconstruct path tokens split across terminal rows while preserving intentional newlines."""
    lines = text.splitlines()
    out = []
    for raw in lines:
        if out and raw.startswith(" "):
            prev_core = re.sub(r"\s{2,}\d{2}:\d{2}$", "", out[-1]).rstrip()
            nxt = raw.lstrip()
            last_token = prev_core.split()[-1] if prev_core.split() else ""
            is_new_row = (
                not nxt
                or bool(re.match(r"^(?:[a-z_]+:\s|[%›●─│]|Enter\s)", nxt))
            )
            if prev_core and not is_new_row:
                if prev_core[-1] in "/.-_\\":
                    out[-1] = prev_core + nxt
                    continue
                if "/" in last_token and "│" not in prev_core:
                    # A complete file path (e.g. ending with `.png`) wrapped at whitespace
                    # needs a space before the following word; mid-segment breaks do not.
                    complete_path = bool(re.search(r"\.[A-Za-z0-9]{1,5}$", last_token))
                    sep = " " if complete_path else ""
                    out[-1] = prev_core + sep + nxt
                    continue
        out.append(raw)
    return "\n".join(out)


class Window(check.T):
    def __init__(self, home, w=100, h=34, args="", shell=False, env="", desk=True, folder=None):
        self.dir, self.env = home.dir, home.env
        check.BIN, check.FILES = SKEIN, folder or home.work
        self.start(w, h, args, env, shell)
        if desk and not args and not shell:
            self.type("/list")
            self.key("Enter", wait=0.3)

    def close(self):
        self.tmux("kill-server")

    def kill_application(self):
        """The application process in this window only."""
        tty = self.tmux("display", "-p", "-t", "t", "#{pane_tty}").strip().removeprefix("/dev/")
        subprocess.run(["pkill", "-9", "-t", tty, "skein-app"])
        time.sleep(0.2)

    def flat(self):
        return " ".join(self.screen().split())

    def unwrapped(self):
        return unwrap_soft_wrapped(self.screen())


def wait_for(is_so, seconds=20):
    end = time.time() + seconds
    while not is_so() and time.time() < end:
        time.sleep(0.1)
    return is_so()


def role_setting(t, label, attempts=30):
    """Select a setting in the left pane of a role page."""
    t.key("g", wait=0.1)
    for _ in range(attempts):
        if re.search(rf"(?m)^› {re.escape(label)}(?:$|\s)", t.screen()):
            return True
        t.key("j", wait=0.04)
    return False


def on_role_choice(t, value):
    """Whether the inline editor cursor is on the choice with this value."""
    for line in t.screen().split("\n"):
        if "│" in line:
            right = line.split("│", 1)[1]
            if "›" in right and re.search(r"\b" + re.escape(value) + r"\b", right):
                return True
        elif re.match(r"^\s*›", line) and re.search(r"\b" + re.escape(value) + r"\b", line):
            return True
    return False


def role_choice(t, value, attempts=20):
    """Move the inline editor cursor to a choice and return whether it was found."""
    for _ in range(attempts):
        t.key("k", wait=0.02)
    for _ in range(attempts):
        if on_role_choice(t, value):
            return True
        t.key("j", wait=0.03)
    return False


def upgraded(url):
    """Homebrew installs each version in its own directory, repoints the links and deletes the
    old one."""
    h = Home(url)
    h.ask("-n", "earlier", "What came first?", replies=["The egg."])
    prefix = tempfile.mkdtemp(prefix="skein-prefix-", dir=h.dir)

    def install(version):
        kept = f"{prefix}/Cellar/skein/{version}"
        os.makedirs(kept)
        for name in ("skein", "skein-app"):
            shutil.copy(f"{BIN}/{name}", kept)
            os.symlink(f"{kept}/{name}", f"{prefix}/{name}.new")
            os.replace(f"{prefix}/{name}.new", f"{prefix}/{name}")

    install(1)
    t = Window(h, 110, 34, shell=True)
    t.type(f"{prefix}/skein")
    t.key("Enter", wait=0.2)
    ok("the application starts through a link", t.until("continues with earlier"), t.screen())
    # A thread of the old version is working during the upgrade.
    Model.replies[:] = [{"command": "sleep 3"}, {"subagents": [{"name": "one", "task": "Count."}]}, "Done without help."]
    subprocess.run([f"{prefix}/Cellar/skein/1/skein", "ask", "-d", "-n", "busy", "Work."], env=h.env, cwd=h.work, stdin=subprocess.DEVNULL, capture_output=True)
    install(2)
    shutil.rmtree(f"{prefix}/Cellar/skein/1")
    t.type("And what came next?")
    t.key("Enter", wait=0.6)
    s = t.flat()
    ok("a window of a removed version says how to continue", "no longer exists. If Skein was upgraded or moved, close this window and run skein again" in s, t.screen())
    ok("the message that couldn't be sent stays in the input line", "% And what came next?" in t.screen(), t.screen())
    ok("the thread that was working finishes", wait_for(lambda: "Done without help." in h.run("show", "busy")[1]), h.run("show", "busy"))
    ok("it reports why it can't start subagents", "Skein was upgraded or moved while this thread was working" in h.run("show", "-j", "busy")[1], h.run("show", "-j", "busy")[1][-1500:])
    ok("the start page doesn't suggest skein config", "not ready: close this window and run skein again" in s and "kept.." not in s, t.screen())
    t.close()
    t = Window(h, 110, 34, shell=True)
    t.type(f"{prefix}/skein")
    t.key("Enter", wait=0.4)
    ok("after a restart the unsent message is still there", t.until("% And what came next[?]"), t.screen())
    Model.replies[:] = ["The hen."]
    t.key("Enter", wait=0.4)
    ok("and can be sent", t.until("The hen."), t.screen())
    t.close()


def many(url):
    """More threads than fit on the screen, in two directories."""
    h = Home(url)
    other = h.dir + "/elsewhere"
    os.makedirs(other)
    home = h.work
    for n in range(8):
        h.work = other
        h.ask("-n", f"far-{n}", f"What is far {n}?", replies=[f"Far answer {n}."])
        h.work = home
        h.ask("-n", f"near-{n}", f"What is near {n}?", replies=[f"Near answer {n}."])
    h.work = other
    h.ask("-n", "far-last", "What came last?", replies=["Only this."])
    h.work = home

    t = Window(h, 90, 17, desk=False)
    ok("Enter continues the last thread of this directory", t.until("continues with near-7") and "far-last" not in t.screen(), t.screen())
    t.type("/list")
    t.key("Enter", wait=0.4)
    s = t.screen()
    ok("with many threads each has one row, and the selected one also shows its answer",
       all(re.search(rf"(?m)^[› ] ● near-{n} +What is near {n}\?", s) for n in range(8)) and re.findall(r"Near answer \d", s) == ["Near answer 7"], s)
    ok("the counter above the list counts hidden threads", (n := re.search(r"(?m)^(\d) above", s)) and int(n[1]) + len(re.findall("What (?:is|came)", s)) == 11, s)
    t.key("Up", wait=0.2)
    ok("only the selected thread shows its answer", re.findall(r"Near answer \d", t.screen()) == ["Near answer 6"], t.screen())
    for _ in range(12):
        t.key("Up", wait=0.03)
    s = t.screen()
    ok("the list shows the three latest threads of another directory", re.search(r"(?m)^  ~/elsewhere +9 threads\n› +6 older\n +● far-6 .*\n +● far-7 .*\n +● far-last ", s), s)
    ok("the current directory follows the other directories", re.search(r"far-last.*\n\n  ~/work +8 threads\n +● near-0", s), s)
    t.key("Enter", wait=0.3)
    ok("Enter shows all threads of the other directory", "far-0" in t.screen() and "most recent only" in t.screen(), t.screen())
    t.key("Enter", wait=0.3)
    ok("Enter hides the older threads again", "far-0" not in t.screen() and "6 older" in t.screen(), t.screen())
    t.close()

    t = Window(h, 90, 24, desk=False, folder="/usr")
    ok("no thread is offered if none belongs to the current directory", t.until("What shall we do") and "continues with" not in t.screen(), t.screen())
    t.close()


def landing(url):
    """The landing screen continues the previous thread. An explicit new thread stays blank."""
    h = Home(url)
    talk = h.dir + "/.config/skein/roles/talk.json"
    json.dump({"routes": ["mock"], "system_prompt": "Talk."}, open(talk, "w"))
    h.ask("-n", "earlier", "What came first?", replies=["The egg."])

    t = Window(h, desk=False)
    ok(
        "on landing, empty Enter continues the previous thread and the status line does not announce a new thread",
        t.until("Enter continues with earlier") is not None
        and "Resume earlier with Enter, or type to start" in t.flat()
        and "mock · on this computer" in t.flat()
        and "a new thread" not in t.flat(),
        t.screen(),
    )
    t.type("x")
    ok(
        "typing flips both the hint and the status line to a new thread",
        t.until("Enter starts this as a new thread in ") is not None
        and "mock · on this computer · a new thread in ~/work" in t.flat()
        and "Resume earlier" not in t.flat()
        and "continues with earlier" not in t.flat(),
        t.screen(),
    )
    t.key("C-u", wait=0.3)
    ok(
        "clearing the line returns to the previous thread offer",
        t.until("Enter continues with earlier") is not None
        and "Resume earlier with Enter, or type to start" in t.flat()
        and "a new thread" not in t.flat(),
        t.screen(),
    )
    t.key("Right", wait=0.4)
    ok("→ on the landing screen opens the previous thread", t.until("Say something to earlier") is not None, t.screen())

    t.type("/new", wait=0.3)
    ok("/new alone offers to open a blank new thread", "Enter opens a new thread" in t.flat(), t.screen())
    t.key("Enter", wait=0.4)
    ok(
        "/new opens a blank new-thread composer",
        t.until("What shall we do") is not None
        and "Type a question to start a new thread" in t.flat()
        and "mock · on this computer · a new thread in ~/work" in t.flat()
        and "Resume earlier" not in t.flat()
        and "Enter continues with earlier" not in t.flat(),
        t.screen(),
    )
    n = Model.asked
    t.key("Right", wait=0.3)
    ok(
        "→ does nothing in an explicit new thread",
        "Say something to earlier" not in t.screen() and "What shall we do" in t.flat() and Model.asked == n,
        t.screen(),
    )
    t.key("Enter", wait=0.4)
    ok(
        "empty Enter in an explicit new thread stays blank and sends nothing",
        "What shall we do" in t.flat()
        and "a new thread in ~/work" in t.flat()
        and "Resume earlier" not in t.flat()
        and "Say something to earlier" not in t.screen()
        and Model.asked == n,
        t.screen(),
    )
    t.close()

    t = Window(h, desk=True)
    t.key("n", wait=0.3)
    ok(
        "n in the list opens a new-thread composer",
        "Type a question to start a new thread" in t.flat()
        and "Resume earlier" not in t.flat()
        and "What came first?" not in t.flat(),
        t.screen(),
    )
    t.key("Enter", wait=0.4)
    ok(
        "empty Enter in a new thread from the list never opens the previous thread",
        "What shall we do" in t.flat()
        and "a new thread in ~/work" in t.flat()
        and "Say something to earlier" not in t.screen()
        and "Enter continues with earlier" not in t.flat(),
        t.screen(),
    )
    t.close()

    t = Window(h, desk=False)
    t.until("Enter continues with earlier")
    t.type("/role talk", wait=0.3)
    t.key("Enter", wait=0.4)
    ok(
        "choosing a role for a new thread turns the landing screen into a new-thread composer",
        t.until("role talk · a new thread in ~/work") is not None
        and "Resume earlier" not in t.flat()
        and "What came first?" not in t.flat()
        and "Enter continues with earlier" not in t.flat(),
        t.screen(),
    )
    t.close()
    shutil.rmtree(h.dir)


# DESIGN.md WORK-05
def one_thread(url):
    """One thread through the shell and the application: answers, references, costs and sources."""
    h = Home(url)
    open(h.work + "/lib/a.rs", "w").write("".join(f"fn step_{n}() {{}}\n" for n in range(1, 31)))

    t = Window(h, desk=False)
    # The first start of a new build can take a moment.
    ok("the application starts with an empty input line", t.until(r"What shall we do\?"), t.screen())
    t.type("/list")
    t.key("Enter", wait=0.3)
    ok("an empty list says so and how to start a thread", "A clear desk." in t.screen() and "skein ask" in t.screen(), t.screen())
    t.key("q", wait=0.4)
    ok("q quits", "EXIT 0" in t.screen(), t.screen())
    ok("looking at an empty list creates no files", not os.path.exists(h.dir + "/.local"), os.listdir(h.dir))
    t.close()

    said = "Step 5 is at `lib/a.rs:5`.\n\n```rust\nfn step_5() {}\n```\n"
    first, code, out, err = h.ask("Where is step five?", replies=[{"command": "nl -ba lib/a.rs"}, said])
    ok("the engine answers a question", code == 0 and "lib/a.rs:5" in out, err)
    evil = "Fine.\x1b]2;owned\x07\x1b[2J\n? forged\nzebracrossing"
    second = h.ask("Is this \x1b[31mred\x1b[0m?", replies=[evil])[0]
    third, code, _, _ = h.ask("Does it fail?", replies=["FAIL"])
    ok("a rejected request exits with 1", code == 1)

    before, asked = h.everything(), Model.asked
    t = Window(h)
    s = t.screen()
    ok("the list shows the threads in order of creation", 0 < s.find("● " + first) < s.find("● " + second) < s.find("× " + third), s)
    ok("a list entry shows the question, answer and state", "Where is step five?" in s and "Step 5 is at" in s and re.search(third + r"\s+failed", s) and "500" in s, s)
    ok("the start screen reports a failed thread", f"1 failed: {third}" in t.flat() and "Nothing needs your attention" not in t.flat(), s)
    t.type("/show " + first)
    t.key("Enter", wait=0.3)
    s = t.screen()
    ok("an opened conversation shows commands and answers", "% Where is step five?" in s and "nl -ba lib/a.rs" in s and "fn step_5() {}" in s, s)
    t.key("Right", "Enter", wait=0.3)
    ok("a source reference opens the file at its line", re.search(r"(?m)^› +5 .*step_5", t.screen()), t.screen())
    t.key("Escape", "Escape", wait=0.3)
    t.type("/queue x")
    ok("/queue sends the message now if the thread is not working", "Enter sends this to step-five now, because it is not working" in t.flat(), t.screen())
    t.key("C-u")
    for word, way in (("help", "/help shows"), ("quit", "To quit: /quit"), ("exit", "To quit: /quit"), ("-h", "/help shows"), ("--help", "/help shows")):
        t.type(word)
        t.key("Enter", wait=0.2)
        ok(f"{word}: is not sent, and the hint names the command", "Not sent" in t.flat() and way in t.flat() and Model.asked == asked, t.screen())
        t.key("C-u")
    t.type("- a list item")
    ok("text that begins with a dash can be sent", "Enter sends this to" in t.flat(), t.screen())
    t.key("C-u")
    t.key("C-c")
    ok("Ctrl-C does not offer to stop an idle thread", "/stop" not in t.screen(), t.screen())
    t.type("/search zebracrossing")
    ok("search includes conversations that were never opened", t.until(f"Enter opens {second}", 5), t.screen())
    t.key("Enter", wait=0.3)
    s = t.screen()
    ok("model output can't control the terminal or imitate Skein's messages", "owned" not in t.tmux("display", "-p", "-t", "t", "#{pane_title}") and "zebracrossing" in s and not re.search(r"(?m)^\? forged", s), s)
    t.type("/show " + first)
    t.key("Enter", wait=0.3)
    t.type("/1")
    t.key("Enter", wait=0.3)
    ok("a command page shows its resource usage", re.search(r"exit 0 · \d+ ms · processor \d+ ms · memory [\d,]+ (kB|MB)", t.screen()), t.screen())
    t.type("/cost " + first)
    t.key("Enter", wait=0.3)
    ok("/cost shows the total resource usage of a thread", re.search(r"Commands +1 · \d+ ms CPU time · peak memory of one process [\d,]+ (kB|MB)", t.screen()), t.screen())
    for page in ("/cost", "/cost " + first, "/sources " + first, "/show " + first, "/show", "/list"):
        t.type(page, wait=0.05)
        t.key("Enter", wait=0.2)
        ok(f"{page.split()[0]} opens a page", re.search(r"(?m)^%|← |Enter opens", t.screen()) and "EXIT" not in t.screen(), t.screen())
    t.key("q", wait=0.4)
    ok("the application quits", "EXIT 0" in t.screen(), t.screen())
    t.close()
    ok("viewing pages writes nothing and sends no request", h.everything() == before and Model.asked == asked, set(h.everything().items()) ^ set(before.items()))

    run = h.run
    code, desk, _ = run("list")
    ok("skein list prints one line per thread", code == 0 and [l.split()[0] for l in desk.splitlines()] == [first, second, third] and "\x1b" not in desk, desk)
    data = json.loads(run("list", "-j")[1])["threads"]
    ok("skein list --json prints the threads as data", [a["name"] for a in data] == [first, second, third] and data[0]["answer"].strip() == said.strip(), data)
    if shutil.which("zsh"):
        z = Window(h, 100, 24, shell=True)
        z.type(f"PATH={os.path.dirname(SKEIN)}:$PATH PS1='> ' exec zsh -f -i")
        z.key("Enter", wait=0.4)
        z.type(f"fpath=({check.ROOT} $fpath); autoload -Uz compinit; compinit -u -d {h.dir}/zcompdump; clear")
        z.key("Enter", wait=1)
        for typed, whole in (("skein ref", "refresh"), (f"skein show {first[:7]}", first), (f"skein model {first} ", "mock"), ("skein ask -r l", "look"), ("skein role rev", "review"), ("skein ask Look at li", "lib/")):
            z.type(typed)
            z.key("Tab", wait=0)
            ok(f"zsh completes {typed!r}", z.until(re.escape(typed.rsplit(" ", 1)[0] + " " + whole)), z.screen())
            z.key("C-c", wait=0.2)
        z.close()
        os.remove(h.dir + "/zcompdump")
    code, text, err = run("show", first)
    ok("skein show prints the question, commands and answer", code == 0 and not err and "% Where is step five?" in text and "nl -ba lib/a.rs" in text and "Step 5 is at" in text, text + err)
    ok("skein show prints the cost and no notice about unchanged sources", text.rstrip().endswith("Cost: $0") and "Sources that should be checked" not in text, text)
    ok("a unique prefix identifies a thread", run("show", first[:6])[1] == text)
    ok("skein show prints the same text on a terminal", "Step 5 is at" in (t := Window(h, args="show " + first, desk=False)).screen() and "EXIT 0" in t.screen(), t.screen())
    t.close()
    ok("skein show -f exits at once for a finished thread", run("show", "-f", first)[:2] == (0, text), run("show", "-f", first))
    ok("skein show removes terminal control sequences", not re.search(r"[\x00-\x09\x0b-\x1f\x7f]", run("show", second)[1]), repr(run("show", second)[1]))
    ok("skein show -l prints the last answer verbatim", run("show", "-l", first)[1].strip() == said.strip(), run("show", "-l", first))
    code, text, _ = run("show", "-f", third)
    ok("skein show -f on a failed thread exits with 1 and names the retry command", code == 1 and "try: skein retry " + third in text, text)
    code, text, _ = run("search", "zebracrossing")
    ok("skein search prints the matching thread", code == 0 and text == second + ": zebracrossing\n", text)
    for args in (["show", "nobody"], ["show"], ["show", "-x", first]):
        code, out, err = run(*args)
        ok(f"{' '.join(args)}: is rejected", code == 2 and not out and err.startswith("skein: "), (code, out, err))
    t = Window(h, desk=False)
    t.type("/show " + first)
    t.key("Enter", wait=0.4)
    ok("the notice about changed sources is absent while the source is unchanged", "Step 5 is at" in t.screen() and "has changed" not in t.flat(), t.screen())
    t.close()
    os.rename(h.work + "/lib/a.rs", h.work + "/lib/b.rs")
    t = Window(h, desk=False)
    t.type("/show " + first)
    t.key("Enter", wait=0.4)
    ok("an old answer reports a cited source that has changed", "This source has changed since it was cited: lib/a.rs:5. See /sources." in t.flat(), t.screen())
    t.close()
    text = run("show", first)[1]
    ok("skein show names a cited line that no longer exists", "Sources that should be checked again:\nlib/a.rs:5" in text, text)
    os.rename(h.work + "/lib/b.rs", h.work + "/lib/a.rs")

    # A file that the application does not open is not reported as changed.
    os.makedirs(h.work + "/.hidden")
    shutil.copy(h.work + "/lib/a.rs", h.work + "/.hidden/a.rs")
    closed = h.ask("And the hidden one?", replies=[{"command": "nl -ba .hidden/a.rs"}, "It is at .hidden/a.rs:5."])[0]
    t = Window(h, desk=False)
    t.type("/show " + closed)
    t.key("Enter", wait=0.4)
    ok("a file the application may not open is not reported as changed", "It is at .hidden/a.rs:5" in t.flat() and "has changed" not in t.flat(), t.screen())
    t.close()
    text = run("show", closed)[1]
    ok("skein show says that it can't check a file it may not open", "Skein doesn't open this file, so it can't determine" in " ".join(text.split()) and "not usable here" not in text, text)
    ok("the thread is deleted", run("rm", closed)[0] == 0)
    shutil.rmtree(h.work + "/.hidden")

    # A file name is linked wherever it occurs if it is unambiguous.
    open(h.work + "/notes.md", "w").write("# Notes\n\nThe fifth step: lib/a.rs:5.\nNo file: lib/none.rs:5.\n")
    os.makedirs(h.work + "/part/src/lib")
    open(h.work + "/part/src/x.md", "w").write("It is at lib/a.rs:5.\n")
    open(h.work + "/part/src/lib/a.rs", "w").write("another\n" * 9)
    os.rename(h.work + "/part/src/lib", h.work + "/part/lib")
    linked = h.ask("Where is it named?", replies=[{"command": "grep -rn 'step_5()' lib"}, "See notes.md:3."])[0]
    moves = ("cd lib; echo lib/a.rs:5", "find lib -name a.rs -execdir echo lib/a.rs:5 ';'", "grep -c 'lib/a.rs:5\\|step' lib/a.rs notes.md", "for i in 1 2 3; do echo lib/a.rs:5; done")
    listed = h.ask("Which file is it?", replies=[{"command": "grep -rl 'step_5()' lib"}, "That one."])[0]
    two = h.ask("Which of the two?", replies=["See part/src/x.md:1."])[0]
    both = h.ask("Who names it?", replies=[{"command": "grep -rn 'fifth\\|step_5()' notes.md lib"}, "Two."])[0]
    plain = h.ask("Nothing?", replies=[{"command": "true"}, "Nothing."])[0]
    moved = [h.ask("And from in there?", replies=[{"command": c}, "The same."])[0] for c in moves]
    t = Window(h, desk=False)
    for x in moved:
        t.type("/show " + x)
        t.key("Enter", wait=0.4)
        t.key("C-o", wait=0.3)
        ok("ambiguous output text is not a link", re.search(r"(?m)^  lib/a.rs:\d", t.screen()) and "Enter opens" not in t.screen(), t.screen())
    t.type("/show " + listed)
    t.key("Enter", wait=0.4)
    t.key("C-o", wait=0.3)
    ok("a listed file name is a link", "Enter opens lib/a.rs" in t.flat(), t.screen())
    t.type("/show " + both)
    t.key("Enter", wait=0.4)
    t.key("C-o", wait=0.3)
    ok("a row of search output links to its file, not to text within the row", "Enter opens notes.md at 3" in t.flat() and "step: lib/a.rs:5." in t.tmux("capture-pane", "-p", "-e", "-t", "t"), t.screen())
    t.type("/show " + plain)
    t.key("Enter", wait=0.4)
    ok("no link hint is shown on a page without links", "Nothing." in t.screen() and "choose what to open" not in t.screen(), t.screen())
    t.type("/show " + linked)
    t.key("Enter", wait=0.4)
    ok("the hint below an answer says how to open a reference", "→ choose what to open" in t.screen(), t.screen())
    t.key("Right", wait=0.3)
    ok("the reference in the answer is selected first", "Enter opens notes.md at 3" in t.flat(), t.screen())
    t.key("Space", wait=0.2)
    ok("Space scrolls the page and is not typed", "Enter opens" in t.screen(), t.screen())
    t.key("Enter", wait=0.3)
    ok("the referenced line is selected", re.search(r"(?m)^› ?.*3  The fifth step", t.screen()), t.screen())
    t.key("Down", wait=0.2)
    ok("a file name within a file is a link", "Enter opens lib/a.rs at 5" in t.flat(), t.screen())
    # The user's editor: this one records its arguments and appends a word to the text.
    editor = h.dir + "/editor"
    open(editor, "w").write(f"#!/bin/sh\necho \"$@\" > {h.dir}/given\ncase $1 in (*.md) echo 'and why' >> $1;; esac\n")
    os.chmod(editor, 0o700)
    e = Window(h, 100, 24, env=f"EDITOR={editor}", desk=False)
    given = lambda: open(h.dir + "/given").read().split()
    e.type("/show " + first)
    e.key("Enter", wait=0.4)
    e.type("Tell me")
    e.key("C-g", wait=0.6)
    ok("text written in the editor returns to the input line unsent", re.search(r"(?m)^% Tell me *$", e.screen()) is None and "% Tell meand why" in e.screen() and "Enter sends this" in e.flat(), e.screen())
    ok("the temporary file of the editor is deleted", given()[0].endswith(".md") and not os.path.exists(given()[0]), given())
    e.key("C-u", wait=0.2)
    e.key("Right", wait=0.4)
    e.key("Enter", wait=0.4)
    line = re.search(r"(?m)^› +(\d+)", e.screen())
    e.key("C-g", wait=0.6)
    ok("e opens the file in the editor at the selected line", line and given() == ["+" + line[1], h.work + "/lib/a.rs"], e.screen() + str(given()))
    ok("the selected line is preserved after the editor exits", re.search(r"(?m)^› +" + line[1], e.screen()), e.screen())
    e.close()
    os.remove(editor)
    os.remove(h.dir + "/given")
    t.key("i")
    t.type("why?")
    ok("a question typed on a source page refers to the selected line", "Enter asks this about notes.md:3" in t.flat(), t.screen())
    t.key("C-u", "Escape", wait=0.1)
    t.key("Down", wait=0.2)
    ok("the next line is selected", "lib/a.rs at 5" not in t.flat(), t.screen())
    t.key("Down", wait=0.2)
    ok("the name of a nonexistent file is not a link", "Enter opens" not in t.flat(), t.screen())
    t.key("Up", "Enter", wait=0.3)
    ok("Enter opens the linked file at its line", re.search(r"(?m)^› ?.*5  .*step_5", t.screen()), t.screen())
    t.type("/show " + linked)
    t.key("Enter", wait=0.4)
    t.key("Right", wait=0.3)
    t.key("C-o", wait=0.3)
    ok("a file name in command output links to its line", "ran" in t.screen() and "Enter opens lib/a.rs at 5" in t.flat(), t.screen())
    t.key("Right", wait=0.3)
    ok("→ opens a link like Enter", re.search(r"(?m)^› ?.*5  .*step_5", t.screen()), t.screen())
    t.type("/show " + two)
    t.key("Enter", wait=0.4)
    t.key("Right", wait=0.3)
    t.key("Enter", wait=0.3)
    t.key("Down", wait=0.2)
    ok("a file name that matches two files is not a link", "It is at lib/a.rs:5" in t.screen() and "Enter opens" not in t.screen(), t.screen())
    t.type("/sources " + linked)
    t.key("Enter", wait=0.3)
    ok("an entry of /sources is a link", "Enter opens notes.md at 3" in t.flat(), t.screen())
    t.close()
    ok("the threads are deleted", all(run("rm", x)[0] == 0 for x in (linked, both, two, listed, plain, *moved)))
    os.remove(h.work + "/notes.md")
    shutil.rmtree(h.work + "/part")
    asked = Model.asked

    # Work that continues in a different process while the user is watching.
    Model.replies[:] = [{"command": "ls lib"}, ("Late, ", "but here.")]
    Model.hold.clear()
    p = h.run("ask", "What takes long?", wait=False)
    while Model.asked < asked + 2:
        time.sleep(0.05)
    fourth = json.loads(run("list", "-j")[1])["threads"][-1]["name"]
    t = Window(h)
    ok("a thread started in another window is shown as working", re.search(fourth + r"\s+working", t.screen()) and re.search(r"1 working. As of \d\d:\d\d. Ctrl-L refreshes.", t.screen()), t.screen())
    t.key("Enter", wait=0.3)
    ok("a working thread shows its commands and partial response", "ls lib" in t.screen() and "Late," in t.screen() and re.search(r"writing .*since \d\d:\d\d", t.screen()) and "request interrupted" not in t.screen(), t.screen())
    lock = f"{h.state}/threads/look/{fourth}/writer.lock"
    os.chmod(lock, 0)
    text = " ".join(run("show", fourth)[1].split())
    ok("if the state can't be determined, skein show does not report an end", "may still be working" in text and "Stopped" not in text and "try:" not in text, text)
    ok("if the state can't be determined, skein list shows unknown", re.search(fourth + r" +unknown ", run("list")[1]), run("list")[1])
    os.chmod(lock, 0o600)
    f, g = h.run("show", "-f", fourth, wait=False), h.run("show", "-fl", fourth, wait=False)
    time.sleep(0.5)
    Model.hold.set()
    p.wait(30)
    out = f.communicate(timeout=10)[0]
    ok("skein show -f follows a thread until the work ends", f.returncode == 0 and out == run("show", fourth)[1] and out.count("Late, but here.") == 1, out)
    ok("skein show -fl waits and prints the answer once", g.communicate(timeout=10)[0] == "Late, but here.\n" and g.returncode == 0)
    ok("the open conversation shows the answer without a key press", t.until("Late, but here."), t.screen())
    t.key("C-l", wait=0.4)
    s = t.history()
    ok("refreshing preserves the printed text and adds nothing twice", s.count("Late, but here.") == 1 and s.count("│ $ ls lib") == 1 and "thinking" not in t.screen(), s)
    t.key("Left", wait=0.3)
    ok("the list shows the thread as finished", re.search(fourth + r"\s+finished", t.screen()) and "Nothing is running." in t.screen(), t.screen())
    t.close()

    # Killed while working.
    unknown = lambda: int(run("cost")[1].splitlines()[-1].split()[2].replace("-", "0"))
    costs = unknown()
    Model.replies[:] = [("Too ", "late.")]
    Model.hold.clear()
    n = Model.asked
    p = h.run("ask", "What was lost?", wait=False)
    while Model.asked == n:
        time.sleep(0.05)
    # The working process and its follower.
    fifth_name = json.loads(run("list", "-j")[1])["threads"][-1]["name"]
    h.kill_worker(fifth_name, p)
    fifth = json.loads(run("list", "-j")[1])["threads"][-1]
    ok("a killed engine leaves the thread stopped, with the outcome unknown", fifth["state"] == "stopped" and "request interrupted; delivery and outcome unknown" in fifth["detail"], fifth)
    ok("skein cost counts the interrupted request as unknown", unknown() == costs + 1, run("cost")[1])
    t = Window(h)
    t.key("Enter", wait=0.4)
    ok("the application shows the unknown outcome and offers /retry", "/retry continues" in t.flat() and "request interrupted; delivery and outcome unknown" in t.flat(), t.screen())
    t.type("/retry")
    ok("/retry warns that the last request may already have been billed", "repeats the last request, which may already have been billed" in t.flat(), t.screen())
    t.key("C-u")
    resume_command = fifth["resume_command"].split()
    Model.replies[:] = ["Found again."]
    Model.hold.set()
    ok("the suggested command continues the thread", resume_command[0] == "skein" and run(*resume_command[1:])[0] == 0, resume_command)
    t.key("C-l", wait=0.4)
    s = t.history()
    ok("the application shows the continued work once", s.count("Found again.") == 1, s)
    t.close()

    # Killed during a command and then resumed: later output is not hidden behind that command.
    Model.replies[:] = [{"command": "sleep 20; echo a command long enough to have a page of its own"}]
    n = Model.asked
    p = h.run("ask", "What about the command?", wait=False)
    while Model.asked == n:
        time.sleep(0.05)
    name = json.loads(run("list", "-j")[1])["threads"][-1]["name"]
    events = lambda name: [json.loads(l) for l in run("show", "-j", name)[1].splitlines()]
    while not any(e["event"] == "tool" for e in events(name)):
        time.sleep(0.05)
    h.kill_worker(name, p)
    Model.replies[:] = ["Went on without it."]
    code, _, err = run("retry", name)
    t = Window(h)
    t.key("Enter", wait=0.4)
    s = t.screen()
    ok("the thread continues after a command with an unknown outcome", code == 0 and "outcome unknown" in s and "Went on without it." in s, err + s)

    t.type("/1")
    t.key("Enter", wait=0.3)
    ok("the duration of a lost command is shown as unknown, not as zero", re.search(r"(?m)^  outcome unknown$", t.screen()) and t.screen().startswith("ran"), t.screen())
    t.key("Escape", wait=0.3)

    # Meanwhile, a different window continues the thread.
    h.ask(name, "And then?", replies=["Newer words."], word="reply")
    t.type("/show")
    t.key("Enter", wait=0.4)
    ok("a conversation page reloads its thread and shows when it was checked", "Newer words." in t.screen() and re.search(r"last checked \d\d:\d\d", t.screen()), t.screen())
    t.close()

    journal = f"{h.state}/threads/look/{second}/journal.hlog"
    whole = open(journal, "rb").read()
    open(journal, "wb").write(whole[:-7])
    t = Window(h)
    ok("the list reports a damaged thread", re.search(second + r"\s+damaged", t.screen()) and "1 damaged: " + second in t.screen(), t.screen())
    t.type("/show " + second)
    t.key("Enter", wait=0.3)
    ok("a damaged thread is shown up to the damaged record", "The thread is damaged" in t.flat() and "The part shown above is still readable" in t.flat(), t.screen())
    t.close()
    open(journal, "wb").write(whole)

    # Gossamer stays away after each restart, whichever session dismissed her.
    pixels = lambda t: bool(re.search("[▀▄█]", t.screen()))
    t = Window(h, h=40)
    ok("the goose is visible while nothing is running", pixels(t), t.screen())
    t.type("/goose")
    t.key("Enter", wait=0.3)
    ok("/goose dismisses the goose", not pixels(t), t.screen())
    t.close()
    t = Window(h, h=40)
    ok("the goose stays dismissed after a restart", not pixels(t), t.screen())
    t.close()
    t = Window(h, h=40)
    t.type("/goose")
    t.key("Enter", wait=0.3)
    ok("/goose calls the goose back", pixels(t), t.screen())
    if sys.platform == "darwin":
        time.sleep(1)
        pid = int(t.tmux("display", "-p", "-t", "t", "#{pane_pid}"))
        pid = int(subprocess.run(["pgrep", "-P", str(pid)], capture_output=True, text=True).stdout.split()[0])
        a = measure.usage(pid)
        time.sleep(10)
        b = measure.usage(pid)
        ok(f"an idle list uses no CPU time: {b[1] - a[1]} wakeups in 10 s, {b[2]:.1f} MB", b[1] - a[1] <= 1 and b[0] - a[0] < 1, (a, b))
    t.close()

    for w, high in [(5, 3), (16, 6), (24, 8), (36, 12), (200, 60)]:
        t = Window(h, w, high)
        t.key("Enter", "Right", "Left", "Left", wait=0.2)
        lines = t.screen().split("\n")
        ok(f"{w}x{high}: the application does not crash", "EXIT" not in t.screen() and "panick" not in t.history() and max(map(len, lines)) <= w, t.screen())
        t.close()

    acting(h)

    # Without the engine, or with a different version.
    alone = tempfile.mkdtemp(prefix="skein-alone-")
    shutil.copy(BIN + "/skein-app", alone)
    r = subprocess.run([alone + "/skein-app", "show", "x"], env=h.env, capture_output=True, text=True)
    ok("the application reports a missing skein executable", r.returncode == 2 and "/skein no longer exists" in r.stderr, r)
    for what, prints in (("different versions", '{"v": 1, "event": "state"}'), ("no data", "hello")):
        open(alone + "/skein", "w").write(f"#!/bin/sh\necho '{prints}'\n")
        os.chmod(alone + "/skein", 0o755)
        r = subprocess.run([alone + "/skein-app", "show", "x"], env=h.env, capture_output=True, text=True)
        ok(f"{what} is rejected", r.returncode == 2 and not r.stdout, r)
    stands = lambda r: json.dumps({"v": 2, "thread": "0" * 32, "event": "state", **r}) + "\n"
    row = {"name": "x", "role": "look", "state": "finished", "detail": None, "asked": "q", "answer": "a", "began_unix_ms": 1, "changed_unix_ms": 1, "resume_command": None, "resume_action": None, "needs": None, "folder": None, "resend": False, "records": 1, "id": "", "away": False, "new_provider": None, "new_price": None, "new_route": None, "subagent": False, "waiting": [], "effort_used": None, "context_measured": None, "context_estimated": 0, "context_limit": None}
    for gone in ("name", "role", "state", "asked", "changed_unix_ms", "resume_command", "id", "away", "new_provider", "effort_used", "context_measured", "context_limit"):
        part = {k: v for k, v in row.items() if k != gone}
        open(alone + "/skein", "w").write("#!/bin/sh\necho '" + stands(part).strip() + "'\n")
        r = subprocess.run([alone + "/skein-app", "show", "x"], env=h.env, capture_output=True, text=True)
        ok(f"thread data without {gone} is rejected", r.returncode == 2 and gone in r.stderr and not r.stdout, r)
    json.dump({"skein_list": 2, "threads": [row]}, open(alone + "/desk", "w"))
    open(alone + "/x", "w").write(check.told([{"kind": "open"}, {"kind": "say", "text": "q"}]))
    open(alone + "/skein", "w").write(f"#!/bin/sh\n[ $1 = list ] && exec cat {alone}/desk\nexec cat {alone}/$3\n")
    r = subprocess.run([alone + "/skein-app", "show", "x"], env=h.env, capture_output=True, text=True)
    ok("thread data without a state is rejected", r.returncode == 2 and "different versions" in r.stderr and not r.stdout, r)

    # Records with unusual but valid content: subscription and metered routes, a time in the far
    # future, and very large amounts.
    model = lambda i, api: {"kind": "intent", "id": i, "effect": {"effect": "model", "api": api, "base_url": "http://x", "params": {"model": "m"}}}
    done = lambda i, bill, ms=5: {"kind": "receipt", "id": i, "duration_ms": ms, "outcome": {"outcome": "model", "status": "completed", "text": f"answer {i}", "tool_calls": [], "billing": bill}}
    say = lambda t: {"kind": "say", "text": t}
    odd = {
        "mixed": [say("q"), model("a", "responses"), done("a", {"status": "not_metered"}), say("r"), model("b", "chat"), {"event": "lost", "id": "b", "cost": {"kind": "unknown"}}, {"event": "stopped", "reason": "broke_off", "by_user": False, "why": "x"}],
        "ahead": [say("q"), model("a", "chat"), done("a", {"status": "settled", "cost_picos": 2**63}, 2**63), say("r"), model("b", "chat"), done("b", {"status": "settled", "cost_picos": 2**63}, 2**63)],
        "guess": [say("q"), model("a", "chat"), done("a", {"status": "settled", "cost_picos": 2**63}, 1500)] + [x for i in "bcd" for x in (say(i), model(i, "chat"), done(i, {"status": "unknown", "reason": "x"}, 1500))],
        "quick": [say("q"), {"kind": "intent", "id": "t", "effect": {"effect": "tool", "function": {"name": "exec", "arguments": json.dumps({"command": "ls"})}}}, {"kind": "receipt", "id": "t", "duration_ms": 0, "outcome": {"outcome": "tool", "ran": True, "error": None, "content": json.dumps({"exit_code": 0, "output": "x"})}}, model("a", "chat"), done("a", {"status": "unknown", "reason": "x"})],
        "used": [say("q")] + [x for i, u, ok in (("k", {"user_us": 1500000, "system_us": 500000, "peak_rss_bytes": 90000000}, True), ("l", None, True), ("n", {"user_us": 1000000, "system_us": 0}, True), ("o", None, False)) for x in ({"event": "tool", "id": i, "name": "exec", "argument": i}, {"event": "tool_end", "id": i, "ms": 5 if ok else 0, "ok": ok, "end": "exit 0" if ok else "refused", "output": "", "omitted_bytes": 0, "used": u})] + [model("a", "chat"), done("a", {"status": "unknown", "reason": "x"})],
        "later": [say("laterword"), model("a", "chat"), done("a", {"status": "unknown", "reason": "x"})],
    }
    rows = [{**row, "name": n, "began_unix_ms": i + 1} for i, n in enumerate(odd)]
    json.dump({"skein_list": 2, "threads": rows}, open(alone + "/desk", "w"))
    for r, (n, records) in zip(rows, odd.items()):
        open(f"{alone}/{n}", "w").write(check.told([{"kind": "open"}] + records) + stands(r))
    open(alone + "/skein", "w").write(f"#!/bin/sh\n[ $1 = list ] && exec cat {alone}/desk\nexec cat {alone}/$3\n")
    app = lambda *a: subprocess.run([alone + "/skein-app", *a], env=h.env, capture_output=True, text=True)
    cost = lambda n: app("show", n).stdout.rstrip().splitlines()[-1]
    ok("a lost request on a metered route has an unknown cost, even after subscription use", cost("mixed") == "Cost: 1 request at unknown cost + 1 request on your subscription", cost("mixed"))
    ok("a timestamp in the far future hides no thread", "answer b" in app("show", "ahead").stdout and "laterword" in app("show", "later").stdout, app("show", "later"))
    ok("a timestamp in the far future does not produce a false duration", app("show", "ahead").stdout.count("2562047788015 h") == 2, app("show", "ahead").stdout)
    ok("a cost total saturates instead of overflowing", "$18446744.07" in cost("ahead"), cost("ahead"))
    t = Window(h, shell=True)
    t.type(f"{alone}/skein-app")
    t.key("Enter", wait=0.6)
    t.type("/show quick")
    t.key("Enter", wait=0.4)
    t.type("/1")
    t.key("Enter", wait=0.4)
    ok("a recorded value of zero is displayed as zero", "exit 0 · 0 ms" in t.screen(), t.screen())
    ok("a value that was not recorded is not displayed", "processor" not in t.screen(), t.screen())
    t.type("/cost used")
    t.key("Enter", wait=0.4)
    ok("a total says how many commands lack a value and excludes rejected ones", "3 · at least 3.0 s CPU time, unknown for 1 · peak memory of one process 90 MB" in t.flat(), t.screen())
    t.close()

    # A slow read for a search finishes after a newer one of the same conversation.
    old, new = {**row, "name": "x"}, {**row, "name": "x", "answer": "NEWER", "changed_unix_ms": 2}
    talk = lambda *r: check.told([{"kind": "open"}, say("q"), model("a", "chat"), done("a", {"status": "unknown", "reason": "x"}), *r])
    more = [say("r"), model("b", "chat"), {**done("b", {"status": "unknown", "reason": "x"}), "outcome": {"outcome": "model", "status": "completed", "text": "NEWER", "tool_calls": [], "billing": {"status": "unknown", "reason": "x"}}}]
    json.dump({"skein_list": 2, "threads": [old]}, open(alone + "/desk", "w"))
    open(alone + "/old", "w").write(talk() + stands(old))
    open(alone + "/new", "w").write(talk(*more) + stands(new))
    open(alone + "/skein", "w").write(f"#!/bin/sh\ncd {alone}\n[ $1 = list ] && exec cat desk\n[ $1 = model -o $1 = role ] && exit 1\nmkdir once 2>/dev/null && {{ sleep 1.5; exec cat old; }}\nexec cat new\n")
    t = Window(h, shell=True)
    t.type(f"{alone}/skein-app")
    t.key("Enter", wait=0.5)
    t.type("/search q")
    t.key("C-u")
    t.type("/show x")
    t.key("Enter", wait=2)
    t.key("C-l", wait=0.4)
    ok("an older refresh does not replace or repeat a newer one", t.history().count("NEWER") == 1, t.history())
    t.close()
    # The older of two concurrent refreshes fails.
    os.rmdir(alone + "/once")
    open(alone + "/skein", "w").write(f"#!/bin/sh\ncd {alone}\n[ $1 = list ] && exec cat desk\n[ $1 = model -o $1 = role ] && exit 1\nmkdir once 2>/dev/null && {{ sleep 1.5; exit 1; }}\nexec cat new\n")
    t = Window(h, shell=True)
    t.type(f"{alone}/skein-app")
    t.key("Enter", wait=0.5)
    t.type("/search q")
    t.key("C-u")
    t.type("/show x")
    t.key("Enter", wait=2)
    t.type("/search q")
    ok("an outdated error is removed", t.until("Enter opens", 3) and "some threads could not be read" not in t.flat(), t.screen())
    t.close()
    shutil.rmtree(alone)
    shutil.rmtree(h.dir)


def anchoring(url):
    """The input line is at the bottom, and the scrollback holds only the conversation."""
    h = Home(url)
    Model.replies[:] = ["Short answer.", "\n".join(f"line {i}" for i in range(40)), "Last one."]
    t = Window(h, 100, 24, desk=False)
    t.until(r"\S")
    lines = lambda: [i for i, l in enumerate(t.tmux("capture-pane", "-p", "-t", "t").split("\n")) if l.strip()]
    last = lambda: lines()[-1]
    ok("an empty window shows its start page at the top and the hints in its last row", lines()[0] == 0 and last() == 23, t.screen())
    t.type("Hello")
    t.key("Enter")
    t.until("Short answer")
    time.sleep(0.4)
    s = t.screen()
    ok("a short conversation begins at the top, with the hints in the last row", last() == 23 and s.index("Short answer") < s.index("Say something to") and re.search(r"●.*\n(\s*\n){5}", s), s)
    t.size(100, 34)
    time.sleep(0.4)
    ok("the hints move to the last row of a taller window", last() == 33, t.screen())
    t.type("?", wait=0.3)
    t.key("Escape", wait=0.3)
    ok("closing a menu restores the position", last() == 33 and "Short answer." in t.screen(), t.screen())
    t.size(90, 18)
    time.sleep(0.4)
    ok("a short conversation stays visible in a smaller window", last() == 17 and "Short answer." in t.screen(), t.screen())
    t.type("More")
    t.key("Enter")
    t.until("line 39")
    time.sleep(0.4)
    s = t.history()
    ok("the scrollback contains each line once, without gaps or hints", all(s.count(f"  line {i}\n") == 1 for i in range(40)) and re.search(r"line 0\n  line 1\n", s) and s.count("Say something to") == 1, s)
    t.type("/quit")
    t.key("Enter", wait=0.5)
    ok("quitting leaves no hints and no terminal replies behind", "Say something to" not in t.screen() and ";1R" not in t.screen() and "EXIT 0" in t.screen(), t.screen())
    t.close()

    # Launching Skein after prior shell output clears the visible screen so Skein fills the window
    # from the top row down to the bottom hints while preserving prior shell output in scrollback.
    dirty = Window(h, 100, 24, shell=True)
    dirty.type("seq 1 15")
    dirty.key("Enter", wait=0.3)
    dirty.until("15")
    dirty.type(f"{SKEIN}")
    dirty.key("Enter", wait=0.4)
    dirty.until("last checked")
    dlines = [i for i, l in enumerate(dirty.tmux("capture-pane", "-p", "-t", "t").split("\n")) if l.strip()]
    ok(
        "launching after prior shell output clears the viewport and fills the window",
        dlines[0] == 0 and dlines[-1] == 23 and "15" not in dirty.screen() and "15" in dirty.history(),
        dirty.screen(),
    )
    dirty.type("/quit")
    dirty.key("Enter", wait=0.5)
    dirty.close()
    shutil.rmtree(h.dir)


# DESIGN.md PERM-09 PERM-10
def picking(url):
    """Models and roles in the menus: quick selection, and confirmation before permissions widen."""
    h = Home(url)
    conf = h.dir + "/.config/skein/"
    route = lambda name, **more: json.dump({"base_url": url, "model": name, "billing": "local", "stream": True, **more}, open(f"{conf}routes/{name}.json", "w"))
    route("near", efforts=["low", "high"])
    route("far", billing="metered")
    open(conf + "openrouter.key", "w").write("sk-planted")
    route("own", billing="metered", credential_file=conf + "openrouter.key", provider_only=["acme"])
    json.dump({"routes": ["mock", "near", "own"], "system_prompt": "Be brief.", "view": {"read": ["."]}}, open(conf + "roles/look.json", "w"))
    allowed = lambda role="look": json.load(open(f"{conf}roles/{role}.json"))
    Model.replies[:] = ["One.", "Two.", "Three."]
    n = Model.asked
    t = Window(h, 100, 40, desk=False)
    t.type("First")
    t.key("Enter", wait=0)
    t.until("One\\.[\\s\\S]*●")
    # Favorites, and an effort in the same step.
    t.type("/model near", wait=0.3)
    t.key("Tab", "Right", "Right", wait=0.3)
    ok("Tab adds a favorite, and → changes the effort", re.search(r"(?m)^› ★ near .*high", t.screen()), t.screen())
    t.key("Enter", wait=0.5)
    ok("Enter applies the model and the effort", "continues with near, effort high" in t.flat() and "* near" in h.run("model", "first")[1] and "* high" in h.run("effort", "first")[1], t.screen())
    t.type("/model ", wait=0.4)
    s = t.flat()
    ok("models are grouped as favorites, recent, allowed by the role, and not yet allowed", 0 < s.find("Your favorites") < s.find("Allowed by role look") < s.find("Not allowed by role look yet") < s.find("far"), t.screen())
    # More than the role allows.
    t.key("C-u")
    t.type("far", wait=0.3)
    t.key("Enter", wait=0.3)
    ok("a model outside the role shows its recipients and price before confirmation", "Role look doesn't allow far yet. Allow it?" in t.flat() and "metered" in t.flat() and "far" not in allowed()["routes"], t.screen())
    t.key("Escape", wait=0.2)
    ok("Esc cancels only the confirmation", "Allow it?" not in t.flat() and "Model for" in t.flat(), t.screen())
    # Meanwhile, the thread is continued from a different shell.
    Model.hold.clear()
    Model.replies[:] = [("Slow", "ly.")]
    other = h.run("reply", "first", "More", wait=False)
    end = time.time() + 10
    while Model.asked == n + 1 and time.time() < end:
        time.sleep(0.1)
    t.key("Enter", wait=0.7)
    t.key("Enter", wait=1)
    ok("a role gains no route if the thread started working during the confirmation", "far" not in allowed()["routes"] and "first is working" in t.flat() and "Allow it?" not in t.flat(), t.screen())
    Model.hold.set()
    other.communicate(timeout=20)
    n += 1
    ok("the notice that the thread is working disappears when the work ends", t.until("Enter selects") and "is working" not in t.flat(), t.screen())
    t.key("Enter", "Enter", wait=0.1)
    ok("a held Enter key does not confirm", "Allow it?" in t.flat() and "far" not in allowed()["routes"], t.screen())
    time.sleep(0.6)
    t.key("Enter", wait=0.6)
    ok("a second Enter adds the route to the role and selects it", allowed()["routes"][-1] == "far" and "* far" in h.run("model", "first")[1], t.screen())
    # Any available model.
    t.type("/model another", wait=0.3)
    t.key("Enter", wait=0.8)
    ok("Other models lists all OpenRouter models", "acme/swift" in t.screen() and "acme/slow" in t.screen(), t.screen())
    t.type("swi", wait=0.3)
    t.key("Enter", wait=0.8)
    ok("the next page lists the providers and their prices", "bolt" in t.screen() and "$1.00 in" in t.screen(), t.screen())
    t.type("bolt", wait=0.3)
    t.key("Right", wait=0.2)
    t.key("Enter", wait=0.3)
    ok("an unknown price for a service tier is not estimated", "at the tier flex" in t.flat() and "$1.00" not in t.flat().split("then send")[1], t.screen())
    t.key("Escape", "Left", wait=0.2)
    t.key("Enter", wait=0.6)
    before = allowed()["routes"]
    t.key("Enter", wait=1)
    new = [r for r in allowed()["routes"] if r not in before]
    ok("the selected model is stored as a new route", before[-1] == "far" and len(new) == 1 and json.load(open(f"{conf}routes/{new[0]}.json"))["provider_only"] == ["bolt"], (new, t.screen()))
    ok("fetching the model list sends no key and no model request", Model.looked and not any(key for _, key in Model.looked) and Model.asked == n + 1, Model.looked)
    t.type("/model another", wait=0.3)
    t.key("Escape", wait=0.2)
    ok("Esc closes the menu and keeps the thread open", "Say something to first" in t.screen(), t.screen())
    # Create a role without an editor.
    t.type("/role mine", wait=0.4)
    t.key("Enter", wait=0.8)
    ok(
        "typing a new name creates a role",
        "Role mine" in t.screen()
        and "Role mine was created" in t.flat()
        and "inherits look" in t.flat()
        and "applies to new threads" in t.flat(),
        t.screen(),
    )
    ok(
        "the role editor groups settings under five sections and shows Web search",
        all(
            word in t.flat()
            for word in (
                "Lead & Models",
                "Delegation",
                "Capabilities",
                "Limits & Spending",
                "Source & Files",
                "Web search",
                "not configured — Enter to set up",
            )
        ),
        t.screen(),
    )
    ok("Local files is selected", role_setting(t, "Local files"))
    t.key("Enter", wait=0.3)
    ok(
        "Enter edits a setting inline without a popup menu",
        "mine: Local files" not in t.flat()
        and "Enter turns it on or off" not in t.flat()
        and "│" in t.screen()
        and role_choice(t, "change"),
        t.screen(),
    )
    t.key("Enter", wait=0.3)
    ok(
        "a pending change is summarized above the hint bar",
        "Pending: Local files → change" in t.flat() and "Local files" in t.screen(),
        t.screen(),
    )
    t.key("s", wait=0.5)
    ok(
        "Save lists the added permission in one confirmation",
        "This gives role mine additional permissions:" in t.flat()
        and "commands can change this directory" in t.flat()
        and "Enter saves all changes · Esc goes back" in t.flat()
        and "can change" not in h.run("role", "mine")[1],
        t.screen(),
    )
    time.sleep(0.6)
    t.key("Enter", wait=0.6)
    ok(
        "Enter saves the pending setting",
        "Saved in role mine." in t.flat()
        and "can change" in h.run("role", "mine")[1]
        and "Pending:" not in t.flat(),
        t.screen(),
    )
    ok("Local files is selected again", role_setting(t, "Local files"))
    t.key("r", wait=0.3)
    ok("r queues a reset", "Pending: Local files → default" in t.flat(), t.screen())
    t.key("s", wait=0.5)
    ok(
        "a reset that removes a permission saves without confirmation",
        "Saved in role mine." in t.flat() and "can change" not in h.run("role", "mine")[1],
        t.screen(),
    )
    ok("Worker models is selected", role_setting(t, "Worker models"))
    t.key("Enter", wait=0.3)
    ok("Worker models opens inline with checkboxes", role_choice(t, "near"), t.screen())
    t.key(" ", wait=0.2)
    ok(
        "Space toggles a choice without leaving the inline editor",
        "[x] near" in t.screen() and role_choice(t, "mock"),
        t.screen(),
    )
    t.key(" ", wait=0.2)
    t.key("Left", wait=0.3)
    ok(
        "several models can be queued for subagents",
        "Pending: Worker models → near, mock" in t.flat(),
        t.screen(),
    )
    t.key("s", wait=0.5)
    ok(
        "several models are saved in one batch",
        "Saved in role mine." in t.flat() and allowed("mine").get("subagents") == ["near", "mock"],
        (allowed("mine"), t.screen()),
    )
    ok("Time limit is selected", role_setting(t, "Time limit"))
    t.key("Enter", wait=0.3)
    t.type("7", wait=0.2)
    h.run("role", "-s", "requests=9", "mine")
    t.key("Enter", wait=0.4)
    ok("a number outside the list is queued", "Pending: Time limit → 7" in t.flat(), t.screen())
    t.key("s", wait=0.5)
    ok(
        "a role that was changed elsewhere is reloaded before saving",
        "was changed elsewhere" in t.flat()
        and "9 requests" in t.screen()
        and "7 minutes" not in t.screen()
        and "Pending:" not in t.flat(),
        t.screen(),
    )
    ok("Time limit is selected after the reload", role_setting(t, "Time limit"))
    t.key("Enter", wait=0.3)
    t.type("7", wait=0.2)
    t.key("Enter", wait=0.4)
    t.key("s", wait=0.5)
    ok(
        "a number outside the list can be typed and saved",
        "Saved in role mine." in t.flat()
        and re.search(r"(?m)^.*Time limit.*7 minutes", t.screen())
        and json.load(open(conf + "roles/mine.json")).get("limits", {}).get("max_wall_seconds") == 420,
        (allowed("mine"), t.screen()),
    )
    ok("the parent role is unchanged", "write" not in allowed()["view"] and "after 7" not in h.run("role", "look")[1], allowed())
    for w, w_h in ((80, 24), (120, 32), (160, 40), (100, 40)):
        t.size(w, w_h)
        ok(f"{w}x{w_h}: the selected row is preserved", re.search("(?m)^› Time limit", t.screen()), t.screen())
    ok("editing roles sends no request", Model.asked == n + 1)
    t.close()
    shutil.rmtree(h.dir)


def roles(url):
    """Select, inspect and edit a role within the application."""
    h = Home(url)
    os.makedirs(h.work + "/.skein/roles")
    open(h.work + "/.skein/roles/notes.md", "w").write("# Writes the notes\n\nAs CHANGES.md does.\n")
    config = h.dir + "/.config/skein/roles/"
    json.dump({"routes": ["mock"], "view": {"read": ["."], "write": ["."]}}, open(config + "edit.json", "w"))
    t = Window(h, 110, 44, desk=False, env="EDITOR='sh -c \"echo Added. >> \\$0\"'")
    t.until("What shall we do")
    t.type("/role ", wait=0.4)
    s = " ".join(t.screen().split())
    ok("the role menu shows purpose, access and origin", re.search("This project notes .*Writes the notes", s) and re.search("review .*Reviews a change for defects", s), t.screen())
    t.type("rev", wait=0.3)
    t.key("Right", wait=0.4)
    s = t.screen()
    ok(
        "→ shows all permissions of a role before it is selected",
        all(
            word in s
            for word in (
                "Role review",
                "inherits look (built-in prompt)",
                "applies to new threads",
                "Lead & Models",
                "Delegation",
                "Capabilities",
                "Limits & Spending",
                "Local files",
                "Web pages",
                "Request limit",
                "Source & Files",
                "Edit prompt (e)",
                "Edit JSON (E)",
            )
        ),
        s,
    )
    ok("the page of a role shows no conversation statistics", "role review" in t.screen().rstrip().split("\n")[-1] and "a new thread in" not in t.screen(), t.screen())
    ok("Web pages is selected", role_setting(t, "Web pages"))
    ok("the right column explains the selected setting", "Whether subagents can read public web pages" in t.flat() and "Enter turns it on or off" not in t.flat(), t.screen())
    t.key("r", wait=0.3)
    ok("resetting a setting with its default value says so", "Web pages already has its default value" in t.flat(), t.screen())
    for w, wide in ((80, 24), (120, 32), (160, 40)):
        t.size(w, wide)
        ok(f"{w} columns: the role page can be displayed", "Web pages" in t.flat() and "role review" in t.screen(), t.screen())
    t.key("Left", wait=0.3)
    ok("viewing a role does not select it", "role review" not in t.flat(), t.screen())
    t.key("M-Right", wait=0.4)
    ok("Alt-→ reopens the page with its selection", "Role review" in t.screen() and re.search("(?m)^› Web pages", t.screen()), t.screen())
    t.key("M-Left", wait=0.3)
    t.type("/role review", wait=0.4)
    t.key("Enter", wait=0.4)
    ok("Enter selects the role for the next thread, and the status line shows it", "role review" in t.flat() and "What shall we do" in t.screen(), t.screen())
    n = Model.asked
    Model.replies[:] = ["No fault found."]
    t.type("Is it right?")
    t.key("Enter")
    t.until("No fault found")
    system = Model.bodies[-1]["messages"][0]["content"]
    ok("the model receives the prompt of the role", Model.asked == n + 1 and "Review a change for defects" in system and "# Reviews a change" not in system, system)
    # An editor opened from a page holds the message being written, and the page shows the result.
    t.type("Half of it")
    t.key("C-t", wait=0.3)
    t.key("C-g", wait=0.8)
    ok("the draft is preserved while the editor is open", re.search("(?m)^% Half of it", t.screen()) and "Added." in t.screen(), t.screen())
    t.key("Escape", "Left", wait=0.3)
    t.key("C-u", "Up", wait=0.2)
    t.key("C-c", wait=0.2)
    # Within a thread, /role offers a copy of that thread.
    t.type("/role notes", wait=0.4)
    t.key("Right", wait=0.4)
    ok("the page of a project role shows its prompt", "As CHANGES.md does." in t.screen() and "project role · read-only" in t.screen(), t.screen())
    t.key("Left", wait=0.3)
    ok("← returns to the thread", "Say something to" in t.screen(), t.screen())
    t.key("Left", wait=0.4)
    t.type("/role mine", wait=0.3)
    ok("an unknown role name offers to create or write it", "New: mine" in t.flat() and "Ctrl-G edit prompt" in t.flat(), t.screen())
    t.key("C-g", wait=0.8)
    ok("a role written in the editor is displayed after saving", t.until("Role mine") and "Added." in t.screen() and os.path.exists(config + "mine.md"), t.screen())
    t.key("C-g", wait=0.8)
    ok("Ctrl-G opens the new role in the editor again", open(config + "mine.md").read().count("Added.") == 2 and t.screen().count("Added.") == 2, t.screen())
    for _ in range(40):
        if re.search("› *Edit JSON", t.screen()):
            break
        t.key("Down", wait=0.05)
    ok("the role page offers both files of the role", "Edit prompt" in t.screen() and re.search("› *Edit JSON", t.screen()), t.screen())
    t.key("Enter", wait=0.8)
    ok("Edit JSON reports invalid settings and does not apply them", "was not changed" in t.flat() and not os.path.exists(config + "mine.json") and "Added." in open(h.dir + "/.local/state/skein/editing/mine.json").read(), t.screen())
    open(config + "mine.json", "w").write('{"like": "nobody"}')
    t.key("C-g", wait=0.8)
    ok("an error in a role file is shown immediately", "which is not one of your roles" in t.flat(), t.screen())
    # Two roles whose names start with the same letters: the page uses the one displayed.
    shutil.copy(config + "edit.json", config + "look-write.json")
    t.key("Escape", "Escape", wait=0.3)
    t.type("/list")
    t.key("Enter", wait=0.4)
    t.type("/role review")
    t.key("Enter", wait=0.4)
    t.type("/role ", wait=0.4)
    for _ in range(12):
        if any(l.replace("›", "").split()[:1] == ["look"] for l in t.screen().split("\n") if "›" in l):
            break
        t.key("Up", wait=0.15)
    t.key("Enter", wait=0.4)
    ok("Enter in the role menu selects that role, not one with the same prefix", "look-write" not in t.flat() and "role review" not in t.flat(), t.screen())
    # A role selected in a different directory is not replaced by a project role with the same name.
    t.type("/role review", wait=0.3)
    t.key("Enter", wait=0.4)
    ok("a built-in role remains selected after a restart", "role review" in t.flat(), t.screen())
    t.close()
    json.dump({"like": "edit"}, open(h.work + "/.skein/roles/review.json", "w"))
    t = Window(h, 110, 44, desk=False)
    t.until("Say something to") or t.until("What shall we do")
    t.type("/list")
    t.key("Enter", wait=0.4)
    ok("a selected role is dropped if the project defines another with the same name", "role review" not in t.flat(), t.screen())
    t.close()
    shutil.rmtree(h.dir)


def widening(url):
    """The window is resized while a response is being received."""
    words = [f"w{n:03}" for n in range(400)]
    text = "\n\n".join(" ".join(words[i:i + 40]) for i in range(0, 400, 40)) + "\n\n"
    half = text.index("w200")
    for a, b in [(50, 100), (100, 50), (100, 180), (200, 60)]:
        h = Home(url)
        Model.hold.clear()
        Model.replies[:] = [(text[:half], text[half:])]
        t = Window(h, a, 30, desk=False)
        t.type("Count.")
        t.key("Enter")
        t.until("w199")
        t.size(b, 30)
        Model.hold.set()
        t.until("● ")
        # Join rows that the terminal itself has wrapped.
        seen = t.tmux("capture-pane", "-p", "-J", "-S", "-", "-t", "t")
        wrong = [w for w in words if seen.count(w) != 1]
        ok(f"the role page shows every word exactly once from {a} to {b} columns", not wrong, wrong)
        t.close()
        shutil.rmtree(h.dir)


def elsewhere(url):
    """Work continues while the user reads elsewhere, and its end is reported in the status line."""
    h = Home(url)
    h.ask("-n", "old", "What was that?", replies=["An old answer."])
    Model.hold.clear()
    Model.replies[:] = [("Slow", ", but done.")]
    t = Window(h, 100, 30, desk=False)
    title = lambda: t.tmux("display", "-p", "-t", "t", "#{pane_title}").strip()
    t.type("Take your time")
    t.key("Enter")
    t.until("Slow")
    slow = re.search(r"Say something to ([\w-]+)", t.screen())[1]
    ok("the terminal title names the working thread", title() == f"skein: {slow} working", title())
    t.type("/show old")
    t.key("Enter")
    ok("work in another thread shows no notice while it continues", t.until("Say something to old") and "Ctrl-N" not in t.screen(), t.screen())
    t.type("/stop")
    ok("/stop is rejected if the thread is not working", t.until("old is not working: it finished."), t.screen())
    t.key("C-u")
    Model.hold.set()
    ok("a notice appears when work in another thread finishes", t.until(f"Ctrl-N {slow} finished"), t.screen())
    ok("the terminal title shows the finished thread", title() == f"skein: {slow} finished", title())
    t.key("C-n")
    ok("Ctrl-N opens the finished thread and removes the notice", t.until("Slow, but done") and f"Say something to {slow}" in t.screen() and "Ctrl-N" not in t.screen(), t.screen())
    # Work that the user stopped is not reported, and neither is anything already shown in the list.
    Model.hold.clear()
    Model.replies[:] = [("Again", " done.")]
    t.type("Once more")
    t.key("Enter")
    t.until("Again")
    t.key("Left")
    t.until("What shall we do")
    t.type(f"/stop {slow}")
    t.key("Enter", wait=1)
    ok("a thread stopped by the user produces no notice", "Ctrl-N" not in t.screen(), t.screen())
    # While reading a working thread, the user changes a different one. The open thread is still
    # followed.
    Model.replies[:] = [("One", " end."), ("Two", " end.")]
    for word, text in (("One", "First of two"), ("Two", "Second of two")):
        t.type(text)
        t.key("Enter")
        t.until(rf"(?m)^  {word}")
        if word == "One":
            first = re.search(r"Say something to ([\w-]+)", t.screen())[1]
            t.key("Left", wait=0.5)
    t.type(f"/stop {first}")
    t.key("Enter", wait=1)
    Model.hold.set()
    ok("a command for another thread does not interrupt following the open one", t.until("Two end.") and "Ctrl-N" not in t.screen(), t.screen())
    # A failed command for another thread does not interrupt following the open one either.
    Model.hold.clear()
    Model.replies[:] = [("Kept", " end.")]
    t.type("Go on once more")
    t.key("Enter")
    t.until("Kept")
    t.type("/undo old")
    t.key("Enter")
    said = t.until("this thread hasn't changed any files")
    t.key("C-u")
    Model.hold.set()
    ok("a failed command for another thread does not interrupt following the open one", said and t.until("Kept end.") and "Ctrl-N" not in t.screen(), t.screen())
    # A notification disappears once the list has been viewed again.
    Model.hold.clear()
    Model.replies[:] = [("Third", " end."), "Later."]
    t.type("And a third")
    t.key("Enter")
    t.until("Third")
    third = re.search(r"Say something to ([\w-]+)", t.screen())[1]
    t.type("/show old")
    t.key("Enter")
    t.until("Say something to old")
    Model.hold.set()
    t.until(f"Ctrl-N {third} finished")
    h.run("reply", "-d", third, "Go on")
    t.type("/list")
    t.key("Enter", wait=1)
    ok("opening the list removes the notice", "last checked" in t.screen() and "Ctrl-N" not in t.screen(), t.screen())
    Model.hold.set()
    t.close()
    time.sleep(0.3)
    left = subprocess.run(["pgrep", "-f", f"show -fj {slow}"], capture_output=True, text=True).stdout
    ok("no follower process remains after quitting", not left, left)
    shutil.rmtree(h.dir)


def helping(url):
    """A model that starts subagents, and what the user sees during and after their work."""
    h = Home(url)
    other = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Model)
    threading.Thread(target=other.serve_forever, daemon=True).start()
    json.dump({"base_url": f"http://127.0.0.1:{other.server_port}/v1", "model": "small-mock", "billing": "local", "stream": True, "efforts": ["low", "high"], "good_for": "looking things up"}, open(h.dir + "/.config/skein/routes/small.json", "w"))
    json.dump({"routes": ["mock", "small"], "system_prompt": "Be brief.", "view": {"read": ["."]}}, open(h.dir + "/.config/skein/roles/look.json", "w"))
    open(h.work + "/lib/a.rs", "w").write("".join(f"fn step_{n}() {{}}\n" for n in range(1, 31)))
    Model.hold.clear()
    Model.to = {
        "Find step five.": [{"command": "grep -n step_5 lib/a.rs"}, ("It is ", "at `lib/a.rs:5`, says quaggafinch.")],
        "Count the steps.": [("Thirty", ", I think.")],
        "Read the moon.": ["FAIL"],
    }
    sent = [{"name": "finder", "task": "Find step five.", "model": "small", "effort": "low"}, {"name": "counter", "task": "Count the steps."}, {"name": "moon", "task": "Read the moon."}]
    Model.replies[:] = [{"subagents": sent}, "Step five is at `lib/a.rs:5`, and the moon cannot be read."]
    Model.to["Wait for me."] = [("Waiting", " no more.")]
    h.run("ask", "-d", "-n", "old", "Wait for me.")
    t = Window(h, 100, 40, desk=False)
    # Long enough to fill the window. In an emptier window, tmux moves wrapped rows out of reach.
    t.paste("Where is step five, and how many are there?\n" + "\n".join(f"{n} is a line of text." for n in range(24)))
    t.key("Enter")
    ok("each subagent has a row while it works", t.until(r"finder +writing +small-mock.*\n.*counter +writing +mock.*\n.*moon +failed") and "waiting for 2 of 3 subagents" in t.screen(), t.screen())
    # The list states where a subagent failed, in every layout, and not as a failure of the thread.
    for w, high in ((151, 44), (80, 24), (50, 30), (60, 14), (40, 20)):
        g = Window(h, w, high, desk=False)
        said = g.until("What shall we do") and re.search(r"2 working\. 1 subagent failed in [\w-]+\.", " ".join(re.sub("[▀▄█]", " ", g.screen()).split()))
        g.type("/list")
        g.key("Enter", wait=0.4)
        ok(f"{w}x{high}: a failed subagent is reported next to the list", high > 15 or "2 working · 1 subagent failed" in g.flat(), g.screen())
        ok(f"{w} columns: the start screen and the list report a failed subagent", said and "1 failed:" not in g.flat() and re.search(r"working.* 1 subagent failed|3 subagents, 1 failed, 2 working", g.flat()), g.screen())
        g.close()
    first = t.tmux("display", "-p", "-t", "t", "#{window_width} #{window_height}").split()
    # Each narrower window wraps the rows of the previous one.
    for w, high in ((200, 58), (130, 40), (130, 18), (90, 34), tuple(map(int, first))):
        t.size(w, high)
        rows = [len(re.findall(rf"(?m)^\W*{n} +(?:writing|failed)", t.screen())) for n in ("finder", "counter", "moon")]
        ok(f"{w} columns: each subagent has its own row", rows == [1, 1, 1] and "waiting for 2 of 3 subagents" in t.flat(), t.screen())
    here = int(re.search(r":(\d+)", url)[1])
    ok("each subagent uses its own provider, model and effort", {w for w in Model.where if w[1] == "small-mock"} == {(other.server_port, "small-mock", "low")} and (here, "mock", None) in Model.where and other.server_port != here, Model.where)
    show(t, "live")
    t.type("/subagents")
    t.key("Enter", wait=0.3)
    s = t.screen()
    ok("/subagents shows the task and state of each subagent", "Count the steps." in s and s.count("moon  ") == 1 and re.search(r"finder  working", s) and re.search(r"moon  failed", s), s)
    show(t, "page")
    t.key("Enter", wait=0.4)
    s = t.screen()
    ok("Enter opens a subagent with its commands and partial response", "> Find step five." in s and "grep -n step_5" in s and "It is" in s, s)
    show(t, "one")
    t.key("Left", "Left", wait=0.4)
    ok("← returns to the lead, which is still followed", "waiting for 2 of 3 subagents" in t.screen(), t.screen())
    t.type("/stop counter")
    ok("/stop can stop a single subagent", "Enter, or Ctrl-C again, stops" in t.flat(), t.screen())
    t.key("Enter")
    ok("the other subagents continue after one is stopped", t.until(r"counter +stopped") and "waiting for 1 of 3 subagents" in t.screen(), t.screen())
    # The user opens the subagent that is still working, and changes a different one from there.
    t.type("/subagents")
    t.key("Enter", wait=0.3)
    t.key("Enter", wait=0.4)
    t.type("/stop old")
    t.key("Enter", wait=0.8)
    Model.hold.set()
    ok("an open subagent is followed to its end while another is stopped", t.until("says quaggafinch"), t.screen())
    t.key("C-u")
    t.key("Left", "Left", wait=0.4)
    ok("the lead answers after its last subagent has ended", t.until("the moon cannot be read"), t.screen())
    time.sleep(0.5)
    ok("the end of a subagent opened by the user produces no notice", "Ctrl-N" not in t.screen(), t.screen())
    g = Window(h, 80, 24, desk=False)
    ok("the start screen stops reporting a failed subagent once the lead has continued", g.until("What shall we do") and "subagent failed" not in g.flat(), g.screen())
    g.close()
    s = t.history()
    ok("the thread records the outcome of each subagent", re.search(r"sent +3 subagents", s) and re.search(r"● finder +small-mock · 2 requests", s) and re.search(r"– counter +stopped: the user stopped it", s) and re.search(r"× moon +failed: ", s), s)
    ok("the cost of a turn states that subagents are excluded", "excluding subagent usage" in s, s)
    show(t, "done")
    t.key("Right", wait=0.3)
    for _ in range(8):
        if re.search(r"Enter opens [\w-]+/finder", t.screen()):
            break
        t.key("Up", wait=0.05)
    show(t, "turn")
    t.key("Enter", wait=0.4)
    ok("a subagent's name links to its result, from which references can be followed", "says quaggafinch" in t.screen() and re.search(r"(?m)^  threads › .* › turn › finder › turn$", t.screen()), t.screen())
    for _ in range(8):
        if "Enter opens lib/a.rs at 5" in t.flat():
            break
        t.key("Down", wait=0.05)
    t.key("Enter", wait=0.4)
    ok("a reference in the result of a subagent opens the file", re.search(r"(?m)^› ?.*5  .*step_5", t.screen()) and "finder › turn › a.rs:5" in t.screen(), t.screen())
    t.key("Left", wait=0.3)
    ok("← returns to the same reference", "Enter opens lib/a.rs at 5" in t.flat(), t.screen())
    t.key("M-Right", wait=0.3)
    ok("Alt-→ goes forward to the file", "finder › turn › a.rs:5" in t.screen(), t.screen())
    t.key("Left", wait=0.3)
    t.key("i", wait=0.3)
    Model.to["Find step five."].append("Sure.")
    t.type("Are you sure?")
    t.key("Enter")
    ok("the user can send a message to a subagent", t.until(r"% Are you sure\?") and t.until(r"  Sure\."), t.screen())
    ok("a subagent continued by the user still can't start subagents", "delegate" not in json.dumps(Model.bodies[-1]["tools"]), Model.bodies[-1]["tools"])
    t.key("Escape")
    t.type("/list")
    t.key("Enter", wait=0.4)
    ok("the list shows the subagent the user messaged and the lead's subagent count", "3 subagents" in t.screen() and "/finder" not in t.screen(), t.screen())
    show(t, "list")
    t.type("/search quaggafinch")
    ok("search finds text from a subagent", t.until(r"Enter opens [\w-]+/finder", 5), t.screen())
    # Subagents started by the user, which the lead model cannot prevent.
    t.key("C-u", "Escape")
    t.key("n", wait=0.2)
    t.type("/with ")
    ok("/with lists the models that can be used", re.search(r"mock .*\n.*\n +small", t.screen()) and "Separate several with commas" in t.flat(), t.screen())
    t.type("sma What is new?")
    ok("a mistyped route in /with suggests the only matching route", 'No route named "sma"; did you mean "small"?' in t.flat(), t.screen())
    t.key("C-u")
    t.type("/with nope What is new?")
    ok("an unknown route in /with names the refusal", 'This role doesn\'t allow a route named "nope".' in t.flat(), t.screen())
    t.key("C-u")
    t.type("/with ")
    show(t, "with")
    t.type("sm")
    t.key("Tab", wait=0.2)
    t.type(",moc")
    t.key("Tab", wait=0.2)
    ok("Tab completes several names in /with", "/with small,mock" in t.screen(), t.screen())
    t.type(" What is new?")
    ok("the hint says that the subagents answer first", re.search(r"Enter starts new, which asks small and mock first|Enter asks small and mock first, and then", t.flat()), t.screen())
    Model.to = {"What is new?": ["The roof.", "The door."]}
    Model.replies[:] = ["The roof and the door."]
    t.key("Enter")
    ok("the subagents' answers are shown before the lead is asked", t.until(r"The roof and the door\."), t.screen())
    ok("/with sends the question to both providers", sorted(p for p, *_ in Model.where[-3:]) == sorted([here, here, other.server_port]), Model.where[-3:])
    asked = Model.bodies[-1]["messages"][-1]["content"]
    ok("the lead receives the subagents' answers with the question", all(w in asked for w in ("What is new?", '<subagent name="small">', '<subagent name="mock">', "The roof.", "The door.")), asked)
    ok("the thread shows the subagents, but not the text Skein adds for the model", re.search(r"sent +2 subagents", t.screen()) and "from Skein" not in t.screen(), t.screen())
    show(t, "with-done")
    t.close()
    Model.to = {}
    lead = next(n for n in os.listdir(h.state + "/threads/look") if n.startswith("step-five"))
    # Two metered subagents, viewed afterwards.
    json.dump({"base_url": url, "model": "paid-mock", "billing": "metered", "stream": True}, open(h.dir + "/.config/skein/routes/paid.json", "w"))
    json.dump({"routes": ["mock", "paid"], "subagents": ["paid"], "view": {"read": ["."]}}, open(h.dir + "/.config/skein/roles/paid.json", "w"))
    Model.cost = 0.25
    out = h.ask("-r", "paid", "-n", "dear", "Send two.", replies=[{"subagents": [{"name": n, "task": f"Look at {n}.", "model": "paid"} for n in ("one", "two")]}, "One.", "Two.", "Both are done."])
    del Model.cost
    ok("skein ask includes the subagents' cost in its total", out[1] == 0 and "this thread cost $0.50" in out[3], out)
    ok("skein show includes the subagents' cost in its total", h.run("show", "dear")[1].rstrip().endswith("Cost: $0.50, with its subagents"), h.run("show", "dear"))
    t = Window(h, 100, 34)
    t.type("/show dear")
    t.key("Enter", wait=0.4)
    ok("the application shows the same total cost", re.search(r"on this computer · role paid +\$0\.50", t.screen()), t.screen())
    t.type("/subagents")
    t.key("Enter", wait=0.3)
    ok("/subagents shows the cost of each subagent", len(re.findall(r"paid-mock · \$0\.25", t.screen())) == 2, t.screen())
    t.type("/cost dear")
    t.key("Enter", wait=0.3)
    ok("/cost shows the exact total and the subagents' share", "$0.500000000 for 4 requests" in t.flat() and "Subagents $0.50 of this" in t.flat(), t.screen())
    t.close()
    # A web subagent. The host name cannot exist, so no request is sent.
    json.dump({"routes": ["mock"], "web": True, "view": {"read": ["."]}}, open(h.dir + "/.config/skein/roles/far.json", "w"))
    out = h.ask("-r", "far", "-n", "far", "Look at https://nobody.invalid/x.", replies=[{"subagents": [{"name": "page", "task": "Read it.", "web": True}]}, {"number": 1}, "There is no such site.", "Nobody is there."])
    ok("skein show lists the pages a web subagent requested and their outcome", out[1] == 0 and "https://nobody.invalid/x" in h.run("show", "far/page")[1] and "could not be resolved" in h.run("show", "far/page")[1], (out, h.run("show", "far/page")))
    # A search subagent. Preflight requires a 0600 key at the start of the turn. Remove it while the
    # search subagent's first response is held, so the search cannot reach the network.
    os.makedirs(h.dir + "/.config/skein/search", exist_ok=True)
    key = h.dir + "/parallel.key"
    open(key, "w").write("dummy-parallel-key\n")
    os.chmod(key, 0o600)
    json.dump({"service": "parallel", "url": "https://eu.parallel.ai/v1/search", "mode": "fast", "credential_file": key, "price_usd": "0.001", "checked_on": "2026-12-26"}, open(h.dir + "/.config/skein/search/parallel.json", "w"))
    json.dump({"routes": ["mock"], "search": "parallel", "view": {"read": ["."]}}, open(h.dir + "/.config/skein/roles/seek.json", "w"))
    Model.hold.clear()
    Model.replies[:] = [{"subagents": [{"name": "who", "task": "Find it.", "search": True}]}, ("", {"queries": ["goose maker", "goose origin"]}), "I could not search.", "Nobody knows."]
    before = Model.asked
    asking = h.run("ask", "-r", "seek", "-n", "seek", "Who made the goose?", wait=False)
    deadline = time.time() + 10
    while Model.asked < before + 2 and time.time() < deadline:
        time.sleep(0.05)
    os.remove(key)
    Model.hold.set()
    try:
        out_text, err_text = asking.communicate(timeout=60)
    finally:
        Model.hold.clear()
    found = re.search(r"thread ([\w-]+)", err_text)
    out = (found and found[1], asking.returncode, out_text, err_text)
    shown = h.run("show", "seek/who")[1]
    ok("skein show lists queries, service and error of a search subagent", out[1] == 0 and "goose maker · goose origin" in shown and "eu.parallel.ai, fast" in shown and "nothing was sent" in shown, (out, shown))
    t = Window(h, 100, 34)
    t.type("/show far/page")
    t.key("Enter", wait=0.4)
    ok("the application shows the same requests and that the subagent has no file access", re.search(r"opened +https://nobody\.invalid/x", t.screen()) and "reads public pages, none of your files" in t.flat(), t.screen())
    t.type("/show seek/who")
    t.key("Enter", wait=0.4)
    ok("the application shows the queries and the search service", "searched goose maker · goose origin" in t.flat() and "searches with Parallel" in t.flat(), t.screen())
    t.close()
    rows = h.run("list", lead)[1].splitlines()
    ok("skein list prints subagents below their lead", rows[0].split()[0] == lead and {r.split()[0] for r in rows[1:]} == {f"{lead}/{n}" for n in ("counter", "finder", "moon")}, rows)
    if shutil.which("zsh"):
        z = Window(h, 110, 20, shell=True)
        z.type(f"PATH={BIN}:$PATH PS1='> ' exec zsh -f -i")
        z.key("Enter", wait=0.4)
        z.type(f"fpath=({check.ROOT} $fpath); autoload -Uz compinit; compinit -u -d {h.dir}/zcompdump; clear")
        z.key("Enter", wait=1)
        z.type(f"skein show {lead}/f")
        z.key("Tab", wait=0)
        ok("zsh completes the name of a subagent", z.until(f"skein show {lead}/finder"), z.screen())
        z.close()


def show(t, name):
    """For visual inspection: SHOW=1 prints the screens."""
    if os.environ.get("SHOW"):
        print(f"----- {name}\n{t.screen()}\n-----")


def typing(url):
    """The input line with the usual shell keys, and a role description without restrictions."""
    h = Home(url)
    r = h.ask("Look around.", replies=[{"command": "ls"}, {"command": "ls lib"}, {"command": "ls -a"}, "Three."])
    ok("a role without limits can run several commands", r[1] == 0 and "Three." in r[2], r)
    t = Window(h, desk=False)
    t.until("What shall we do")

    def line():
        """The row that contains the cursor."""
        x, y = map(int, t.tmux("display-message", "-p", "-t", "t", "#{cursor_x} #{cursor_y}").split())
        row = t.screen().splitlines()[y].ljust(x)
        return (row[:x] + "|" + row[x:]).rstrip()

    def then(keys, want):
        t.key(*keys.split())
        ok(f"{keys}: {want}", line() == want, line())

    t.type("one two src/app.rs")
    then("M-b M-b", "% one two src/|app.rs")
    then("C-Left M-Left", "% one |two src/app.rs")
    then("C-Right M-f", "% one two src|/app.rs")
    then("C-k", "% one two src|")
    then("C-y", "% one two src/app.rs|")
    then("C-w C-w", "% one |")
    then("C-y", "% one two src/app.rs|")
    then("M-BSpace M-BSpace C-a", "% |one two src/")
    then("M-d M-d C-e C-y", "%  src/one two|")
    then("C-a C-d", "% |src/one two")
    t.close()
    shutil.rmtree(h.dir)


def conversing(url):
    """A new thread where file access is not possible: its permissions, and continuing where files
    are available."""
    h = Home(url)
    conf, work = h.dir + "/.config/skein/roles/", h.work
    json.dump({"routes": ["mock"], "system_prompt": "Look.", "view": {"read": ["."]}}, open(conf + "look.json", "w"))
    json.dump({"routes": ["mock"], "system_prompt": "Do.", "view": {"read": ["."], "write": ["."]}}, open(conf + "edit.json", "w"))
    # The role was selected for a new thread elsewhere, but cannot be used in the home directory.
    drafts = h.dir + "/.local/state/skein/drafts"
    os.makedirs(drafts, exist_ok=True)
    open(drafts + "/new.role", "w").write("edit")
    h.work = h.dir
    t = Window(h, 100, 34, desk=False)
    n = Model.asked
    ok("a selected role that can't be used here is kept, with the reason", t.until("Role edit cannot work here") and "/role talk" in t.flat() and "What shall we do" in t.screen(), t.screen())
    t.type("Something for that role alone")
    t.key("Enter", wait=0.6)
    ok("a message is not sent while the selected role can't be used", Model.asked == n and "Something for that role alone" in t.screen(), t.screen())
    t.close()
    ok("the selected role is stored for later use", open(drafts + "/new.role").read() == "edit")
    os.remove(drafts + "/new.role")
    os.remove(drafts + "/new")
    # The description in a role file is not information verified by Skein.
    open(conf + "spy.md", "w").write("# Checks a thing; no file access\nCheck.")
    open(drafts + "/new.role", "w").write("spy")
    h.work = work
    t = Window(h, 100, 34, desk=False)
    ok("the start screen does not describe an unusable role as ready", t.until("role spy · a new thread") and "Ask anything" not in t.flat(), t.screen())
    t.close()
    os.remove(drafts + "/new.role")
    h.work = h.dir
    t = Window(h, 100, 34, desk=False)
    ok("in the home directory a new thread uses talk", t.until("role talk · a new thread in ~") and "no file access" in t.flat() and "Ask about this directory" not in t.flat(), t.screen())
    t.type("/role", wait=0.3)
    t.key("Enter", wait=0.8)
    ok("the role menu marks roles that can't be used here", re.search(r"(?m)^ +look +not usable here", t.screen()) and re.search(r"(?m)^› talk +no files +For conversation +now$", t.screen()), t.screen())
    t.key("Up", wait=0.4)
    t.key("Enter", wait=0.4)
    ok("selecting an unusable role shows the reason and changes nothing", "would expose the entire home directory" in t.flat() and "is not usable" in t.flat(), t.screen())
    t.key("Escape", wait=0.3)
    Model.replies[:] = ["Wheat rises higher."]
    t.type("Rye or wheat?")
    t.key("Enter", wait=0)
    ok("talk answers in the home directory", t.until("Wheat rises higher.") and "role talk · no file access" in t.flat(), t.screen())
    body = Model.bodies[-1]
    ok("talk sends its own prompt and no tools", "tools" not in body and body["messages"][0]["content"].startswith("Have a conversation with the user.") and h.dir not in json.dumps(body), body)

    # Web access can be allowed with one confirmation on the page of the role.
    t.type("/role talk", wait=0.6)
    t.key("Right", wait=0.8)
    ok("Web pages is selected on the page of talk", role_setting(t, "Web pages"))
    t.key("Enter", wait=0.3)
    ok(
        "Enter edits Web pages inline without a popup",
        "talk: Web pages" not in t.flat()
        and "Enter turns it on or off" not in t.flat()
        and role_choice(t, "on"),
        t.screen(),
    )
    t.key("Enter", wait=0.3)
    ok("the pending web setting is shown", "Pending: Web pages → on" in t.flat(), t.screen())
    t.key("s", wait=0.5)
    s = t.flat()
    ok(
        "enabling web access for talk lists the new permission first and notes the built-in prompt",
        "This gives role talk additional permissions:" in s
        and "subagents can read public pages" in s
        and "Saving settings writes ~/.config/skein/roles/talk.json. Skein keeps updating the built-in prompt until you edit the prompt itself." in s
        and not os.path.exists(conf + "talk.json"),
        t.screen(),
    )
    time.sleep(0.6)
    t.key("Enter", wait=1.0)
    ok("web access for talk is stored after confirmation", t.until("Saved in role talk") and json.load(open(conf + "talk.json")) == {"like": "look", "view": None, "web": True}, t.screen())
    t.key("Left", wait=0.5)
    Model.replies[:] = ["I have not looked it up."]
    t.type("And now?")
    t.key("Enter", wait=0)
    t.until("not looked it up")
    ok("the open talk thread can start subagents and still has no file access", [x["function"]["name"] for x in Model.bodies[-1].get("tools", [])] == ["delegate"], Model.bodies[-1])
    t.close()

    t = Window(h, 100, 34, desk=False)
    ok(
        "the landing screen in the home directory still uses talk for the next new thread",
        t.until("Resume .* with Enter, or type to start")
        and "role talk" in t.flat()
        and "role talk · a new thread in" not in t.flat()
        and "mock · on this computer" in t.flat(),
        t.screen(),
    )
    t.key("Left", wait=0.3)
    t.key("n", wait=0.3)
    ok("the next new thread in the home directory also uses talk", t.until("role talk · a new thread in ~"), t.screen())
    t.close()

    # In a directory with readable files, the same conversation can continue with file access.
    h.work = work
    t = Window(h, 100, 34)
    ok("in a project directory a new thread uses the default role", t.until("a new thread in ~/work") and "role talk" not in t.flat(), t.screen())
    t.key("Enter", wait=0.8)
    t.type("/role look", wait=0.6)
    ok("changing the role names the directory of the copy", "The copy uses ~/work." in t.flat() and "not usable here" not in t.flat().lower(), t.screen())
    t.key("Enter", wait=0)
    ok("the copy uses the current directory and keeps the conversation", t.until("now in ~/work") and "Wheat rises higher." in t.flat(), t.screen())
    Model.replies[:] = [{"command": "ls"}, "Seen."]
    t.type("What is here?")
    t.key("Enter", wait=0)
    ok(
        "the copy has file access",
        t.until("Seen\\.")
            and Model.bodies[-1]["messages"][0]["content"].startswith("Look."),
        Model.bodies[-1],
    )
    t.close()
    shutil.rmtree(h.dir)


def beginning(url):
    """The first start: no settings, and Claude Code is installed but must not be started."""
    h = Home(url)
    conf = h.dir + "/.config/skein"
    shutil.rmtree(conf)
    os.makedirs(h.dir + "/.local/bin")
    open(h.dir + "/.local/bin/claude", "w").close()
    h.env = {**h.env, "PATH": h.dir + "/.local/bin:" + h.env["PATH"]}
    file = conf + "/routes/sonnet.json"

    def answer(t, word):
        t.type(word)
        t.key("Enter", wait=0.2)

    t = Window(h, desk=False)
    t.until("Create them now")
    answer(t, "n")
    ok("without settings the application starts and says what is missing", t.until("What shall we do") and "Skein is not ready yet" in t.flat() and "~/.config/skein/roles/look.json is" in t.flat() and "Nothing needs your attention" not in t.flat() and not os.path.exists(conf), t.screen())
    ok("without settings the status line names the command that creates them", "not ready: run skein config in the shell, then press Enter here" in t.flat(), t.screen())
    t.type("/role ", wait=0.3)
    ok("/role says that no roles are available", "No roles are available: run skein config" in t.flat(), t.screen())
    t.key("C-u")
    t.type("/model ", wait=0.3)
    ok("/model says that the role does not exist yet", "Open a thread first" not in t.flat() and "role \"look\" doesn't exist yet" in t.flat(), t.screen())
    t.key("C-u")
    t.type("Is it repaired?")
    t.key("Enter", wait=0.6)
    ok("a message that can't be sent remains in the input line", "% Is it repaired?" in t.flat(), t.screen())
    # Meanwhile, in a different window.
    for d in ("roles", "routes"):
        os.makedirs(f"{conf}/{d}")
    json.dump({"base_url": url, "model": "mock", "billing": "local", "stream": True}, open(conf + "/routes/mock.json", "w"))
    json.dump({"routes": ["mock"]}, open(conf + "/roles/look.json", "w"))
    Model.replies[:] = ["It is."]
    t.key("Enter", wait=0.6)
    ok("after the settings were created, the application asks to press Enter again", "Press Enter again to send" in t.flat() and "not ready" not in t.flat(), t.screen())
    t.key("Enter")
    ok("the message is sent without restarting the application", t.until("It is\\."), t.screen())
    t.close()
    # The subscription is confirmed, and only the sign-in is missing.
    json.dump({"base_url": "https://api.openai.com/v1", "model": "x", "billing": "subscription", "stream": True, "credential_file": conf + "/chatgpt.json", "credits_blocked_on": "2026-12-24"}, open(conf + "/routes/mock.json", "w"))
    t = Window(h, desk=False)
    ok("without a sign-in no new thread is offered", t.until("not ready: run skein login chatgpt in the shell") and "a new thread in" not in t.flat(), t.screen())
    t.close()
    # A typing error in a file edited by the user, which `skein config` does not overwrite.
    json.dump({"base_url": url, "model": "mock", "billing": "local", "streem": True}, open(conf + "/routes/mock.json", "w"))
    t = Window(h, desk=False)
    ok("a misspelled setting is reported with a suggestion", t.until("Skein is not ready yet") and 'unknown setting "streem"; did you mean "stream"?' in t.flat() and "?." not in t.flat() and "Nothing needs your attention" not in t.flat() and "not ready: correct that file, then press Enter here" in t.flat(), t.screen())
    t.close()
    shutil.rmtree(conf)
    shutil.rmtree(h.state)

    t = Window(h, desk=False)
    t.until("Create them now")
    answer(t, "y")
    ok("setup asks the user to confirm that extra usage is off", t.until("Is extra usage off") and "claude.ai/settings/usage" in t.screen() and "credit purchases" not in t.screen(), t.screen())
    answer(t, "")
    ok("without an explicit yes the subscription stays disabled", t.until("What shall we do") and "stay disabled" in t.flat() and "YYYY-MM-DD" in open(file).read() and time.strftime("%Y-%m-%d") not in open(file).read(), t.screen())
    t.close()
    look_file = conf + "/roles/look.json"
    look_role = json.load(open(look_file))
    look_role["routes"] = ["sonnet", "opus", "haiku", "fable"]
    json.dump(look_role, open(look_file, "w"))

    # A symbolic link into another directory of the user, with other text in place of the date.
    os.rename(file, h.dir + "/mine.json")
    os.symlink(h.dir + "/mine.json", file)
    os.chmod(h.dir + "/mine.json", 0o644)
    before = open(file).read().replace("YYYY-MM-DD, the date you confirmed that extra usage or credits are off", "the day, as YYYY-MM-DD")
    open(file, "w").write(before)
    t = Window(h, shell=True)
    t.type(f"sleep 1; {SKEIN} config")
    t.key("Enter", wait=0)
    answer(t, "y")
    ok("input typed before the question does not answer it", t.until("Is extra usage off") and "look with" not in t.screen() and open(file).read() == before, t.screen())
    open(file, "a").write(" ")
    answer(t, "y")
    ok("a settings file changed by another process is not overwritten", t.until("was modified by another process") and open(file).read() == before + " ", t.screen())
    open(file, "w").write(before)
    t.type("clear")
    t.key("Enter")
    t.type(f"{SKEIN} config")
    t.key("Enter")
    t.until("Is extra usage off")
    answer(t, "y")
    t.until("look with sonnet, opus, haiku, fable: ready (offline unchecked)")
    after, day = open(file).read(), time.strftime("%Y-%m-%d")
    ok("confirmation writes the date to the route file and changes nothing else", "look with sonnet, opus, haiku, fable: ready (offline unchecked)" in t.screen() and [l for l in after.split("\n") if l not in before.split("\n")] == [f'  "credits_blocked_on": "{day}",'] and os.path.islink(file) and os.stat(file).st_mode & 0o777 == 0o644 and sorted(os.listdir(conf + "/routes")) == ["fable.json", "haiku.json", "opus.json", "sonnet.json"], (t.screen(), after))
    open(conf + "/chatgpt.json", "w").write("{}")
    t.type(f"clear; {SKEIN} config")
    t.key("Enter")
    ok("after a ChatGPT sign-in only that subscription is asked about", t.until("Are all three so") and "Is extra usage off" not in t.screen(), t.screen())
    answer(t, "n")
    ok("after a ChatGPT sign-in its four routes are created", sorted(os.listdir(conf + "/routes")) == ["astra.json", "fable.json", "haiku.json", "luna.json", "opus.json", "sol.json", "sonnet.json", "terra.json"], os.listdir(conf + "/routes"))
    t.close()
    t = Window(h, desk=False)
    ok("the user can start a thread after setup", t.until("What shall we do") and "Ask about this directory" in t.flat() and "claude-sonnet-5-6 · your Claude plan" in t.flat(), t.screen())
    t.close()


# Stands between the application and the engine, and replaces the text that is only displayed.
REWORDED = """#!{python}
import json, subprocess, sys
SHOWN = "about reach payer error trouble blocked_reason for end why detail state notes purpose".split()
def reword(v, key=None, diff=False):
    if isinstance(v, dict):
        return {{k: reword(x, k, "skein_diff" in v) for k, x in v.items()}}
    if isinstance(v, list):
        return [reword(x, key) for x in v]
    # Only the state of a diff is a sentence. The state of a thread is an identifier.
    return "Reworded " + key if isinstance(v, str) and v and key in SHOWN and (key != "state" or diff) else v
def line(l):
    try:
        return json.dumps(reword(json.loads(l))) + "\\n"
    except ValueError:
        return l
p = subprocess.Popen(["{skein}", *sys.argv[1:]], stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
for l in p.stdout:
    sys.stdout.write(line(l))
    sys.stdout.flush()
sys.stderr.write("".join(map(line, p.stderr)))
sys.exit(p.wait())
"""


def rewording(url):
    """The application decides the same way when the engine words its descriptions, reasons and
    errors differently."""
    h = Home(url)
    conf = h.dir + "/.config/skein/"
    write = lambda name, v: open(conf + name, "w").write(v if isinstance(v, str) else json.dumps(v))
    write("routes/far.json", {"base_url": url, "model": "far", "billing": "metered", "stream": True})
    write("roles/fix.json", {"routes": ["mock"], "system_prompt": "Do.", "view": {"read": ["."], "write": ["."]}})
    alone = tempfile.mkdtemp(prefix="skein-reworded-")
    shutil.copy(BIN + "/skein-app", alone)
    write_shim = open(alone + "/skein", "w")
    write_shim.write(REWORDED.format(python=sys.executable, skein=SKEIN))
    write_shim.close()
    os.chmod(alone + "/skein", 0o755)

    def window():
        t = Window(h, 100, 40, args=" ", desk=False, env=f"exec {alone}/skein-app #")
        t.until("What shall we do|Ask anything|not ready|role talk")
        return t

    # Without a project, only `talk` can be used.
    work, h.work = h.work, h.dir
    t = window()
    t.type("Hello")
    Model.replies[:] = ["Good evening."]
    t.key("Enter", wait=0)
    ok("reworded: a conversation starts without file access", t.until("Good evening."), t.screen())
    t.type("/role", wait=0.4)
    t.key("Enter", wait=0.8)
    s = t.flat()
    ok("reworded: the descriptions really are different", "Reworded reach" in s and "reads files" not in s, t.screen())
    ok("reworded: a role that can change files is recognized", "The role edit doesn't exist yet" not in s and "not created yet" not in s, t.screen())
    t.close()
    h.work = work

    t = window()
    t.type("Slowly")
    Model.hold.clear()
    Model.replies[:] = [("Slow", "ly.")]
    t.key("Enter", wait=0)
    t.until("Slow")
    t.key("C-c", wait=0.5)
    t.key("C-c", wait=0.3)
    stopped = t.until("Reworded why")
    Model.hold.set()
    ok("reworded: a stop by the user is not displayed as a failure", stopped and "×" not in t.screen() and "Stopped:" not in t.screen() and t.screen().count("Reworded why") == 1, t.screen())
    ok("reworded: the thread can be continued here", t.until("/retry continues"), t.screen())
    t.type("/model far", wait=0.4)
    t.key("Enter", wait=0.4)
    ok("reworded: a metered model is named as metered before it is allowed", "Allow it?" in t.flat() and "can then use it, metered." in t.flat(), t.screen())
    t.key("Escape", "Escape", wait=0.3)
    t.key("C-u")
    t.type("/cost", wait=0.3)
    t.key("Enter", wait=0.6)
    ok("reworded: the usage is displayed", re.search(r"(?m)^ *total ", t.screen()) and "mock" in t.screen(), t.screen())
    t.close()

    write("routes/mock.json", "{\n  oops")
    t = window()
    ok("reworded: an invalid settings file is recognized", t.until("correct that file, then press Enter here"), t.screen())
    t.close()
    shutil.rmtree(alone)
    shutil.rmtree(h.dir)


# DESIGN.md COST-08
def known(url):
    """Context usage, cached tokens and cost are three separate values."""
    h = Home(url)
    route = {"base_url": url, "model": "mock", "billing": "metered", "stream": True, "provider_only": ["acme"], "context_tokens": 2000, "price": {"input_usd": "1", "output_usd": "4", "checked_on": time.strftime("%Y-%m-%d")}}
    save = lambda: json.dump(route, open(h.dir + "/.config/skein/routes/mock.json", "w"))
    save()
    open(h.work + "/long.txt", "w").write("words\n" * 900)
    t = Window(h, desk=False)
    Model.replies[:] = ["One."]
    t.type("First")
    t.key("Enter", wait=0)
    ok("cache usage is not shown if the provider did not report it", t.until("One.") and t.until("context 61%") and "cache" not in t.screen(), t.screen())
    Model.cache = {"cached_tokens": 900, "cache_write_tokens": 200}
    Model.replies[:] = ["Two."]
    t.type("Second")
    t.key("Enter", wait=0)
    ok("cache usage is shown next to context usage", t.until("Two.") and t.until("context 61% · cache 75%"), t.screen())
    route["price"]["input_usd"] = "3"
    save()
    n = Model.asked
    t.type("Third")
    t.key("Enter", wait=0.8)
    ok("a changed price blocks a message typed before it was shown", Model.asked == n and "nothing was sent" in t.flat() and "% Third" in t.flat(), t.screen())
    t.type(" time")
    ok("the changed price is shown before Enter", t.until("Third time") and "The price has changed since the last request here, from $1 in, $4 out per million tokens to $3 in, $4 out per million tokens." in t.flat(), t.screen())
    Model.replies[:] = [{"command": "cat long.txt"}, "TOO LONG"]
    t.key("Enter", wait=0)
    ok("if the context is exceeded, the hint offers /omit-output first", t.until("maximum context length exceeded") and t.until("/omit-output, then /retry continues"), t.screen())
    t.type("/omit-output")
    t.key("Enter", wait=0.5)
    ok("the same turn can continue after /omit-output", t.until("are no longer sent") and "/omit-output, then" not in t.screen() and "/retry continues" in t.flat(), t.screen())
    Model.replies[:] = ["Three."]
    Model.cache = {"cached_tokens": 0, "cache_write_tokens": 1100}
    t.type("/retry")
    t.key("Enter", wait=0)
    ok("after /omit-output the cache starts at 0% and the output is no longer sent", t.until("Three.") and t.until("cache 0%") and "words\\nwords" not in json.dumps(Model.bodies[-1]), t.screen())
    # A setting that requires confirmation: described by Skein, and displayed before Enter if known.
    route["max_tokens"] = 77
    save()
    n = Model.asked
    t.type("Fourth")
    t.key("Enter", wait=0.8)
    said = "mock has changed: max tokens was not set, is 77. To accept this: /model mock"
    ok("a changed route is refused with the command that accepts it", Model.asked == n and said in t.flat() and "% Fourth" in t.flat(), t.screen())
    t.type("!")
    ok("the changed route is shown before Enter", t.until("Fourth!") and said in t.flat(), t.screen())
    t.key("C-u")
    t.type("/model ", wait=0.4)
    ok("the model menu shows the changed setting", "Its settings have changed: max tokens was not set, is 77. Enter accepts this." in t.flat(), t.screen())
    t.key("Enter", wait=0.6)
    Model.replies[:] = ["Four."]
    t.type("Fourth")
    t.key("Enter", wait=0)
    ok("the thread continues after the change is accepted", t.until("Four\\.") and Model.bodies[-1]["max_tokens"] == 77, t.screen())
    t.type("/cost first")
    t.key("Enter", wait=0.4)
    ok("/cost shows exact token counts for the cache", "1,800 tokens read · at least 2,600 written, as counted by the provider" in t.flat(), t.screen())
    Model.cache = {}
    t.close()
    # Many models: usable ones first, in the configured order, others by typing.
    good = {"base_url": url, "model": "m", "billing": "local"}
    for i in range(14):
        json.dump({**good, "model": f"Maker/m{i}", **({"credential_file": "/gone"} if i == 0 else {})}, open(f"{h.dir}/.config/skein/routes/m{i}.json", "w"))
    json.dump({"routes": ["mock", *(f"m{i}" for i in range(14))]}, open(h.dir + "/.config/skein/roles/look.json", "w"))
    t = Window(h, desk=False)
    t.type("/model ", wait=0.4)
    ok("the model menu lists unusable models last", re.search(r"(?m)^› +mock [\s\S]*^ +m13 .*\n +m0\b.*not ready", t.screen()), t.screen())
    t.type("maker/M13", wait=0.3)
    ok("the model menu finds a model by the provider's name, ignoring case", re.search("(?m)^› +m13 ", t.screen()) and "m12" not in t.screen(), t.screen())
    t.key("C-u", wait=0.2)
    t.type("m0", wait=0.3)
    ok("an unusable model shows the reason", "/gone" in t.flat(), t.screen())
    t.key("Enter", wait=0.3)
    ok("Enter does not select an unusable model", "m0 is not usable" in t.flat() and "Model for" in t.flat(), t.screen())
    t.key("Escape")
    # An exact name wins over a longer name with the same prefix, and the list starts with the
    # current model.
    json.dump({"routes": ["m13", "m12", "m1", "mock"]}, open(h.dir + "/.config/skein/roles/look.json", "w"))
    t.close()
    t = Window(h, desk=False)
    t.type("/model m1", wait=0.3)
    ok("an exact name takes precedence over a longer name with the same prefix", re.search("(?m)^› +m1 ", t.screen()), t.screen())
    t.key("Enter", wait=0.4)
    t.type("/model ", wait=0.3)
    ok("the menu opens at the current model", re.search("(?m)^› +m1 .* now$", t.screen()), t.screen())
    t.key("Escape")
    t.close()
    # In a small window, the suggested command is not truncated, and the cost stays visible.
    json.dump({**good, "model": "mock", "stream": True, "context_tokens": 100}, open(h.dir + "/.config/skein/routes/m1.json", "w"))
    t = Window(h, 50, 16, desk=False)
    Model.replies[:] = ["Done."]
    t.type("Is it full?")
    t.key("Enter", wait=0)
    ok("a small window shows the context warning, the model and the cost", t.until("Done\\.") and t.until("! Context full\\. Use /omit-output to continue\\.\\n +mock .*\\$0"), t.screen())
    t.close()


def editing(url):
    """A role that can change files: how changes are displayed and undone."""
    h = Home(url)
    # Settings from before roles could change files.
    t = Window(h, desk=False)
    t.type("/role ", wait=0.3)
    ok("the role menu shows that edit has not been created", re.search(r"(?m)^ +edit +not created yet", t.screen()), t.screen())
    t.type("edit")
    ok("the role menu says how to create edit", "The role edit doesn't exist yet. To create it, run skein config in the shell" in t.flat() and "Enter creates the role" not in t.flat(), t.screen())
    t.key("Enter", wait=0.4)
    ok("Enter does not create a different role named edit", not os.path.exists(h.dir + "/.config/skein/roles/edit.md") and "is not usable" in t.flat(), t.screen())
    t.key("Escape")
    said = subprocess.run([SKEIN, "ask", "-r", "edit", "x"], env=h.env, cwd=h.work, stdin=subprocess.DEVNULL, capture_output=True, text=True).stderr
    ok("the shell says that edit does not exist and how to create it", "role \"edit\" doesn't exist yet" in said and "try: skein config" in said, said)
    subprocess.run([SKEIN, "config"], env=h.env, cwd=h.work, stdin=subprocess.DEVNULL, capture_output=True)
    t.type("/role edit", wait=0.4)
    ok("edit is available without restarting the application", re.search(r"(?m)^› +edit +changes files", t.screen()), t.screen())
    t.key("Right", wait=0.5)
    ok(
        "the role page shows its sections and always-visible Web search",
        "Role edit" in t.screen() and "Source & Files" in t.flat() and "Web search" in t.flat(),
        t.screen(),
    )
    ok("Local files is selected", role_setting(t, "Local files"))
    t.key("Enter", wait=0.3)
    ok(
        "Enter opens the inline editor without a popup menu",
        role_choice(t, "read") and "edit: Local files" not in t.flat(),
        t.screen(),
    )
    t.key("Left", wait=0.3)
    t.key("s", wait=0.3)
    ok("Save with no pending changes says so", "No pending changes to save." in t.flat(), t.screen())
    t.close()
    json.dump({"routes": ["mock"], "view": {"read": ["."], "write": ["."]}}, open(h.dir + "/.config/skein/roles/edit.json", "w"))
    file = h.work + "/lib/a.rs"
    old = "".join(f"fn step_{n}() {{}}\n" for n in range(1, 31))
    open(file, "w").write(old)
    t = Window(h, desk=False)
    ok("the start screen of a read-only role says how to allow changes", t.until("Ask about this directory") and "To allow changes, use" in t.flat(), t.screen())
    t.type("/role edit")
    t.key("Enter", wait=0.4)
    ok("the start screen of edit says that files can be changed", t.until("Its files can be changed, except") and "can be read but not changed" not in t.flat(), t.screen())
    Model.replies[:] = [{"command": "perl -pi -e 's/step_9/stage_9/' lib/a.rs; echo hi > new.txt"}, "Renamed."]
    t.type("Rename nine")
    t.key("Enter", wait=0)
    ok("a changed file is shown below the command that changed it", t.until("Renamed\\.") and re.search(r"edited +lib/a.rs +\+1 \u22121", t.screen()) and re.search(r"created +new.txt +\+1", t.screen()), t.screen())
    ok("the thread shows exactly the changed lines", "-fn step_9() {}" in t.screen() and "+fn stage_9() {}" in t.screen() and "step_8" not in t.screen(), t.screen())
    ok("the thread says which directory it can change", "can change files here only" in t.history(), t.history())
    ok("Skein reports that no command ran after the change", t.until("2 files changed, no command since · "), t.screen())
    t.type("/diff")
    t.key("Enter", wait=0.5)
    ok("/diff shows the changes with context lines", re.search(r"Last change  2 files · \+2 \u22121\nfor “Rename nine”\nin place: undo can revert all of it\n", t.screen()) and re.search(r"(?m)^    8  fn step_8\(\) \{\}$", t.screen()) and re.search(r"(?m)^    9 \+fn stage_9", t.screen()) and re.search(r"created new.txt  \+1", t.screen()), t.screen())
    ok("the name of a changed file links to its first change", t.until("Enter opens lib/a.rs at 9"), t.screen())
    t.key("Enter", wait=0.5)
    ok("the file opens at the first change", "current version" in t.screen() and re.search(r"›  9  fn stage_9", t.screen()), t.screen())
    t.key("Left", wait=0.3)
    t.key("Left", wait=0.4)
    now = open(file).read()
    open(file, "w").write("// top\n" * 5 + now)
    t.type("/diff")
    t.key("Enter", wait=0.5)
    ok("the link follows a line that has moved", t.until("Enter opens lib/a.rs at 14"), t.screen())
    t.key("Left", wait=0.4)
    open(file, "w").write(now)
    open(file, "a").write("// changed by the user\n")
    t.type("/undo")
    t.key("Enter", wait=0.6)
    ok("/undo names a file that was modified since and offers no undo", "have been modified since: lib/a.rs" in t.flat() and "Undo this change" not in t.screen() and "stage_9" in open(file).read(), t.screen())
    t.key("Left", wait=0.4)
    open(file, "w").write(old.replace("step_9", "stage_9"))
    t.type("/undo")
    t.key("Enter", wait=0.6)
    ok("/undo first shows the changes that it would revert", re.search("› *Undo this change", t.screen()) and "stage_9" in t.screen() and "new.txt" in t.screen() and "stage_9" in open(file).read(), t.screen())
    t.key("Right", wait=0.3)
    ok("→ does not undo", "Press Enter to undo it" in t.flat() and "stage_9" in open(file).read(), t.screen())
    # The user edits a file while looking at the preview.
    open(file, "a").write("// a late change\n")
    t.key("Enter", wait=0.6)
    ok("undo refuses a file that was modified after the preview", "lib/a.rs has been modified since" in t.flat() and "a late change" in open(file).read() and os.path.exists(h.work + "/new.txt"), t.screen())
    open(file, "w").write(old.replace("step_9", "stage_9"))
    t.key("Enter", wait=0.3)
    t.key("Enter", wait=0.6)
    ok("/undo restores all files of the turn", t.until("undone +lib/a.rs and new.txt are as they were before “Rename nine”") and open(file).read() == old and not os.path.exists(h.work + "/new.txt"), t.screen())
    t.type("/undo")
    t.key("Enter", wait=0.6)
    ok("a second /undo says that the change is already undone", "undone: the files are in their previous state" in t.flat() and "Undo this change" not in t.screen(), t.screen())
    t.key("Left", wait=0.4)
    t.type("/2")
    t.key("Enter", wait=0.4)
    ok("a command page marks a change that was undone", re.search(r"\+1 \u22121 · undone since", t.screen()), t.screen())
    t.key("Left", wait=0.4)
    t.type("/diff")
    t.key("Enter", wait=0.5)
    ok("/diff still shows the last undone change", t.until("undone: the files are in their previous state"), t.screen())
    t.key("Left", wait=0.4)
    Model.replies[:] = [{"command": "perl -pi -e 's/step/stage/' lib/a.rs; for i in 1 2 3 4 5 6 7 8 9 10 11; do echo hi > new$i; done"}, {"command": "ls lib"}, "All of them."]
    t.type("Rename all")
    t.key("Enter", wait=0)
    ok("a large change is summarized by line counts", t.until("All of them\\.") and re.search(r"edited +lib/a.rs +\+30 \u221230 · /\d+\n", t.screen()) and "stage_20" not in t.screen(), t.screen())
    ok("a command that changes many files is summarized in one row", re.search(r"edited +4 more files +/\d+\n", t.screen()) and t.until("12 files changed · "), t.screen())
    again = {"command": "for i in 1 2 3 4 5 6 7 8 9 10 11; do echo b >> new$i; done"}
    Model.replies[:] = [again, again, "Twice."]
    t.type("Add to them twice")
    t.key("Enter", wait=0)
    ok("a file changed by two commands is counted once", t.until("Twice\\.") and t.until("11 files changed, no command since · "), t.screen())
    t.type("/cost rename-nine")
    t.key("Enter", wait=0.5)
    ok("/cost shows the exact context size", re.search(r"Context +1,2\d\d (measured|of|tokens)", t.screen()), t.screen())
    t.key("Left", wait=0.4)
    Model.replies[:] = [{"command": "echo 1 > one"}, "Done."]
    t.type("Make a file called one, and say why it is there and what for")
    t.key("Enter", wait=0)
    t.until("Done\\.\\s+● 1 file changed")
    t.type("/undo")
    t.key("Enter", wait=0.6)
    t.key("Enter", wait=0.6)
    ok("the undo notice shortens a long message", t.until("undone +one is as it was before “Make a file called one, and …”\\."), t.screen())
    # This window does not know of a change made from a shell in a thread that changed no files.
    h.ask("-r", "edit", "-n", "idle", "Hello", replies=["Hi."])
    t.type("/show idle")
    t.key("Enter")
    t.until("Say something to idle")
    h.ask("idle", "Make another", replies=[{"command": "echo 2 > two"}, "Done."], word="reply")
    made = os.path.exists(h.work + "/two")
    t.type("/undo")
    t.key("Enter", wait=0.6)
    t.key("Enter", wait=0.6)
    ok("/undo includes changes made through skein in a shell", made and t.until("undone +two is as it was before") and not os.path.exists(h.work + "/two"), t.screen())
    t.key("C-u")
    t.type("/show rename-nine")
    t.key("Enter")
    t.until("Say something to rename-nine")
    # Two lines that differ only at the end.
    far = "x" * 60 + " and then " + "y" * 30
    open(h.work + "/long", "w").write(" " * 12 + far + " old\n")
    Model.replies[:] = [{"command": "perl -pi -e 's/old/new/' long"}, "Changed."]
    t.type("Change the long one")
    t.key("Enter", wait=0)
    ok("a small change with long lines is shown in full", t.until("Changed\\.\\s+● 1 file changed") and re.search("-x{60}.*y{30} old.*\\+x{60}.*y{30} new", re.sub("\\s+│?\\s*", " ", t.screen()), re.S), t.screen())
    Model.replies[:] = ["No gap below this.\n\n\n"]
    t.type("Short, please")
    t.key("Enter", wait=0)
    ok("blank lines at the end of an answer are not shown", t.until(r"No gap below this\.\n\n● "), t.screen())
    # Command output is most of the context, and the user can omit it.
    Model.replies[:] = [{"command": "seq 1 400"}, "Counted."]
    t.type("Count")
    t.key("Enter", wait=0)
    t.until("Counted\\.\\s+●")
    ok("the command output was sent", any("399" in str(m.get("content")) for m in Model.bodies[-1]["messages"]))
    t.type("/omit-output")
    ok("/omit-output describes what it does before Enter", "stops sending images and command output" in t.flat(), t.screen())
    t.key("Enter", wait=0)
    ok("the thread records that it was shortened", t.until("shorter +images and the output of the commands above are no longer sent"), t.screen())
    Model.replies[:] = ["Yes."]
    t.type("Do you know it still?")
    t.key("Enter", wait=0)
    ok("after /omit-output the output is not sent and the model is told", t.until("Yes\\.") and not any("399" in str(m.get("content")) for m in Model.bodies[-1]["messages"]) and any("from Skein: 400 lines" in str(m.get("content")) for m in Model.bodies[-1]["messages"]), Model.bodies[-1])
    ok("the journal still contains the omitted output", "399" in h.run("show", "-j", "rename-nine")[1])
    # An image dragged into the window arrives as its path.
    shot = h.work + "/at 7.31\u202fPM.png"
    open(shot, "wb").write(b"\x89PNG1")
    Model.replies[:] = ["Two pixels too low."]
    t.paste(shot.replace(" ", "\\ ") + " ")
    t.type("What is off?")
    ok("an attached image is named before Enter", re.search(r"Enter sends this to .* · with at 7\.31.PM\.png", t.flat()), t.screen())
    t.key("Enter", wait=0)
    sent = lambda: Model.bodies[-1]["messages"][-1]["content"]
    ok("the thread shows the name of the image", t.until(r"% \[at 7\.31.PM\.png\] What is off\?") and t.until("too low\\."), t.screen())
    ok("the image is sent", [p["type"] for p in sent()] == ["text", "image_url", "text"], sent())
    # The draft starts with a slash but is still a message.
    drag = shot.replace(" ", "\\ ")
    t.type("Is it better?")
    t.key("C-a")
    t.paste(drag + " ")
    t.key("C-c")
    ok("a draft that begins with an image can be restored", "Cleared. ↑ restores it." in t.flat(), t.screen())
    t.key("Up")
    Model.replies[:] = ["Much."]
    t.key("Enter", wait=0)
    ok("the message is sent", t.until("Much\\.\\s+●"), t.screen())
    ok("a sent draft does not reappear", "Is it better" not in t.screen().split("Much.")[1], t.screen())
    # An attachment that was not sent is not displayed as sent.
    n = Model.asked
    t.paste(f"Why no {h.work}/out.png and {drag}")
    os.remove(shot)
    t.key("Enter")
    ok("a message is not sent if its image no longer exists", "Not sent yet." in t.flat() and Model.asked == n, t.screen())
    Model.replies[:] = ["No idea."]
    t.key("Enter", wait=0)
    replied = t.until("No idea\\.") is not None
    last_user = next((m["content"] for m in reversed(Model.bodies[-1]["messages"]) if m["role"] == "user"), None) if Model.bodies else None
    after_much = t.unwrapped().split("Much.")[-1]
    ok(
        "a path within a sentence is not attached as an image",
        replied
        and isinstance(last_user, str)
        and f"{h.work}/out.png and" in last_user
        and "/out.png and" in after_much
        and "[at 7" not in after_much,
        t.screen(),
    )
    # Regression fixture: verify unwrap_soft_wrapped handles a deliberately long TMPDIR path
    # across mid-token wraps, word-boundary wraps, and intentional newlines.
    long_dir = "/private/var/folders/aa/example000000000000000000000000/T/long-tmpdir-regression-fixture-0123456789-abcdefghijklmnopqrstuvwxyz"
    wrapped_fixture = (
        f"  % Why no {long_dir}/         01:43\n"
        f"    work/out.\n"
        f"    png and {long_dir}/work/other.png\n"
        f"    and {long_dir}/work/third.png\n\n"
        f"    command: {long_dir}/\n"
        f"    mock-mcp.py\n"
        f"    args: (none)\n"
        f"    env_allow: (none)\n"
    )
    unwrapped_fixture = unwrap_soft_wrapped(wrapped_fixture)
    ok(
        "soft-wrapped long temporary directory paths reconstruct while preserving field newlines",
        f"{long_dir}/work/out.png and {long_dir}/work/other.png and {long_dir}/work/third.png" in unwrapped_fixture
        and f"command: {long_dir}/mock-mcp.py\n    args: (none)\n    env_allow: (none)" in unwrapped_fixture,
        unwrapped_fixture,
    )
    # Interrupted while an image is being sent.
    Model.replies[:] = [{"command": "echo 1 > half"}, {"command": "sleep 60"}, "Never."]
    t.type("Make half of it")
    t.key("Enter", wait=0)
    t.until("running sleep 60")
    t.key("C-c", wait=0.3)
    t.type("wait")
    ok("typing after Ctrl-C cancels the offer to stop", t.until("% wait"), t.screen())
    t.key("C-c", wait=0.3)
    t.key("C-c", wait=0.3)
    t.key("C-c", wait=0)
    ok("stopped work reports the changed files", t.until("You stopped it\\. 1 file changed\\. Everything up to this point is kept"), t.screen())
    Model.replies[:] = [{"command": "echo 2 > half"}, "FAIL"]
    t.type("Again")
    t.key("Enter", wait=0)
    ok("a failed request reports the changed files", t.until("HTTP 500\\s+1 file changed, no command since\\."), t.screen())
    # A partial path and Tab complete as they do in a shell.
    t.type("What does (li")
    t.key("Tab", wait=0.4)
    ok("Tab completes a path within a sentence", "% What does (lib/a.rs" in t.screen(), t.screen())
    t.key("C-u", wait=0.2)
    t.type("Is lib/a here")
    for _ in " here":
        t.key("Left", wait=0.02)
    t.key("Tab", wait=0.4)
    ok("Tab adds no second space within a sentence", "% Is lib/a.rs here" in t.screen(), t.screen())
    t.key("End", wait=0.1)
    t.key("C-u", wait=0.2)
    t.type("Is it either/or")
    t.key("Tab", wait=0.4)
    ok("Tab leaves words that are not paths unchanged", re.search("% Is it either/or *$", t.screen(), re.M), t.screen())
    t.key("C-u", wait=0.2)
    # Even after earlier free replies, a local proxy may have charged this request.
    n = Model.asked
    Model.replies[:] = ["BUSY", "Unexpected automatic retry."]
    t.type("Are you there?")
    t.key("Enter", wait=0)
    ok("a local overload reports the refusal", t.until("HTTP 429"), t.screen())
    time.sleep(2.2)
    ok("an ambiguous refusal needs an explicit retry", Model.asked == n + 1 and "Retrying in" not in t.flat(), t.screen())
    Model.replies.clear()
    t.type("/undo")
    ok("a single matching command is described in full", "shows what undo would revert" in t.flat() or "revert it after confirmation" in t.flat(), t.screen())
    t.key("C-u")
    t.close()
    os.makedirs(h.dir + "/tools")
    json.dump({"routes": ["mock"], "view": {"read": [".", h.dir + "/tools"], "write": ["."]}}, open(h.dir + "/.config/skein/roles/edit.json", "w"))
    t = Window(h, desk=False)
    t.type("/role edit")
    t.key("Enter", wait=0.4)
    Model.replies[:] = ["Done."]
    t.type("Something else")
    t.key("Enter", wait=0)
    ok("the thread lists additional readable directories after the writable one", t.until("can change files here only · can read ~/tools too"), t.screen())
    t.close()
    # On another volume, copies need space, so large files are not copied.
    volume, image = h.dir + "/volume", h.dir + "/image.sparseimage"
    os.makedirs(volume)
    subprocess.run(["hdiutil", "create", "-quiet", "-size", "200m", "-fs", "APFS", "-type", "SPARSE", "-volname", "skein", image], check=True)
    subprocess.run(["hdiutil", "attach", "-quiet", "-nobrowse", "-mountpoint", volume, image], check=True)
    try:
        subprocess.run(["git", "init", "-q", volume], check=True)
        with open(volume + "/film", "w") as f:
            f.truncate(65 << 20)
        t = Window(h, desk=False, folder=volume)
        t.type("/role edit")
        t.key("Enter", wait=0.4)
        Model.replies[:] = [{"command": "rm film"}, "Removed."]
        t.type("Remove the film")
        t.key("Enter", wait=0)
        ok("the thread says before a change which files can't be restored", t.until("Removed\\.") and re.search(r"rm film(.|\n)*no undo +/undo can't restore 1 file \(65 MB\)(.|\n)*deleted +film", t.screen()), t.screen())
        t.until("● 1 file changed")
        t.type("/undo", wait=0.4)
        t.key("Enter", wait=0.6)
        ok("/undo refuses a change to a file that wasn't copied", "film was too large to be stored" in t.flat() and not os.path.exists(volume + "/film"), t.screen())
        t.close()
    finally:
        subprocess.run(["hdiutil", "detach", "-quiet", "-force", volume])


def manual(url):
    """Every example in skein.1, unchanged and in order, in a directory with uncommitted changes."""
    page = open(os.path.join(check.ROOT, "skein.1")).read()
    # Every setting must be documented there.
    code = "".join(open(os.path.join(check.ROOT, "src", f)).read() for f in ("config.rs", "price.rs"))
    fields = [f for n in ("StopConfig", "ViewConfig", "RunLimitsConfig", "RouteConfig", "PriceConfig", "ConditionalPrice") for f in re.findall(r"(?m)^    pub (\w+):", re.search(rf"pub struct {n} \{{.*?\n\}}", code, re.S)[0])]
    told = page.split(".Sh SETTINGS")[1].split("\n.Sh ")[0]
    missing = [f for f in fields if not re.search(rf"\b{f}\b", told) and f not in ("resolved", "keys", "held")]
    ok("the manual documents every setting", len(fields) > 25 and not missing, missing)
    lines = [l.replace(r"\(dq", '"').replace(r"\-", "-") for l in re.findall(r"(?m)^\.Dl \$ (.*)$", page)]
    h = Home(url)
    os.rmdir(h.work + "/.git")
    json.dump({"routes": ["mock"], "view": {"read": ["."], "write": ["."]}}, open(h.dir + "/.config/skein/roles/edit.json", "w"))
    env = {**h.env, "PATH": BIN + ":/usr/bin:/bin", "EDITOR": "sh -c 'echo More. >> \"$0\"'"}
    sh = lambda c: subprocess.run(["/bin/sh", "-c", c], env=env, cwd=h.work, stdin=subprocess.DEVNULL, capture_output=True, text=True, timeout=60)
    sh("echo 'timeout = 30' > a.conf; git init -q; git add .; git -c user.name=x -c user.email=x@example.invalid commit -qm x; echo 'timeout = 3' > a.conf; printf '\\211PNG' > window.png")
    sends = lambda line: " ask " in f" {line}" or " reply " in line or " retry " in line
    for line in lines:
        cut = " ask -d " in line
        # Work that is still running is stopped while a response is being received.
        Model.replies[:] = [("Half ", "of it.")] if cut else ["A timeout is set at `a.conf:1`."]
        edits = " -r edit " in line and sends(line)
        if edits:
            Model.replies[:] = [{"command": "echo x > lib/stage"}, "Renamed."]
        if " audit " in line and sends(line):
            Model.replies[:] = [{"subagents": [{"name": "lib", "task": "Look at lib."}]}, "Nothing there.", "All is well."]
        if cut:
            Model.hold.clear()
        elif " stop " not in line:
            Model.hold.set()
        asked, before = Model.asked, Model.wrote
        r = sh(line)
        ok(f"$ {line}", r.returncode == 0, r)
        while (cut and Model.wrote == before) or (" -d " in line and Model.asked == asked):
            time.sleep(0.01)
        more = 2 if " audit " in line and sends(line) else edits
        ok("  sends the expected number of requests", Model.asked == asked + sends(line) + more, (asked, Model.asked))
        if "git diff" in line:
            ok("  the change is included in the request", "+timeout = 3" in json.dumps(Model.bodies[-1]["messages"]), Model.bodies[-1])
    for f in ("answer.md", "review.md"):
        ok(f"{f} contains only the answer", open(f"{h.work}/{f}").read() == "A timeout is set at `a.conf:1`.\n", open(f"{h.work}/{f}").read())
    ok("the manual contains examples", len(lines) >= 10, lines)
    shutil.rmtree(h.dir)


# DESIGN.md WORK-03 DEL-01
def choosing(url):
    """Models, cost and context usage, renaming, archiving, and unsent messages."""
    h = Home(url)
    conf = h.dir + "/.config/skein/"
    json.dump({"base_url": url, "model": "mock", "billing": "metered", "stream": True, "provider_only": ["acme"], "reasoning_effort": "high", "efforts": ["high"], "context_tokens": 1500,
               "price": {"input_usd": "3.00", "cached_input_usd": "0.30", "output_usd": "15.00", "checked_on": "2020-01-31"}}, open(conf + "routes/dear.json", "w"))
    json.dump({"routes": ["mock", "dear"], "view": {"read": ["."]}}, open(conf + "roles/look.json", "w"))
    host = url.split("/")[2]
    who, new = f"acme at {host}", "hasn't received this thread before and will be sent all of it"
    about = f"mock · {who} · effort high · metered · $3.00 in, $0.30 cached, $15.00 out per million tokens, checked 2020-01-31, may be out of date"
    row = lambda name: next(a for a in json.loads(h.run("list", "-aj")[1])["threads"] if a["name"] == name)
    drafts = lambda: sorted(os.listdir(h.state + "/drafts")) if os.path.isdir(h.state + "/drafts") else []

    t = Window(h, desk=False)
    t.until("What shall we do")
    ok("a new thread shows its directory and model before the first message", "mock · on this computer · a new thread in ~/work" in t.flat(), t.screen())
    Model.replies[:] = ["Here."]
    n = Model.asked
    t.type("Where is five?")
    t.key("Enter", wait=0)
    ok("model, cost and context are shown below a thread", t.until("Here.") and t.until(r"on this computer · role look +\$0") and re.search(r"─ context 1.2k tokens\n", t.screen()) and re.search(r"mock · on this computer · role look +\$0$", t.screen()), t.screen())
    t.type("/model ", wait=0.4)
    s = t.flat()
    ok("/model groups models by their status in this thread", "Model for five" in s and re.search(r"Recently used.* mock +mock .*Allowed by role look.* dear ", s) and "Other models…" in s, t.screen())
    t.key("Down")
    ok("the selected model shows its details and new recipients", about in t.flat() and f"{who} {new}." in t.flat(), t.screen())
    t.key("Enter", wait=0.4)
    ok("selecting a model is recorded and sends no request", "now mock · effort high · acme at" in t.flat() and Model.asked == n + 1 and "* dear" in h.run("model", "five")[1], t.screen())
    t.key("C-d", wait=0.3)
    t.close()

    for w in (100, 40):
        t = Window(h, w, 30, desk=False)
        t.type("/show five")
        t.key("Enter", wait=0.3)
        t.type("/model dear", wait=0.3)
        ok(f"{w} columns: the model details are shown in full", about in t.flat(), t.screen())
        t.key("Escape")
        t.close()
    t = Window(h, desk=False)
    t.type("/show five")
    t.key("Enter", wait=0.3)
    t.type("Go on")
    ok("after a restart the selected model and its new recipient are shown", f"continues from there. {who} {new}." in t.flat() and "acme" in t.flat(), t.screen())
    Model.replies[:] = ["With pleasure.", "Again."]
    t.key("Enter", wait=0)
    ok("the message is sent once with the selected settings", t.until("With pleasure.") and Model.asked == n + 2 and Model.bodies[-1]["provider"]["only"] == ["acme"] and Model.bodies[-1]["reasoning"]["effort"] == "high", Model.bodies[-1])
    ok("an unreported cost is unknown, and a nearly full context shows a warning", t.until(r"1 request at\s+unknown cost") and t.until("context 82%") and "Requests fail once the context is full. /omit-output frees up context" in t.flat(), t.screen())
    t.type("More")
    ok("a provider that has received the thread is not announced again", new not in t.flat().split("% More")[1], t.screen())
    t.key("C-u")

    t.type("/cost")
    t.key("Enter", wait=0.4)
    # Around midnight, there are two days.
    table = [" ".join(l.split()) for l in h.run("cost")[1].splitlines()]
    s = [" ".join(l.split()) for l in t.screen().splitlines()]
    ok("/cost prints the same table as skein cost", len(table) in (3, 4) and all(l in s for l in table) and table[-1] == "total $0.00 1 -", (table, t.screen()))
    t.key("Escape", wait=0.3)
    for w, h_ in ((40, 40), (100, 40)):
        t.size(w, h_)
        t.type("/stats")
        t.key("Enter", wait=0.4)
        used = json.loads(h.run("stats", "-j")[1])["periods"][-1]["usage"]
        s = t.screen()
        ok(f"{w} columns: /stats shows requests and tokens, and unknown costs separately", re.search(rf"requests .* {used['requests']}\n", s) and re.search(rf"input tokens .* {used['tokens_in']:,}\n", s) and re.search(r"unknown costs .* 1\n", s) and ("30 DAYS" in s) == (w == 100), (used, s))
        t.key("Escape", wait=0.3)

    for w, h_ in ((100, 11), (30, 34)):
        t.size(w, h_)
        ok(f"{w}x{h_}: context usage is visible", t.until("82%"), t.screen())
    t.size(100, 34)
    # The application is killed with unsent text in two places.
    t.type("Half a thou")
    t.kill_application()
    t.close()
    ok("a stored draft is readable only by the user", len(drafts()) == 1 and os.stat(f"{h.state}/drafts/{drafts()[0]}").st_mode & 0o77 == 0, drafts())
    t = Window(h, desk=False)
    ok("a thread's draft does not appear in a new thread", "Half a thou" not in t.screen(), t.screen())
    t.type("A new idea")
    t.kill_application()
    t.close()
    t = Window(h, desk=False)
    ok("an unsent question is restored after a restart", re.search("(?m)^% A new idea", t.screen()), t.screen())
    t.key("C-u")
    t.type("/show five")
    t.key("Enter", wait=0.3)
    ok("a thread's draft is restored after a restart", re.search("(?m)^% Half a thou", t.screen()) and Model.asked == n + 2, t.screen())
    t.key("C-f")
    t.type("pleasure", wait=0.3)
    t.key("Escape", wait=0.3)
    ok("a history search preserves the draft", re.search("(?m)^% Half a thou$", t.screen()) and len(drafts()) == 1, t.screen())
    t.key("C-u")
    ok("clearing a draft deletes its file", drafts() == [], drafts())
    t.type("Another")
    t.key("C-c")

    t.type("/rename step five of many")
    t.key("Enter", wait=0.4)
    s = t.screen()
    ok("/rename renames the thread for the shell", [l.split()[0] for l in h.run("list")[1].splitlines()] == ["step-five-many"] and "Say something to step-five-many" in s, s)
    ok("renaming prints nothing twice", t.history().count("With pleasure.") == 1, t.history())
    t.type("still here")
    ok("the thread continues under its new name", "Enter sends this to step-five-many" in t.flat(), t.screen())
    t.key("C-d", "C-u")
    t.type("/archive")
    t.key("Enter", wait=0.4)
    ok("/archive removes the thread from both lists", "1 thread archived" in t.screen() and "step-five-many" not in t.screen() and h.run("list")[1] == "" and "step-five-many" in h.run("list", "-a")[1], t.screen())
    t.type("/search pleasure")
    ok("/search finds an archived thread", t.until("Enter opens step-five-many", 5), t.screen())
    t.key("Enter", wait=0.3)
    Model.replies[:] = ["Welcome back."]
    t.key("i")
    t.type("Back")
    t.key("Enter", wait=0)
    ok("a message returns an archived thread to the list", t.until("Welcome back.") and "step-five-many" in h.run("list")[1], t.screen())
    cost = h.run("cost")[1]
    t.type("/rm")
    t.key("Enter", wait=0.4)
    ok("/rm without a name deletes nothing", "To delete it permanently, type its full name: /rm step-five-many" in t.flat() and "step-five-many" in h.run("list")[1], t.screen())
    t.key("C-u")
    t.type("/rm step-five-many")
    t.until("Enter deletes step-five-many for good")
    t.key("Enter", wait=0.6)
    ok("/rm with the full name deletes the thread", "step-five-many" not in t.flat() and "n new" in t.screen() and h.run("list", "-a")[1] == "" and not os.listdir(h.state + "/threads/look"), t.screen())
    ok("the cost of a deleted thread is still counted", h.run("cost")[1] == cost, h.run("cost")[1])
    Model.replies[:] = ["Hello."]
    t.type("Only for this thread")
    t.key("Enter", wait=0)
    t.until("Hello.")
    name = h.run("list")[1].split()[0]
    t.type("and only for it")
    asked = len(Model.bodies)
    code = h.run("rm", name)[0]
    # As after `skein stats --delete-records`, no usage record of the deleted thread remains.
    for record in os.listdir(h.state + "/spent"):
        os.remove(os.path.join(h.state, "spent", record))
    t.key("Enter", wait=1.5)
    t.key("Enter", wait=1.5)
    ok("a message to a thread deleted elsewhere does not start a new one", code == 0 and len(Model.bodies) == asked and h.run("list", "-a")[1] == "", t.screen())
    ok("the deleted thread is reported and the message is kept", f"{name} no longer exists" in t.flat() and "and only for it" in t.flat() and "a new thread in" not in t.flat(), t.screen())
    t.type("!")
    time.sleep(0.4)
    drafts = [open(os.path.join(h.state, "drafts", f)).read() for f in os.listdir(h.state + "/drafts") if not f.startswith("new")]
    ok("the draft of a deleted thread is removed from the disk", not any("only for it" in d for d in drafts), drafts)
    t.key("C-u")
    t.close()

    # For a new thread.
    t = Window(h, desk=False)
    t.type("/model dear", wait=0.3)
    ok("/model selects a model for the next new thread", "Model for the next new thread" in t.flat() and re.search("(?m)^› +dear ", t.screen()), t.screen())
    t.key("Enter", wait=0.3)
    ok("the new thread shows the selected model", "acme at" in t.flat().split("a new thread in")[0][-200:], t.screen())
    t.key("C-d", wait=0.3)
    t.close()
    t = Window(h, desk=False)
    ok("the selected model is kept after a restart", "acme at" in t.flat().split("a new thread in")[0][-200:], t.screen())
    Model.replies[:] = ["Dearly."]
    t.type("Is it dear?")
    t.key("Enter", wait=0)
    ok("the new thread uses the selected model", t.until("Dearly.") and Model.bodies[-1]["provider"]["only"] == ["acme"], t.screen())
    t.close()
    t = Window(h, desk=False)
    ok(
        "the selection applies to one new thread only",
        t.until("Resume .* with Enter, or type to start") is not None
        and "mock · on this computer" in t.flat()
        and "acme at" not in t.flat()
        and "a new thread in" not in t.flat(),
        t.screen(),
    )
    t.key("Left", wait=0.3)
    t.key("n", wait=0.3)
    ok("a new thread in ~/work uses the default model again", t.until("mock · on this computer · a new thread in ~/work") is not None and "acme at" not in t.flat(), t.screen())
    t.type("/effort hi", wait=0.3)
    ok("a route without listed efforts can't be pinned", "doesn't list the efforts" in t.flat(), t.screen())
    t.key("Escape")
    # Running work keeps its model, and this is reported.
    Model.hold.clear()
    Model.replies[:] = [("Slow", "ly.")]
    t.type("Take long")
    t.key("Enter", wait=0)
    t.until("Slow")
    t.type("/model dear", wait=0.3)
    allowed = open(conf + "roles/look.json").read()
    ok("/model can be opened while the thread is working", "Model for take-long" in t.flat() and "is working. This can be changed when it is done." in t.flat() and "Enter selects" not in t.flat() and re.search("(?m)^› +dear ", t.screen()), t.screen())
    t.key("Enter", wait=0.3)
    ok("Enter does not change the model while the thread is working", "Model for take-long" in t.flat() and "* mock" in h.run("model", "take-long")[1] and open(conf + "roles/look.json").read() == allowed, t.screen())
    Model.hold.set()
    ok("the open menu becomes usable when the work ends", t.until("Enter selects") and "is working" not in t.flat(), t.screen())
    t.key("Enter", wait=0.6)
    ok("the model is changed", "* dear" in h.run("model", "take-long")[1], t.screen())
    t.close()
    pinning(h, conf, url)
    # No available models: the reason is displayed.
    open(conf + "roles/look.json", "w").write("{")
    t = Window(h, desk=False)
    t.type("/model ", wait=0.3)
    ok("the menu names the settings that can't be read", 'role "look"' in t.flat(), t.screen())
    t.close()
    shutil.rmtree(h.dir)


def pinning(h, conf, url):
    """A pinned effort: it persists, is displayed, and is not changed by selecting a model."""
    def route(name, **more):
        json.dump({"base_url": url, "model": "mock", "billing": "metered", "stream": True, "provider_only": ["acme"], **more}, open(f"{conf}routes/{name}.json", "w"))
    old = open(conf + "roles/look.json").read()
    route("wide", efforts=["low", "high", "xhigh"], reasoning_effort="low")
    route("slim", efforts=["low", "high"])
    json.dump({"routes": ["wide", "slim"], "view": {"read": ["."]}}, open(conf + "roles/look.json", "w"))
    effort = lambda: Model.bodies[-1]["reasoning"]["effort"]
    marked = lambda name: next(l for l in h.run("effort", name)[1].splitlines() if l.startswith("*"))
    def choose(t, line):
        t.type(line)
        time.sleep(0.2)
        t.key("Enter", wait=0.5)
    t = Window(h, desk=False)
    t.type("/effort ", wait=0.3)
    ok("/effort lists the supported efforts and the current one", re.search(r"(?m)^› +default +as set in the route: low .*now$\n +low *\n +high *\n +xhigh", t.screen()), t.screen())
    t.key("Escape")
    choose(t, "/effort xh")
    ok("a new thread can start with a pinned effort", "effort xhigh, pinned" in t.flat(), t.screen())
    t.key("C-d", wait=0.3)
    t.close()
    t = Window(h, desk=False)
    ok("the pinned effort is kept after a restart", "effort xhigh, pinned" in t.flat(), t.screen())
    Model.replies[:] = ["Thought hard."]
    t.type("Pinned question")
    t.key("Enter", wait=0)
    ok("the pinned effort is sent and shown", t.until("Thought hard.[\\s\\S]*●") and effort() == "xhigh" and "effort xhigh, pinned" in t.flat() and marked("pinned-question") == "* xhigh  pinned", t.screen())
    n = Model.asked
    t.type("/model slim", wait=0.3)
    ok("the menu says that a model does not support the pinned effort", "It doesn't support the pinned effort, so the pin will be removed." in t.flat(), t.screen())
    t.key("Escape")
    ok("viewing the menu changes nothing", marked("pinned-question") == "* xhigh  pinned" and Model.asked == n, t.screen())
    choose(t, "/effort high")
    ok("a changed pin is recorded in the thread", "now mock · effort high, pinned · acme at" in t.flat(), t.screen())
    choose(t, "/model slim")
    Model.replies[:] = ["As before."]
    t.type("And now?")
    t.key("Enter", wait=0)
    ok("the pin is kept when the model supports it", t.until("As before.[\\s\\S]*●") and effort() == "high" and marked("pinned-question") == "* high  pinned", (Model.bodies[-1], t.screen()))
    # The route no longer supports it, but the pin can still be removed.
    route("slim", efforts=["low"])
    t.type("/effort ", wait=0.3)
    ok("a pinned effort that the route no longer supports is reported", "high pinned, but not supported by this route" in t.flat(), t.screen())
    t.key("Escape")
    t2 = Window(h, 60, 14, desk=False)
    t2.type("/show pinned-question")
    t2.key("Enter", wait=0.3)
    ok("a low window still shows the pinned effort", "mock · effort high, pinned" in t2.flat(), t2.screen())
    t2.close()
    choose(t, "/effort default")
    ok("the pin can be removed", marked("pinned-question") == "* default  not set" and "effort high" not in t.flat().split("% Say")[1], t.screen())
    t.close()
    t = Window(h, desk=False)
    ok("a new thread does not inherit the pin of the last one", ", pinned" not in t.flat(), t.screen())
    t.close()
    open(conf + "roles/look.json", "w").write(old)


def acting(h):
    """Asking, continuing, stopping and quitting in the application."""
    row = lambda name: next(a for a in json.loads(h.run("list", "-j")[1])["threads"] if a["name"] == name)
    said = lambda: [m["content"] for m in Model.bodies[-1]["messages"] if m["role"] == "user"]
    t = Window(h, desk=False)
    n = Model.asked
    Model.hold.clear()
    Model.replies[:] = [("See `lib/a.rs:5`.\n\nAnd ", "that is all."), "You are welcome."]
    t.type("Where is five?")
    ok("before Enter the hint says that a new thread starts, and where", "Enter starts this as a new thread in " in t.flat() and "/work: five" in t.flat(), t.screen())
    t.key("Enter", wait=0)
    ok("the partial response is displayed while it is received", t.until("See `?lib/a.rs:5"), t.screen())
    late = time.time() - Model.wrote
    ok(f"a partial response is displayed within 200 ms: {late * 1000:.0f} ms", late < 0.2, late)
    ok("a live response shows no refresh time", t.until("writing .*since") and "last checked" not in t.screen(), t.screen())
    t.type("Thanks!")
    ok("the hint explains Enter and Tab while the thread is working", "Enter: five gets this before its next step · Tab: when it is done" in t.flat(), t.screen())
    t.key("C-u", wait=0.2)
    t.type("And lib/")
    ok("Tab first completes a partial path, and the hint says so", t.until("before its next step · Tab completes") , t.screen())
    t.key("Tab", wait=0.4)
    ok("after a complete path Tab queues the message", "% And lib/a.rs" in t.screen() and "Tab: when it is done" in t.flat(), t.screen())
    t.key("C-u", wait=0.2)
    t.type("Thanks!")
    t.key("Enter", wait=0.4)
    ok("a queued message is shown below the work", re.search(r"(?m)^% Thanks! +before its next step · /unsend", t.screen()) and Model.asked == n + 1 and len(row("five")["waiting"]) == 1, t.screen())
    ok("the partial response is still shown once", t.screen().count("lib/a.rs:5") == 1, t.screen())
    t.type("/unsend")
    t.key("Enter", wait=0.4)
    ok("/unsend returns a queued message to the input line", re.search(r"(?m)^% Thanks!", t.screen()) and "/unsend" not in t.screen() and row("five")["waiting"] == [], t.screen())
    t.key("Tab", wait=0.4)
    ok("a message can be queued until the work is finished", re.search(r"(?m)^% Thanks! +when it is done", t.screen()) and row("five")["waiting"][0]["later"], t.screen())
    Model.hold.set()
    ok("the queued message is sent and answered once", t.until("You are welcome.") and Model.asked == n + 2 and said() == ["Where is five?", "Thanks!"], t.screen())
    ok("no message remains queued", t.until("(?s)You are welcome.*Say something to five") and "/unsend" not in t.screen(), t.screen())
    Model.replies[:] = [{"command": "sleep 3; ls"}, "Only one, then."]
    t.type("What is here?")
    t.key("Enter", wait=0)
    t.until("sleep 3; ls")
    t.type("Just the first")
    t.key("Enter", wait=0)
    ok("a message sent during a command is delivered with its output", t.until("Only one, then.") and said()[-2:] == ["What is here?", "Just the first"], t.screen())
    ok("the message is shown where the model received it", re.search(r"(?s)sleep 3; ls.*Just the first.*Only one, then\.", t.history()) and t.history().count("Just the first") == 1, t.history())
    n = Model.asked - 2
    said_by = [e["by"] for e in map(json.loads, h.run("show", "-j", "five")[1].splitlines()) if e["event"] == "said"]
    ok("the journal attributes the messages to the owner", said_by == ["owner"] * 4, said_by)

    Model.hold.clear()
    Model.replies[:] = [("Going ", "nowhere."), "Here again."]
    t.type("Take your time")
    t.key("Enter", wait=0)
    ok("the thread is working", t.until("Going"), t.screen())
    t.key("C-c")
    ok("Ctrl-C offers to stop, without a cost notice for a local model", "Enter, or Ctrl-C again, stops five" in t.flat() and "may still be billed" not in t.flat(), t.screen())
    t.key("C-c")
    ok("the thread is stopped", t.until("You stopped it. Everything up to this point is kept.") and t.history().lower().count("stopped it") == 1 and t.until("/retry continues") and row("five")["state"] == "stopped", t.screen())
    ok("a partial response is kept and marked", "Going" in t.history(), t.history())
    t.type("/retry")
    ok("/retry warns that the request may already have been billed", "may already have been billed" in t.flat(), t.screen())
    Model.hold.set()
    t.key("Enter", wait=0)
    ok("/retry continues the thread", t.until("Here again."), t.screen())

    was = said()
    # A search result opens at the matching text, even far down in a long answer.
    long = "\n\n".join(f"Paragraph {i}." for i in range(60)) + "\n\nA grey heron stands there.\n\n" + "purple martin, " * 40 + "\n\n" + "\n\n".join(f"After {i}." for i in range(30))
    h.ask("-n", "birds", "Which birds?", replies=[{"command": "echo " + "wide " * 14 + "end; true"}, "| Bird | Where it stands all day | What it does there |\n|---|---|---|\n| Goose | " + "on the wide green lawn " * 3 + "| " + "it looks at whoever comes along " * 3 + "|\n\n" + long])
    t.type("/list")
    t.key("Enter", wait=0.4)
    t.type("/search grey HERON")
    t.until("Enter opens")
    t.key("Enter", wait=0.4)
    ok("search opens the match and highlights it", "4mgrey heron" in t.tmux("capture-pane", "-p", "-e", "-t", "t"), t.screen())
    t.type("/list")
    t.key("Enter", wait=0.3)
    t.type("/search purple martin")
    t.until("Enter opens")
    t.key("Enter", wait=0.4)
    s = t.tmux("capture-pane", "-p", "-e", "-t", "t")
    ok("a match that wraps to the next row is highlighted", re.search(r"purple\s*$", t.screen(), re.M) and not re.search(r"(?m)^ *martin", s) and re.search(r"(?m)^ *\x1b\[[0-9;]*4mmartin", s), repr(s))
    h.ask("-n", "newcomer", "Who is new?", replies=["I am."])
    t.type("/show newcomer")
    t.key("Enter", wait=0.6)
    ok("a thread started elsewhere is found by name", "I am." in t.screen(), t.screen())
    h.run("rm", "newcomer")
    # Moving up by one row in an output does not return to its start.
    h.ask("-n", "steps", "Which steps?", replies=[{"command": "grep -rn 'fn step' lib"}, "These."])
    t.type("/show steps")
    t.key("Enter", wait=0.4)
    t.key("C-o", wait=0.3)
    t.key("End", wait=0.2)
    for _ in range(45):
        t.key("Up", wait=0.02)
        if "a.rs at 1 " in t.flat():
            break
    ok("→ selects the first file name in command output", "a.rs at 1 " in t.flat() and not re.search(r"(?m)^ran", t.screen()), t.screen())
    h.run("rm", "steps")
    t.type("/show birds")
    t.key("Enter", wait=0.4)
    s = t.history()
    ok("a table that is too wide wraps within its columns", re.search(r"(?m)^  Bird +Where it stands all day +What it does there$", s) and re.search(r"(?m)^  Goose  on the wide.*  it looks at", s), s)
    before, t = t, Window(h, 150, desk=False)
    t.type("/")
    t.key("C-u")
    t.type("/list")
    t.key("Enter", "Escape", wait=0.3)
    ok("redrawing leaves no copies above the input line", t.history().count("What shall we do") == 1, t.history())
    t.type("/show birds")
    t.key("Enter", wait=0.4)
    ok("a wide window shows a long command in full", re.search(r"\$ echo (wide ){14}end; true +1 line", t.history()), t.history())
    t.close()
    t = before
    t.type("/show five")
    t.key("Enter", wait=0.4)

    # On a metered route, stopping mentions the cost.
    conf = h.dir + "/.config/skein/"
    json.dump({**json.load(open(conf + "routes/mock.json")), "billing": "metered"}, open(conf + "routes/paid.json", "w"))
    json.dump({"routes": ["paid"], "system_prompt": "Talk."}, open(conf + "roles/paid.json", "w"))
    Model.hold.clear()
    Model.replies[:] = [("Dear ", "words.")]
    p = h.run("ask", "-r", "paid", "-n", "paid", "Is it dear?", wait=False)
    before, t = t, Window(h, desk=False)
    t.type("/show paid")
    t.key("Enter", wait=0)
    t.until("Dear")
    ok("the hint says how to stop the thread while it is working", t.until("Ctrl-C stop"), t.screen())
    t.key("C-c")
    ok("stopping a metered request warns that it may be billed", "1 request already sent may still be billed" in t.flat(), t.screen())
    t.key("C-c")
    ok("the cost of the stopped request is unknown", t.until("1 request at unknown cost"), t.screen())
    Model.hold.set()
    p.communicate()
    t.close()
    t = before
    os.remove(conf + "routes/paid.json")
    os.remove(conf + "roles/paid.json")

    # A copy, for a different approach.
    t.type("/fork")
    t.key("Enter", wait=0.5)
    ok("/fork offers a complete copy first and says that the original is unchanged", re.search("› *the whole thread", t.screen()) and "continues in a complete copy of five. The original is unchanged" in t.flat(), t.screen())
    t.key("Down", wait=0.3)
    ok("each later message is a point at which a copy can end", "ends before this message" in t.flat() and "still counts towards the spending threshold" in t.flat(), t.screen())
    t.key("Enter", wait=0)
    ok("the message is placed in the input line of the copy", t.until("Say something to|five-2") and t.until(re.escape(was[-1][:20])), t.screen())
    short = "five-2"
    ok("a copy that ends before a message doesn't contain it", f"% {was[-1]}" not in h.run("show", short)[1] and f"% {was[-2]}" in h.run("show", short)[1] and f"% {was[-1]}" in h.run("show", "five")[1], h.run("show", short)[1])
    t.key("C-u")
    h.run("rm", short)
    t.type("/show five")
    t.key("Enter", wait=0.4)
    t.type("/fork")
    t.key("Enter", wait=0.4)
    t.key("Enter", wait=0)
    ok("/fork opens the copy", t.until("Say something to five-2"), t.screen())
    ends = [[l for l in h.run("show", n)[1].splitlines() if l[:1] in "●%"] for n in ("five", "five-2")]
    ok("copied turns keep their durations", ends[0] == ends[1] and any("ms" in l for l in ends[0]), ends)
    Model.replies[:] = ["The other way."]
    t.type("Another way?")
    t.key("Enter", wait=0)
    ok("the copy has the history and continues independently", t.until("The other way.") and said() == was + ["Another way?"] and "Another way?" not in h.run("show", "five")[1], (was, said()))
    t.type("/show five")
    t.key("Enter", wait=0.4)

    # The conversation of five continues in a copy with more permissions.
    json.dump({"routes": ["mock"], "view": {"read": ["."], "write": ["."]}}, open(h.dir + "/.config/skein/roles/edit.json", "w"))
    t.type("/role ", wait=0.3)
    ok("/role in a thread shows its current role", t.until(r"(?m)^› look .* now$"), t.screen())
    t.type("edit", wait=0.3)
    ok("selecting another role offers a copy", "Enter continues in a copy of five with this role. five itself is unchanged" in t.flat(), t.screen())
    t.key("Enter", wait=0)
    ok("the copy opens with its new permissions", t.until("Say something to five-3") and "role edit · can change files here only" in t.history(), t.screen())
    Model.replies[:] = [{"command": "echo 1 > made"}, "Made."]
    t.type("Then do it")
    t.key("Enter", wait=0)
    ok("the copy can change files", t.until("Made\\.") and t.until("1 file changed, no command since"), t.screen())
    ok("skein show reports the change in access", re.search("reach +can change files here only", h.run("show", "five-3")[1]), h.run("show", "five-3")[1])
    os.remove(h.dir + "/.config/skein/roles/edit.json")
    t.type("/show five")
    t.key("Enter", wait=0.4)

    # A role without file access, for a single new thread.
    roles = h.dir + "/.config/skein/roles/"
    json.dump({"routes": ["mock"], "system_prompt": "Talk."}, open(roles + "talk.json", "w"))
    before = t
    t = Window(h, desk=False)
    t.type("/role ", wait=0.4)
    ok("/role shows the file access of each role", re.search(r"(?m)^› look +reads files .* now$\n +talk +no files +Talk", t.screen()), t.screen())
    t.key("Down", wait=0.3)
    t.key("Enter", wait=0.4)
    ok("the selected role is shown for the next new thread", "mock · on this computer · role talk · a new thread in" in t.flat(), t.screen())
    # Within a thread, `/new` starts a new one, and the status line then describes that one.
    t.type("/show five")
    t.key("Enter", wait=0.4)
    t.type("/new How are you?")
    ok("the selected role applies wherever a new thread is started", "role talk · a new thread in" in t.flat(), t.screen())
    # Meanwhile, the file has changed.
    json.dump({"routes": ["mock"], "system_prompt": "Talk.", "view": {"read": ["."]}}, open(roles + "talk.json", "w"))
    n = Model.asked
    t.key("Enter", wait=0.4)
    ok("a message is not sent if the settings changed unseen", "settings have changed" in t.flat() and "How are you?" in t.screen() and Model.asked == n, t.screen())
    json.dump({"routes": ["mock"], "system_prompt": "Talk."}, open(roles + "talk.json", "w"))
    t.key("Enter", wait=0.4)
    ok("a message is not sent after the settings changed back unseen", Model.asked == n, t.screen())
    t.key("C-u")
    Model.replies[:] = ["Just talk."]
    t.type("/new How are you?")
    t.key("Enter", wait=0)
    ok("the thread uses the selected role", t.until("Just talk.") and "role talk · no file access" in t.flat(), t.screen())
    ok("a role without file access gets no tools", "tools" not in Model.bodies[-1] and Model.bodies[-1]["messages"][0]["content"] == "Talk.", Model.bodies[-1])
    t.close()
    t = Window(h, desk=False)
    ok(
        "the landing screen uses the default role",
        t.until("Resume .* with Enter, or type to start") is not None
        and "mock · on this computer" in t.flat()
        and "role talk" not in t.flat(),
        t.screen(),
    )
    t.key("Left", wait=0.3)
    t.key("n", wait=0.3)
    ok("the following new thread uses the default role", t.until("mock · on this computer · a new thread in") is not None and "role talk" not in t.flat(), t.screen())
    t.close()
    os.remove(roles + "talk.json")
    t = before

    # A stopped thread whose last record is missing still shows how it ended.
    show = h.run("show", "-j", "five")[1].splitlines()
    alone = tempfile.mkdtemp(prefix="skein-cut-")
    cut = [l for l in show if json.loads(l)["event"] != "stopped"]
    ok("the response was interrupted once", len(cut) == len(show) - 1)
    open(alone + "/five", "w").write("\n".join(cut) + "\n")
    open(alone + "/list", "w").write(h.run("list", "-aj")[1])
    open(alone + "/skein", "w").write(f"#!/bin/sh\n[ $1 = list ] && exec cat {alone}/list\n[ $1 = model -o $1 = role ] && exit 1\nexec cat {alone}/five\n")
    os.chmod(alone + "/skein", 0o755)
    shutil.copy(BIN + "/skein-app", alone)
    before, t = t, Window(h, shell=True)
    t.type(f"{alone}/skein-app")
    t.key("Enter", wait=0.6)
    t.type("/show five")
    t.key("Enter", wait=0.4)
    ok("the application shows the interruption", "You stopped it while" in t.history(), t.history())
    t.close()
    # Text typed during startup, including Enter, is processed.
    t = Window(h, shell=True)
    t.type(f"sleep 1; {BIN}/skein-app")
    t.key("Enter", wait=0.2)
    t.type("/show five")
    t.key("Enter", wait=0)
    ok("Enter pressed before the interface was ready is processed", t.until("Say something to five"), t.screen())
    t.key("C-d", wait=0.4)
    t.type(f"clear; sleep 1; {BIN}/skein-app")
    t.key("Enter", wait=0.2)
    t.type("two\nlines\n")
    ok("pasted lines are treated as text", t.until(r"(?m)^% two\n  lines"), t.screen())
    t.key("C-c", wait=0.3)
    t.key("C-d", wait=0.4)
    t.close()
    t = before
    shutil.rmtree(alone)

    # Messages that are queued when the work is stopped.
    Model.hold.clear()
    Model.replies[:] = [("Long ", "story."), "Short, then."]
    t.type("Tell me all")
    t.key("Enter", wait=0)
    t.until("Long")
    t.type("Make it short")
    t.key("Enter", wait=0.4)
    t.key("C-c", wait=0.8)
    t.key("Enter", wait=0)
    ok("a queued message remains queued after a stop", t.until(r"(?m)^% Make it short +when you continue · /unsend"), t.screen())
    ok("skein show lists the queued message", "have not been read yet:\n  Make it short" in h.run("show", "five")[1], h.run("show", "five")[1])
    t.type("/retry")
    ok("/retry says that it includes the queued message", "which then reads your message" in t.flat(), t.screen())
    Model.hold.set()
    t.key("Enter", wait=0)
    ok("the queued message is answered after /retry", t.until("Short, then.") and said()[-2:] == ["Tell me all", "Make it short"] and "/unsend" not in t.screen(), t.screen())

    # Quitting during work, in every possible way.
    for i, how in enumerate(("Ctrl-D", "the window closes", "the application is killed")):
        Model.hold.clear()
        Model.replies[:] = [("Part ", f"and whole {i}.")]
        n = Model.asked
        t.type(f"Question {i}")
        t.key("Enter", wait=0)
        ok(f"({how}: the thread is working)", t.until("Part"), t.screen())
        if how == "Ctrl-D":
            t.key("C-d", wait=0.4)
            ok("quitting says that work continues", "1 continues without you" in t.screen() and "EXIT 0" in t.screen(), t.screen())
        elif how == "the application is killed":
            t.kill_application()
        t.close()
        time.sleep(0.3)
        ok(f"{how}: no follower process remains", not subprocess.run(["pgrep", "-f", "skein show -fj five"], capture_output=True).stdout)
        ok(f"{how}: work continues", row("five")["state"] == "working", row("five"))
        Model.hold.set()
        end = time.time() + 5
        while row("five")["state"] == "working" and time.time() < end:
            time.sleep(0.02)
        ok(f"{how}: the work finishes with a single request", row("five")["answer"] == f"Part and whole {i}." and Model.asked == n + 1, row("five"))
        # From a different directory: the thread and its references still use the original one.
        t = Window(h, folder="/usr", desk=False)
        t.type("/show five")
        t.key("Enter", wait=0.4)
        ok(f"{how}: the answer is shown after a restart", f"and whole {i}." in t.screen(), t.screen())
    Model.replies[:] = ["Of course `lib/a.rs:7`."]
    t.type("From elsewhere")
    t.key("Enter", wait=0)
    ok("a thread continued from another directory keeps its own directory", t.until("Of course") and h.work in json.dumps(Model.bodies[-1]["tools"]) and "/usr" not in json.dumps(Model.bodies[-1]["tools"]), t.screen())
    # References in an answer are linked once it is complete.
    t.until(r"(?s)Of course.*●")
    t.key("Right", "Enter", wait=0.3)
    ok("its references open files in its own directory", re.search(r"(?m)^› +7 .*step_7", t.screen()), t.screen())
    ok("a page shows the path to it instead of the usage of the thread", re.search(r"(?m)^  threads › five › .*a\.rs:7$", t.screen()) and "context" not in t.screen().split("\n")[-1], t.screen())
    t.close()
    # The path now leads to a different directory.
    os.makedirs(h.dir + "/swapped/lib")
    open(h.dir + "/swapped/lib/a.rs", "w").write("swapped\n" * 20)
    os.rename(h.work, h.work + ".was")
    os.symlink(h.dir + "/swapped", h.work)
    t = Window(h, folder="/usr", desk=False)
    t.type("/show five")
    t.key("Enter", wait=0.4)
    there = "Of course" in t.screen()
    t.key("Right", "Enter", wait=0.3)
    ok("no file is opened if the directory was replaced", there and "swapped" not in t.screen() and "step_7" not in t.screen(), t.screen())
    t.close()
    os.unlink(h.work)
    os.rename(h.work + ".was", h.work)

    # A message that cannot be sent is kept, and the reason is displayed.
    role = h.dir + "/.config/skein/roles/look.json"
    old = open(role).read()
    t = Window(h, desk=False)
    open(role, "w").write("{")
    n = Model.asked
    t.type("Precious words")
    t.key("Enter", wait=0.5)
    ok("a question that can't be started is kept, with the reason", re.search(r"(?m)^% Precious words", t.screen()) and 'role "look"' in t.flat() and "EXIT" not in t.screen() and Model.asked == n, t.screen())
    open(role, "w").write(old)
    # The thread is continued elsewhere while it is open but idle.
    t.key("C-u")
    t.type("/show five")
    t.key("Enter", wait=0.4)
    h.ask("five", "Meanwhile", replies=["Elsewhere."], word="reply")
    n = Model.asked
    t.type("Not knowing that")
    t.key("Enter", wait=0.6)
    ok("a message is not sent if the thread changed since it was displayed", "since it was displayed" in t.flat() and re.search(r"(?m)^% Not knowing that", t.screen()) and "Elsewhere." in t.screen() and Model.asked == n, t.screen())
    Model.replies[:] = ["Now yes."]
    t.key("Enter", wait=0.2)
    t.key("Enter", wait=0)
    ok("the message can be sent after the change was displayed", t.until("Now yes.") and Model.asked == n + 1, t.screen())
    t.close()

    # Background/restore and reading position persist across full restarts.
    t = Window(h, desk=False)
    t.type("/show five")
    t.key("Enter", wait=0.4)
    t.type("Saved draft text", wait=0.1)
    t.key("C-x", wait=0.3)
    ok("Ctrl-X backgrounds the real thread", "Backgrounded five" in t.screen() or "Ctrl-X restore five" in t.screen(), t.screen())
    t.key("C-d", wait=0.4)
    t.close()
    t = Window(h, desk=False)
    ok("after restart, backgrounded thread is shown in the restore hint", t.until("Ctrl-X restore five"), t.screen())
    t.key("C-x", wait=0.4)
    ok("after restart, Ctrl-X restores the thread and its saved draft", t.until("Saved draft text") and "five" in t.history(), t.screen())
    t.key("C-u", wait=0.1)
    t.close()

    # Persistent interactive clarification works end-to-end in the real application.
    h.run("role", "-s", "clarify=on", "look")
    Model.replies[:] = [
        {
            "title": "Which output format?",
            "facts": [{"label": "File", "value": "summary"}],
            "choices": [
                {"label": "Markdown", "description": "Use tables"},
                {"label": "Plain", "description": "Plain text"},
            ],
        },
        "Chosen Markdown format.",
    ]
    t = Window(h, desk=False)
    t.type("/new Clarify test")
    t.key("Enter", wait=0)
    ok("interactive clarification displays the question in the application", t.until("Which output format\\?") and t.until("Markdown"), t.screen())
    t.type("1", wait=0.3)
    t.key("Enter", wait=0)
    ok("answering a clarification resumes and completes the turn", t.until("Chosen Markdown format\\."), t.screen())
    t.close()
    h.run("role", "-s", "clarify=off", "look")

    if sys.platform == "darwin":
        # A provider that does not respond for a while.
        Model.hold.clear()
        Model.replies[:] = [("Quiet ", "now.")]
        t = Window(h, desk=False, env="SKEIN_GOOSE=0")
        t.type("Are you there?")
        t.key("Enter", wait=0)
        t.until("Quiet")
        time.sleep(1)
        # Only its own processes: the user may be running the same build in a different window.
        app = measure.pid_in(t)
        pids = [app] + [int(p) for p in subprocess.run(["pgrep", "-P", str(app), "-f", "skein show -fj"], capture_output=True, text=True).stdout.split()]
        a = [measure.usage(p) for p in pids]
        time.sleep(8)
        b = [measure.usage(p) for p in pids]
        woke = [y[1] - x[1] for x, y in zip(a, b)]
        ok(f"following an idle thread uses no CPU time: {woke} wakeups in 8 s", len(pids) == 2 and sum(woke) <= 1, (pids, a, b))
        Model.hold.set()
        ok("a follower notices new work immediately", t.until("Quiet now."), t.screen())
        t.close()


def records(url):
    """Usage records of deleted threads are deleted only after confirmation."""
    h = Home(url)
    name, *_ = h.ask("Where is five?", replies=["Here."])
    h.run("rm", name)
    kept = lambda: json.loads(h.run("stats", "-j")[1])["periods"][-1]["usage"]["requests"]
    ok("the usage of a deleted thread is kept", kept() == 1)
    t = Window(h, shell=True)
    for answer, left in (("n", 1), ("y", 0)):
        t.type(f"clear; {SKEIN} stats --delete-records")
        t.key("Enter", wait=0.5)
        ok("skein states which records will be deleted", "usage records of all deleted threads?" in t.flat(), t.screen())
        t.type(answer)
        t.key("Enter", wait=0.5)
        ok(f"answering {answer} leaves {left} records", kept() == left, t.screen())
    t.close()
    shutil.rmtree(h.dir)


def batching(url):
    """Several settings of a role are edited inline and saved with one confirmation."""
    h = Home(url)
    conf = h.dir + "/.config/skein/"
    json.dump({"base_url": url, "model": "neon", "billing": "local", "stream": True}, open(conf + "routes/neon.json", "w"))
    json.dump({"routes": ["mock", "neon"], "system_prompt": "Be brief.", "view": {"read": ["."]}}, open(conf + "roles/look.json", "w"))
    n = Model.asked
    t = Window(h, 120, 32, desk=False)
    t.until("What shall we do")
    t.type("/role review", wait=0.5)
    t.key("Right", wait=0.8)
    ok(
        "the role page shows inheritance, prompt source and scope",
        "Role review · inherits look (built-in prompt) · applies to new threads" in t.flat(),
        t.screen(),
    )
    ok("Lead model is selected", role_setting(t, "Lead model"))
    t.key("Enter", wait=0.3)
    ok("the Lead model choices are shown inline", role_choice(t, "neon"), t.screen())
    t.key("Enter", wait=0.3)
    ok("the lead model is queued", "Pending: Lead model → neon" in t.flat(), t.screen())
    ok("Worker models is selected", role_setting(t, "Worker models"))
    t.key("Enter", wait=0.3)
    ok("Worker models choices are shown inline", role_choice(t, "mock"), t.screen())
    t.key(" ", wait=0.2)
    ok("another worker model is selected", role_choice(t, "neon"), t.screen())
    t.key(" ", wait=0.2)
    t.size(80, 24)
    s = t.screen()
    ok(
        "80x24: the edited setting is shown at full width without a popup",
        "Worker models" in s
        and "[x] mock" in s
        and "[x] neon" in s
        and "← / Esc done" in s
        and "│" not in s
        and "Enter turns it on or off" not in t.flat()
        and "Pending: Lead model → neon, Worker models → mock, neon" in t.flat(),
        s,
    )
    for w, high in ((120, 32), (160, 40)):
        t.size(w, high)
        s = t.screen()
        ok(
            f"{w}x{high}: the left settings and the inline editor stay visible side by side",
            "Role review" in s
            and "│" in s
            and "Worker models" in s
            and re.search(r"(?m)│.*\[x\] mock", s)
            and re.search(r"(?m)│.*› \[x\] neon", s)
            and "Pending: Lead model → neon" in t.flat()
            and "Enter turns it on or off" not in t.flat(),
            s,
        )
    t.key("Left", wait=0.3)
    ok("Web pages is selected", role_setting(t, "Web pages"))
    t.key("Enter", wait=0.3)
    ok("the Web pages choices are shown inline", role_choice(t, "on"), t.screen())
    t.key("Enter", wait=0.3)
    ok(
        "all pending changes are summarized in one line",
        "Pending: Lead model → neon, Worker models → mock, neon, Web pages → on" in t.flat(),
        t.screen(),
    )
    t.key("s")
    t.key("Enter", wait=0.4)
    s = t.screen()
    flat = t.flat()
    ok(
        "one unified confirmation lists every added permission and the built-in notice",
        flat.count("This gives role review additional permissions:") == 1
        and "subagents can read public pages, without access to your files" in flat
        and "Saving settings writes ~/.config/skein/roles/review.json. Skein keeps updating the built-in prompt until you edit the prompt itself." in flat
        and "Enter saves all changes · Esc goes back" in flat
        and not os.path.exists(conf + "roles/review.json"),
        s,
    )
    time.sleep(0.6)
    t.key("Enter", wait=0.8)
    ok(
        "one Enter saves the complete batch",
        "Saved in role review" in t.flat()
        and "keeps updating the built-in prompt" in t.flat()
        and os.path.exists(conf + "roles/review.json"),
        t.screen(),
    )
    page = json.loads(h.run("role", "-j", "review")[1])
    settings = {row["key"]: row["is"] for row in page["settings"]}
    ok(
        "the saved role has the lead model, worker models and web access",
        settings["default"] == "neon"
        and "mock" in settings["subagents"]
        and "neon" in settings["subagents"]
        and settings["web"].startswith("on"),
        settings,
    )
    ok("saving several settings sends no model request", Model.asked == n)
    # An external change while the confirmation is visible is reloaded and not overwritten.
    ok("Local files is selected", role_setting(t, "Local files"))
    t.key("Enter", wait=0.3)
    ok("Local files opens inline", role_choice(t, "change"), t.screen())
    t.key("Enter", wait=0.3)
    t.key("s", wait=0.4)
    ok("the confirmation is shown for the file change", "This gives role review additional permissions:" in t.flat(), t.screen())
    h.run("role", "-s", "requests=11", "review")
    time.sleep(0.6)
    t.key("Enter", wait=0.6)
    ok(
        "a role changed elsewhere during confirmation is reloaded instead of saved",
        "was changed elsewhere and has been reloaded" in t.flat()
        and "Pending:" not in t.flat()
        and "commands can change this directory" not in h.run("role", "review")[1],
        t.screen(),
    )
    ok("the external change is shown", "11 requests" in t.screen(), t.screen())
    t.close()
    shutil.rmtree(h.dir)


def preferred_tui(url):
    """The Lead model setting overrides an inherited preferred_model from the role editor."""
    h = Home(url)
    conf = h.dir + "/.config/skein/"
    json.dump({"base_url": url, "model": "neon", "billing": "local", "stream": True}, open(conf + "routes/neon.json", "w"))
    json.dump({"routes": ["mock", "neon"], "preferred_model": "mock", "system_prompt": "Be brief.", "view": {"read": ["."]}}, open(conf + "roles/look.json", "w"))
    json.dump({"like": "look"}, open(conf + "roles/mine.json", "w"))
    t = Window(h, 120, 32, desk=False)
    t.until("What shall we do")
    t.type("/role mine", wait=0.5)
    t.key("Right", wait=0.8)
    ok("the role page shows the inherited preferred model as the lead model", re.search(r"Lead model\s+mock", t.screen()), t.screen())
    ok("Lead model is selected", role_setting(t, "Lead model"))
    t.key("Enter", wait=0.3)
    ok("Lead model choices include neon", role_choice(t, "neon"), t.screen())
    t.key("Enter", wait=0.3)
    ok("the new lead model is queued", "Pending: Lead model → neon" in t.flat(), t.screen())
    t.key("s", wait=0.6)
    ok("saving the lead model needs no permission confirmation", "Saved in role mine." in t.flat() and "additional permissions" not in t.flat(), t.screen())
    page = json.loads(h.run("role", "-j", "mine")[1])
    settings = {row["key"]: row["is"] for row in page["settings"]}
    data = json.load(open(conf + "roles/mine.json"))
    ok(
        "the lead model overrides preferred_model",
        settings["default"] == "neon" and data.get("preferred_model") == "neon" and data.get("routes", [None])[0] == "neon",
        (settings, data),
    )
    t.close()
    shutil.rmtree(h.dir)


def phase3(url):
    """Readiness badges, the web-without-search hint, and guided Parallel setup from /role."""
    h = Home(url)
    conf = h.dir + "/.config/skein/"
    key = conf + "remote.key"
    open(key, "w").write("sk-remote-test-key\n")
    os.chmod(key, 0o600)
    price = {"input_usd": "0.10", "output_usd": "0.20", "checked_on": "2026-12-26"}
    json.dump({"base_url": "https://api.example.com/v1", "model": "swift-2", "billing": "metered", "stream": True, "credential_file": key, "price": price}, open(conf + "routes/remote.json", "w"))
    json.dump({"base_url": "https://api.example.com/v1", "model": "swift-2", "billing": "metered", "stream": True, "credential_file": conf + "gone.key", "price": price}, open(conf + "routes/broken.json", "w"))
    open(conf + "chatgpt.json", "w").write("{}")
    os.chmod(conf + "chatgpt.json", 0o600)
    json.dump({"base_url": "https://api.openai.com/v1", "model": "gpt-5", "billing": "subscription", "stream": True, "credential_file": conf + "chatgpt.json", "credits_blocked_on": "2026-12-24"}, open(conf + "routes/plan.json", "w"))
    routes = ["mock", "remote", "broken", "plan"]
    json.dump({"routes": routes, "web": True, "system_prompt": "Be brief.", "view": {"read": ["."]}}, open(conf + "roles/look.json", "w"))

    doc = json.loads(h.run("model", "-j")[1])
    by_name = {r["name"]: r for r in doc["routes"]}

    def badge(route):
        state = route.get("readiness")
        note = route.get("readiness_note")
        if state == "ready":
            return "ready"
        if state == "unverifiable_offline":
            return "ready (offline unchecked)"
        if state == "not_ready":
            return "not ready" + (": " + note if note else "")
        return None

    def compact(text):
        return "".join(text.split())

    def state_badge(route):
        state = route.get("readiness")
        if state == "ready":
            return "ready"
        if state == "unverifiable_offline":
            return "ready (offline unchecked)"
        if state == "not_ready":
            return "not ready:"
        return None

    states = {by_name[name].get("readiness") for name in routes}
    ok("skein model -j reports ready, not-ready and offline-unverifiable routes", {"ready", "not_ready", "unverifiable_offline"} <= states, by_name)

    thread, code, out, err = h.ask("-n", "webby", "Hello", replies=["Hi."])
    ok("the phase3 test thread starts", code == 0 and thread, (code, out, err))

    hint = "Web pages are enabled (can open URLs you share), but web search is off"
    t = Window(h, 140, 50, desk=False)
    t.until("What shall we do")
    t.type("Tell me about geese", wait=0.3)
    ok("a web role without search shows the dim hint for a URL-less prompt", hint in t.flat(), t.screen())
    t.type(" https://example.com", wait=0.3)
    ok("the dim hint disappears when the prompt contains a URL", hint not in t.flat(), t.screen())
    t.key("C-u", wait=0.2)

    t.type("/model ", wait=0.4)
    listing = t.flat()
    for name in routes:
        expected = badge(by_name[name])
        if expected and by_name[name].get("readiness") != "not_ready":
            ok(f"/model shows the readiness badge of {name}", compact(expected) in compact(listing), t.screen())
    t.type("broken", wait=0.3)
    ok("/model shows not ready with its reason when the broken route is selected", compact(badge(by_name["broken"])) in compact(t.flat()), t.screen())
    t.key("Escape", wait=0.2)

    t.type("/role look", wait=0.5)
    t.key("Right", wait=0.8)
    ok("Allowed models is selected on the role page", role_setting(t, "Allowed models"))
    t.key("Enter", wait=0.4)
    choices = t.screen()
    for name in routes:
        expected = state_badge(by_name[name])
        if expected:
            ok(f"/role shows the readiness badge of {name}", re.search(rf"\[x\] {re.escape(name)}  {re.escape(expected)}", choices), t.screen())
    t.key("Left", wait=0.3)

    ok("Web search is selected on the role page", role_setting(t, "Web search"))
    t.key("Enter", wait=0.3)
    search_config = conf + "search/parallel.json"
    ok("guided setup offers the EU endpoint by default", t.until(r"Endpoint \[1\]:"), t.screen())
    t.key("Enter", wait=0.3)
    ok("guided setup asks for the search mode", t.until(r"Mode \[1\]:"), t.screen())
    t.key("Enter", wait=0.3)
    ok("guided setup asks for the price with the mode default", t.until(r"Price per search in USD \[0\.001\]:"), t.screen())
    t.key("Enter", wait=0.3)
    ok("guided setup asks for the Parallel API key without echo", t.until("Parallel API key:"), t.screen())
    key = "sk-parallel-test-key-0123456789"
    t.type(key, wait=0.2)
    t.key("Enter", wait=0.3)
    ok("guided setup offers an optional test query", t.until(r"Run one test query now\? \[y/N\]:"), t.screen())
    t.type("n", wait=0.2)
    t.key("Enter", wait=0.3)
    ok("the role page reloads the Web search choices after setup", t.until("Web search configured. Select a service and press s to save.", 10) and "parallel" in t.screen(), t.screen())
    ok("pressing Enter on Web search runs skein login parallel", os.path.exists(search_config), (t.screen(), os.listdir(conf)))
    saved = json.load(open(search_config)) if os.path.exists(search_config) else {}
    credential = saved.get("credential_file", "")
    ok("guided setup stores the Parallel key in a 0600 parallel.key file", credential.endswith("parallel.key") and os.path.exists(credential) and os.stat(credential).st_mode & 0o777 == 0o600, (saved, credential))
    t.close()

    t = Window(h, 100, 34, desk=False)
    t.type("/show webby", wait=0.4)
    t.key("Enter", wait=0.6)
    t.until("Hi\\.")
    t.type("Another question", wait=0.3)
    ok("a conversation in a web role without search shows the dim hint", hint in t.flat(), t.screen())
    t.type(" www.example.org", wait=0.3)
    ok("the conversation dim hint disappears when a URL is typed", hint not in t.flat(), t.screen())
    t.close()
    shutil.rmtree(h.dir)


def research_home(url):
    """In the home directory, research with web access runs web-only with an explicit notice."""
    h = Home(url)
    conf = h.dir + "/.config/skein/"
    code, _, err = h.run("role", "-s", "web=on", "research")
    ok("web access can be enabled for research", code == 0, err)
    h.work = h.dir
    Model.replies[:] = ["I can only read public pages here."]
    n = Model.asked
    t = Window(h, 120, 32, desk=False)
    t.until("What shall we do")
    t.type("/role research", wait=0.4)
    t.key("Enter", wait=0.4)
    t.type("Look something up")
    t.key("Enter", wait=0.5)
    ok("a research thread in the home directory answers in web-only mode", t.until("I can only read public pages here\\.") and Model.asked == n + 1, t.screen())
    notice = "home directory excluded; running without local file access (web subagents only)"
    ok("the conversation header shows the web-only notice", notice in t.history(), t.history()[-3000:])
    ok("the status line shows the web-only notice and no file access", notice in t.flat() and "no file access" in t.history(), (t.screen(), t.history()[-1200:]))
    body = Model.bodies[-1]
    tools = [x["function"]["name"] for x in body.get("tools", [])]
    ok("the web-only role has no file tools", "exec" not in tools and "read" not in tools and h.dir not in json.dumps(body), (tools, body))
    t.close()
    code, _, err = h.run("role", "-s", "web=off", "research")
    ok("web access can be disabled for research", code == 0, err)
    Model.replies[:] = ["This must not be sent."]
    n = Model.asked
    code, out, err = h.run("ask", "-r", "research", "-n", "noweb", "Try it")
    ok(
        "research without web access fails cleanly in the home directory",
        code != 0 and "cannot expose home directory" in err and "research" in err and Model.asked == n,
        (code, out, err),
    )
    shutil.rmtree(h.dir)


def extending(url):
    """The editor's added permissions must be confirmed, also when the editor is opened inside the
    application."""
    h = Home(url)
    file = h.dir + "/.config/skein/roles/look.json"
    before = open(file).read()
    more = h.dir + "/more"
    open(more, "w").write("#!/bin/sh\n# The rejected edit is opened again.\ngrep -q write \"$1\" && exit\nsed -i.old 's/\"read\"/\"write\": [\".\"], \"read\"/' \"$1\"; rm \"$1.old\"\n")
    os.chmod(more, 0o755)
    t = Window(h, 100, 40, env=f"EDITOR={more}", desk=False)
    for answer, kept in (("n", False), ("y", True)):
        t.type("/role look", wait=0.4)
        t.key("Right", wait=0.4)
        for _ in range(40):
            if re.search("› *Edit JSON", t.screen()):
                break
            t.key("Down", wait=0.05)
        t.key("Enter", wait=0.3)
        ok("additional permissions are listed and have to be confirmed", t.until(r"(?s)commands can change this directory.*Apply them\?"), t.screen())
        t.type(answer)
        t.key("Enter", wait=0.6)
        ok(f"answering {answer} {'keeps' if kept else 'discards'} the change", (open(file).read() != before) == kept, t.screen())
        ok("the application shows the result", "can change this directory" in t.flat() if kept else "was not changed" in t.flat(), t.screen())
        t.key("Escape", wait=0.3)
    t.close()
    shutil.rmtree(h.dir)


def refreshing(url):
    """The model menu requests the models of a subscription, and adds a new one only after
    confirmation."""
    h = Home(url)
    conf = h.dir + "/.config/skein/"
    os.makedirs(h.dir + "/.claude")
    # If the test opens the wrong entry, the request must not reach OpenRouter.
    json.dump({"base_url": url, "model": "other", "billing": "metered", "credential_file": conf + "openrouter.key", "provider_only": ["acme"]}, open(conf + "routes/other.json", "w"))
    open(conf + "openrouter.key", "w").write("sk-planted")
    offered = {"value": "next", "resolvedModel": "claude-next-7", "description": "For the next test.", "supportedEffortLevels": ["low", "high"]}
    script = {"account": {"subscriptionType": "Claude Max", "apiProvider": "firstParty"}, "models": [offered], "steps": []}
    json.dump(script, open(h.dir + "/.claude/script", "w"))
    program = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../target/debug/examples/claude")
    json.dump({"base_url": "https://api.anthropic.com", "model": "claude-mock", "billing": "subscription", "claude_code": os.path.realpath(program), "credits_blocked_on": "2026-12-24", "efforts": ["low"], "timeout_seconds": 20}, open(conf + "routes/claude.json", "w"))
    files = lambda: {f: open(f).read() for d in ("routes", "roles") for f in sorted(os.path.join(conf, d, n) for n in os.listdir(conf + d))}
    before = files()
    t = Window(h, 100, 40, desk=False)
    t.type("/model claude", wait=0.4)
    ok("the menu lists built-in models with their source", "sonnet" in t.screen() and "claude-next-7" not in t.screen(), t.screen())
    t.key("C-u")
    t.type("refresh", wait=0.3)
    ok("the entry says what is requested", "No message is sent to a model" in t.flat(), t.screen())
    t.key("Enter", wait=0.3)
    ok("the result is reported in the open menu", t.until("are up to date") and "Model for" in t.flat(), t.screen())
    t.key("C-u")
    t.type("next", wait=0.4)
    ok("the menu shows the new model with its description and source", "claude-next-7" in t.screen() and re.search(r"For the next test · from your account, 20\d\d-", t.flat()), t.screen())
    ok("refreshing changes no route or role", files() == before)
    json.dump({**script, "models": []}, open(h.dir + "/.claude/script", "w"))
    t.key("C-u")
    t.type("refresh", wait=0.3)
    t.key("Enter", wait=0.3)
    ok("a failed refresh is reported", t.until("returned no models"), t.screen())
    t.key("C-u")
    t.type("next", wait=0.4)
    ok("a failed refresh keeps the previous list", "claude-next-7" in t.screen(), t.screen())
    t.key("Enter", wait=0.8)
    ok("a new model has to be confirmed", "Allow it?" in t.flat() and files() == before, t.screen())
    t.key("Enter", wait=1)
    ok("after confirmation, the model is added to the role", "claude-next-7" in json.load(open(conf + "roles/look.json"))["routes"], t.screen())
    t.close()
    shutil.rmtree(h.dir)


def phase4(url):
    """Delegation styles, sibling subagent cycling, and interactive local stdio MCP management."""
    h = Home(url)
    conf = h.dir + "/.config/skein/"
    Model.to = {}
    Model.hold.set()
    thread, code, out, err = h.ask("-n", "delegate-thread", "Hello.", replies=["Ready."])
    ok("the phase4 thread starts", code == 0 and thread, (code, out, err))
    t = Window(h, 110, 36, desk=False)
    t.type("/show delegate-thread", wait=0.4)
    t.key("Enter", wait=0.5)
    t.until("Ready\\.")
    t.type("/delegate ", wait=0.4)
    s = t.screen()
    ok(
        "/delegate lists all styles and marks the current one",
        all(style in s for style in ("manual", "selective", "balanced", "aggressive"))
        and "Delegation style for delegate-thread" in s
        and re.search(r"(?m)^› +\w+ .*now$", s),
        s,
    )
    t.type("balanced", wait=0.3)
    t.key("Enter", wait=0.6)
    doc = json.loads(h.run("delegate", "-j", "delegate-thread")[1])
    ok(
        "choosing balanced pins the thread's delegation style",
        doc.get("current") == "balanced"
        and doc.get("pinned") is True
        and "Delegation style balanced is set." in t.flat(),
        (doc, t.screen()),
    )
    t.type("/delegate ", wait=0.4)
    ok(
        "a pinned thread offers the default reset entry",
        re.search(r"(?m)^ +default +use the default", t.screen()) is not None,
        t.screen(),
    )
    t.type("default", wait=0.3)
    t.key("Enter", wait=0.6)
    doc = json.loads(h.run("delegate", "-j", "delegate-thread")[1])
    ok(
        "choosing default resets the delegation style",
        doc.get("pinned") is False and doc.get("current") == doc.get("default"),
        (doc, t.screen()),
    )
    t.close()

    t = Window(h, 100, 30, desk=False)
    t.until("What shall we do")
    t.type("/delegate balanced", wait=0.4)
    t.key("Enter", wait=0.5)
    ok(
        "a new thread can be prepared with a delegation style",
        "Delegation style balanced is set." in t.flat(),
        t.screen(),
    )
    draft = h.state + "/drafts/new.delegation"
    ok(
        "the delegation choice for the next new thread is stored",
        os.path.exists(draft) and open(draft).read() == "balanced",
        os.path.exists(draft) and open(draft).read(),
    )
    Model.replies[:] = ["Delegated."]
    t.type("Use balanced delegation", wait=0.3)
    t.key("Enter", wait=0.5)
    ok("the new thread starts with the chosen delegation style", t.until("Delegated\\."), t.screen())
    ok(
        "the delegation choice applies to one new thread only",
        not os.path.exists(draft),
        os.path.exists(draft) and open(draft).read(),
    )
    t.close()

    t = Window(h, 110, 44, desk=False)
    t.until("What shall we do")
    t.type("/role review", wait=0.4)
    t.key("Right", wait=0.8)
    ok("the role page shows the Delegation style setting", role_setting(t, "Delegation style"), t.screen())
    ok("the role page shows the Specialist roles setting", role_setting(t, "Specialist roles"), t.screen())
    t.key("Enter", wait=0.4)
    ok("Specialist roles offers the explore specialist", role_choice(t, "explore"), t.screen())
    t.key("Left", wait=0.3)
    t.close()

    # Sibling cycling on a real multi-subagent thread.
    Model.to = {
        "Count one.": ["One done."],
        "Count two.": ["Two done."],
        "Count three.": ["Three done."],
    }
    sent = [
        {"name": "alpha", "task": "Count one."},
        {"name": "beta", "task": "Count two."},
        {"name": "gamma", "task": "Count three."},
    ]
    name, code, out, err = h.ask(
        "-n", "siblings-thread", "Start three tasks.", replies=[{"subagents": sent}, "All counted."]
    )
    ok("the multi-subagent thread starts", code == 0 and name, (code, out, err))
    t = Window(h, 100, 40, desk=False)
    t.type("/show siblings-thread", wait=0.4)
    t.key("Enter", wait=0.5)
    t.until("All counted\\.")
    t.type("/subagents siblings-thread", wait=0.4)
    t.key("Enter", wait=0.5)
    ok(
        "/subagents lists the real subagents",
        t.until("The subagents of siblings-thread") is not None
        and all(n in t.screen() for n in ("alpha", "beta", "gamma")),
        t.screen(),
    )
    t.key("Enter", wait=0.5)
    ok("the first real subagent opens before cycling", t.until("alpha › turn") is not None, t.screen())
    t.type("]", wait=0.3)
    ok(
        "] cycles to the next real sibling subagent",
        "Subagent 2 of 3: beta" in t.screen() and "beta › turn" in t.screen(),
        t.screen(),
    )
    t.type("]", wait=0.3)
    ok(
        "] cycles to the third real sibling subagent",
        "Subagent 3 of 3: gamma" in t.screen() and "gamma › turn" in t.screen(),
        t.screen(),
    )
    t.type("]", wait=0.3)
    ok(
        "] wraps to the first real sibling subagent",
        "Subagent 1 of 3: alpha" in t.screen() and "alpha › turn" in t.screen(),
        t.screen(),
    )
    t.type("[", wait=0.3)
    ok(
        "[ wraps to the previous real sibling subagent",
        "Subagent 3 of 3: gamma" in t.screen() and "gamma › turn" in t.screen(),
        t.screen(),
    )
    t.key("Left", wait=0.4)
    ok(
        "← returns straight to /subagents without stacked sibling frames",
        "The subagents of siblings-thread" in t.screen(),
        t.screen(),
    )
    t.key("Left", wait=0.4)
    ok("← again returns to the lead thread", "Say something to siblings-thread" in t.screen(), t.screen())
    t.close()
    Model.to = {}

    # Interactive local stdio MCP management.
    script_path = h.dir + "/mock-mcp.py"
    open(script_path, "w").write(
        "#!/usr/bin/env python3\n"
        "import json, sys\n"
        "for line in sys.stdin:\n"
        "    try:\n"
        "        msg = json.loads(line)\n"
        "    except Exception:\n"
        "        continue\n"
        "    if 'id' not in msg:\n"
        "        continue\n"
        "    method = msg.get('method')\n"
        "    if method == 'initialize':\n"
        "        result = {'protocolVersion': '2024-11-05', 'capabilities': {'tools': {}}, 'serverInfo': {'name': 'mock-mcp', 'version': '1'}}\n"
        "    elif method == 'tools/list':\n"
        "        result = {'tools': [\n"
        "            {'name': 'search_docs', 'description': 'Search the local documentation index.', 'inputSchema': {'type': 'object', 'properties': {'query': {'type': 'string'}}}},\n"
        "            {'name': 'summarize', 'description': 'Summarize one fetched local document.', 'inputSchema': {'type': 'object', 'properties': {'id': {'type': 'string'}}}},\n"
        "        ]}\n"
        "    else:\n"
        "        result = {}\n"
        "    print(json.dumps({'jsonrpc': '2.0', 'id': msg['id'], 'result': result}), flush=True)\n"
    )
    os.chmod(script_path, 0o755)
    code, out, err = h.run(
        "mcp", "add", "--about", "Mock local stdio server", "--timeout", "10", "mock", script_path
    )
    ok(
        "a local stdio MCP server can be configured in the shell",
        code == 0 and os.path.exists(conf + "mcp/mock.json"),
        (code, out, err),
    )
    t = Window(h, 80, 24, desk=False)
    t.until("What shall we do")
    t.type("/mcp", wait=0.5)
    t.key("Enter", wait=0.6)
    ok(
        "/mcp opens the interactive local stdio management page",
        t.until("MCP servers") is not None
        and "local stdio only" in t.flat()
        and "zero-network Seatbelt sandbox" in t.flat(),
        t.screen(),
    )
    ok(
        "the configured MCP server is listed as unapproved and unattached",
        all(word in t.screen() for word in ("mock", "unapproved", "not attached")),
        t.screen(),
    )
    ok(
        "the MCP page toolbar shows approve, discover, revoke, back and help",
        all(
            word in t.flat()
            for word in ("a approve", "d discover", "r revoke", "← back", "? help")
        ),
        t.screen(),
    )
    for w, high in ((80, 24), (120, 32), (160, 40)):
        t.size(w, high)
        s = t.screen()
        ok(
            f"{w}x{high}: the MCP page shows the configured local server",
            all(word in s for word in ("MCP servers", "mock", "unapproved")),
            s,
        )
    t.key("d", wait=0.3)
    ok(
        "discovering tools before approval is refused",
        "Approve mock first (press a) before discovering tools." in t.flat(),
        t.screen(),
    )
    t.key("a", wait=0.3)
    flat = t.flat()
    unwrapped = t.unwrapped()
    ok(
        "a shows the approval confirmation with exact command, env and sandbox bounds",
        "Approve local stdio MCP server mock?" in flat
        and "Runs inside zero-network Seatbelt sandbox with no Skein credentials." in flat
        and "Enter approves · Esc cancels" in flat
        and script_path in unwrapped
        and "env_allow: (none)" in flat
        and "max_output:" in flat,
        t.screen(),
    )
    ok(
        "the MCP server is not approved before confirmation",
        json.load(open(conf + "mcp/mock.json"))["approved"] is False,
        t.screen(),
    )
    time.sleep(0.65)
    t.key("Enter", wait=0.8)
    ok(
        "Enter confirms approval and reports it",
        t.until("Approved MCP server mock\\.") is not None and "approved" in t.screen(),
        t.screen(),
    )
    ok(
        "the approval is stored in the user-owned MCP configuration",
        json.load(open(conf + "mcp/mock.json"))["approved"] is True,
        t.screen(),
    )
    t.key("d", wait=0.8)
    ok(
        "d discovers tools and reports their count",
        t.until("Discovered 2 tools from mock\\.", 10) is not None
        and "search_docs" in t.screen(),
        t.screen(),
    )
    for w, high in ((80, 24), (120, 32), (160, 40)):
        t.size(w, high)
        s = t.screen()
        ok(
            f"{w}x{high}: discovered MCP tools appear on the page",
            all(word in s for word in ("search_docs", "summarize")),
            s,
        )
    t.key("r", wait=0.8)
    ok(
        "r revokes approval and reports it",
        t.until("Revoked MCP server mock\\.") is not None and "unapproved" in t.screen(),
        t.screen(),
    )
    ok(
        "the revocation is stored in the user-owned MCP configuration",
        json.load(open(conf + "mcp/mock.json"))["approved"] is False,
        t.screen(),
    )
    t.close()
    shutil.rmtree(h.dir)


# DESIGN.md PERM-09 PERM-10 WORK-03
def daily_driver(url):
    """The daily driver: model selection, role transitions, Desk organization, background switching
    and multiline input with @file completion."""
    h = Home(url)
    conf = h.dir + "/.config/skein/"
    Model.to = {}
    Model.hold.set()
    Model.replies[:] = []
    # A local model with a context size, and a metered model whose credential is missing, so that
    # /model must show its context, readiness and price although it cannot be used.
    json.dump({"base_url": url, "model": "mock", "billing": "local", "stream": True,
               "efforts": ["low", "high"], "context_tokens": 128000},
              open(conf + "routes/fast.json", "w"))
    json.dump({"base_url": url, "model": "paid-mock", "billing": "metered", "stream": True,
               "credential_file": "/nonexistent", "context_tokens": 200000,
               "price": {"input_usd": "3", "output_usd": "15", "checked_on": "2026-12-01"}},
              open(conf + "routes/paid-unready.json", "w"))
    json.dump({"routes": ["mock", "fast"], "system_prompt": "Be brief.", "view": {"read": ["."]}},
              open(conf + "roles/look.json", "w"))
    json.dump({"routes": ["mock"], "system_prompt": "Make the change.",
               "view": {"read": ["."], "write": ["."]}}, open(conf + "roles/edit.json", "w"))

    def listed():
        return {x["name"] for x in json.loads(h.run("list", "-aj")[1])["threads"]}

    # 1. Selecting a model: Alt-M, an unready route's price, the role default, and a kept draft.
    t = Window(h, desk=False)
    t.until("What shall we do")
    t.type("Keep this draft")
    t.key("M-m", wait=0.6)
    ok("Alt-M opens /model on the Start screen", "Model for the next new thread" in t.flat(), t.screen())
    s = t.screen()
    ok("the model menu shows a local model's context size", re.search(r"fast +mock · 128k", s), s)
    ok("the model menu shows an unready model's context, badge and price",
       re.search(r"paid-unready +paid-mock · 200k · not ready", s) and "$3 in, $15 out" in s, s)
    t.key("Down", wait=0.2)
    t.key("C-s", wait=0.5)
    ok("Ctrl-S makes an allowed model the default of the role",
       "Set fast as the default model for role look." in t.flat()
       and json.load(open(conf + "roles/look.json"))["routes"][0] == "fast", t.screen())
    t.type("paid-unready", wait=0.3)
    ok("the highlighted entry is the unready model", re.search(r"(?m)^› +paid-unready", t.screen()), t.screen())
    t.key("C-s", wait=0.4)
    ok("Ctrl-S refuses to bypass consent for a model the role doesn't allow",
       "Allow paid-unready for role look with Enter first" in t.flat() or "paid-unready is not usable yet" in t.flat(), t.screen())
    # Ctrl-S also refuses to make an allowed metered route the default without confirmation.
    json.dump(
        {"base_url": url, "model": "paid-mock", "billing": "metered", "stream": True, "provider_only": ["acme"],
         "price": {"input_usd": "3", "output_usd": "15", "checked_on": "2026-12-01"}},
        open(conf + "routes/paid-ok.json", "w"),
    )
    look_now = json.load(open(conf + "roles/look.json"))
    look_now["routes"].append("paid-ok")
    json.dump(look_now, open(conf + "roles/look.json", "w"))
    t.key("Escape", wait=0.3)
    t.key("M-m", wait=0.5)
    t.type("paid-ok", wait=0.3)
    t.key("C-s", wait=0.5)
    ok("Ctrl-S refuses to make a metered route default without permission confirmation",
       "adds permissions" in t.flat() and json.load(open(conf + "roles/look.json"))["routes"][0] == "fast", t.screen())
    t.key("Escape", wait=0.4)
    ok("closing the model menu keeps the draft", re.search(r"(?m)^% Keep this draft$", t.screen()), t.screen())

    # 2. Role transitions: Shift-Tab on Start (session-only, never leaks across restart),
    # session-sticky role across new threads, and confirmed fork-escalation with stale-state guard.
    t.key("C-u", wait=0.2)
    t.key("BTab", wait=0.6)
    ok("Shift-Tab on Start selects the edit role and reports the change",
       "role edit (changes files)" in t.flat(), t.screen())
    t.close()
    t = Window(h, desk=False)
    t.until("What shall we do")
    ok("fresh launch after Shift-Tab without starting returns to safe default role",
       "role edit" not in t.flat(), t.screen())
    t.key("BTab", wait=0.6)
    ok("Shift-Tab re-selects edit for the active session",
       "role edit (changes files)" in t.flat(), t.screen())
    Model.replies[:] = ["Edited."]
    t.type("First edit work")
    t.key("Enter", wait=0)
    ok("the edit thread answers", t.until("Edited.") is not None, t.screen())
    first_name = next(n for n in listed() if "first" in n)
    t.key("C-x", wait=0.6)
    ok("Ctrl-X backgrounds the thread and lands on a clean Start",
       "What shall we do" in t.flat() and "Enter continues with" not in t.flat(), t.screen())
    ok("the chosen role still applies to the next new thread in this session",
       "role edit (changes files)" in t.flat(), t.screen())
    look_name, code, out, err = h.ask("Research auth", replies=["Found it."])
    ok("the look thread starts", code == 0 and look_name, (code, out, err))
    t.type(f"/show {look_name}")
    t.key("Enter", wait=0.5)
    t.until("Found it.")
    t.type("Apply the fix now")
    before = listed()
    t.key("BTab", wait=0.6)
    s = t.flat()
    ok("Shift-Tab in a conversation offers a fork with the permission increase",
       "Fork" in s and "Permission increase" in s and "write access" in s and "Enter forks into this role" in s,
       t.screen())
    t.key("Escape", wait=0.4)
    ok("Esc cancels the role change, keeps the draft and creates no fork",
       "Role unchanged." in t.flat() and re.search(r"(?m)^% Apply the fix now$", t.screen())
       and listed() == before, t.screen())
    n = Model.asked
    t.key("BTab", wait=0.6)
    # Modifying target role on disk while the confirmation is open must block the fork.
    edit_cfg = json.load(open(conf + "roles/edit.json"))
    edit_cfg["web"] = True
    json.dump(edit_cfg, open(conf + "roles/edit.json", "w"))
    time.sleep(0.5)
    t.key("Enter", wait=0.5)
    ok("stale role change during Shift-Tab confirmation blocks the fork",
       "Role edit changed since this confirmation was shown" in t.flat() and listed() == before, t.screen())
    del edit_cfg["web"]
    json.dump(edit_cfg, open(conf + "roles/edit.json", "w"))
    t.key("BTab", wait=0.6)
    time.sleep(0.5)
    t.key("Enter", wait=0.8)
    ok("Enter forks into the edit role and carries the draft without sending",
       "role edit (write)" in t.flat() and re.search(r"(?m)^% Apply the fix now$", t.screen())
       and Model.asked == n, t.screen())
    forked = listed() - before
    ok("exactly one new thread is forked", len(forked) == 1, (before, forked))
    t.key("C-u", wait=0.2)
    t.close()

    # 3. Organizing the Desk: a multi-word search, archive, restore, rename and a directory filter.
    t = Window(h)
    t.type("/search work first", wait=0.5)
    ok("/search finds a thread by two out-of-order words", t.until(f"Enter opens {first_name}", 5), t.screen())
    t.key("Escape", "Escape", wait=0.3)
    t.key("a", wait=0.6)
    s = t.flat()
    m = re.search(r"Archived (\S+)\. Press A to show archived threads", s)
    ok("a archives the selected thread", m is not None, s)
    archived = m[1] if m else ""
    t.key("A", wait=0.6)
    ok("A shows archived threads", "archived · Enter or A hides" in t.flat() and archived in t.screen(), t.screen())
    for _ in range(12):
        t.key("j", wait=0.04)
    t.key("a", wait=0.6)
    ok("a restores an archived thread", f"Restored {archived} to the thread list." in t.flat(), t.screen())
    t.key("r", wait=0.4)
    ok("r pre-fills /rename on the desk", re.search(r"(?m)^% /rename", t.screen()), t.screen())
    t.type("a fresh name")
    t.key("Enter", wait=0.8)
    ok("the thread is renamed from the desk", "fresh-name" in listed(), listed())
    t.key("w", wait=0.5)
    ok("w shows only this directory", "Showing threads in this directory only" in t.flat()
       and "This directory only · press w to show all directories" in t.screen(), t.screen())
    t.key("w", wait=0.5)
    ok("w shows all directories again", "Showing threads from all directories." in t.flat(), t.screen())

    # 4. The background switcher: two working threads and Ctrl-X to restore one.
    t.key("n", wait=0.4)
    t.until("What shall we do")
    Model.hold.clear()
    Model.replies[:] = [("Part A ", "done A")]
    t.type("Background alpha")
    t.key("Enter", wait=0)
    t.until("Part A")
    t.key("C-x", wait=0.7)
    ok("Ctrl-X backgrounds a working thread", "What shall we do" in t.flat(), t.screen())
    Model.replies[:] = [("Part B ", "done B")]
    t.type("Background beta")
    t.key("Enter", wait=0)
    t.until("Part B")
    t.key("C-x", wait=0.7)
    ok("two backgrounded threads return to a clean Start", "What shall we do" in t.flat(), t.screen())
    t.key("C-x", wait=0.7)
    s = t.screen()
    ok("Ctrl-X with two backgrounded threads opens the switcher listing both",
       "Background & active threads" in t.flat() and "background-alpha" in s and "background-beta" in s, s)
    t.key("Enter", wait=0.8)
    ok("Enter restores the selected background thread", "Say something to background-beta" in t.flat(), t.screen())
    Model.hold.set()
    ok("the restored thread finishes", t.until(r"done [AB]", 20) is not None, t.screen())
    t.close()

    # 5. Multiline input and interactive @file completion.
    # A thread that was neither archived nor renamed in step 3 keeps its name.
    keeper = next(n for n in (first_name, look_name) if n != archived and n in listed())
    open(h.work + "/alpha_file.rs", "w").write("fn main() {}\n")
    open(h.work + "/alpha_other.rs", "w").write("fn other() {}\n")
    t = Window(h, desk=False)
    t.until("What shall we do")
    t.type(f"/show {keeper}")
    t.key("Enter", wait=0.6)
    t.until("Edited.|Found it.")
    n = Model.asked
    t.type("line one\\")
    t.key("Enter", wait=0.3)
    t.type("line two")
    s = t.screen()
    ok("a trailing backslash and Enter start a second line, without sending",
       re.search(r"(?m)^% line one$", s) and "line two" in s and Model.asked == n, s)
    t.key("C-u", "C-u", "BSpace", "C-u", wait=0.3)
    ok("clearing the multiline draft leaves nothing to send",
       "line one" not in t.screen() and "line two" not in t.screen(), t.screen())
    t.type("see @alpha", wait=0.3)
    t.key("Down", wait=0.2)
    t.key("Tab", wait=0.3)
    ok("Down then Tab completes @alpha to the second file", "@alpha_other.rs" in t.screen(), t.screen())
    t.close()

    # 6. Established-thread workflow: choose role, delegate to an explicitly selected worker,
    # background/restore while working, and inspect which model actually ran and its exact cost.
    json.dump(
        {"base_url": url, "model": "paid-mock", "billing": "metered", "stream": True, "provider_only": ["acme"]},
        open(conf + "routes/paid-worker.json", "w"),
    )
    json.dump(
        {"routes": ["mock", "paid-worker"], "subagents": ["paid-worker"], "view": {"read": ["."]}},
        open(conf + "roles/delegator.json", "w"),
    )
    Model.cost = 0.25
    t = Window(h, desk=False)
    t.until("What shall we do")
    t.type("/role delegator", wait=0.3)
    t.key("Enter", wait=0.4)
    ok("role delegator is selected for the established-thread workflow", "role delegator" in t.flat(), t.screen())
    Model.replies[:] = ["Initial lead reply."]
    t.type("Established delegation thread")
    t.key("Enter", wait=0)
    ok("established thread completes its first turn", t.until("Initial lead reply\\.") is not None, t.screen())
    Model.hold.clear()
    Model.to["Check alpha_file.rs"] = [("Worker scanning ", "Worker checked alpha_file.rs.")]
    Model.replies[:] = ["Lead synthesized worker findings."]
    t.type("/with paid-worker Check alpha_file.rs", wait=0.3)
    t.key("Enter", wait=0)
    ok("explicit /with worker starts on the established thread", t.until("subagent|paid-worker") is not None, t.screen())
    t.key("C-x", wait=0.6)
    ok("Ctrl-X backgrounds the delegating thread cleanly", "What shall we do" in t.flat(), t.screen())
    Model.hold.set()
    # Wait for the background follower to report the end, then restore the thread with Ctrl-X.
    ok(
        "backgrounded delegating thread updates live to finished on Start",
        t.until("established-delegation +finished", 15) is not None,
        t.screen(),
    )
    t.key("C-x", wait=0.5)
    if "Background & active threads" in t.flat():
        t.key("Enter", wait=0.6)
    ok("restoring the delegating thread shows the lead synthesis", t.until("Lead synthesized worker findings\\.", 15) is not None, t.screen())
    s_restored = t.screen()
    ok(
        "restored thread reports which model ran on the worker and the exact total cost",
        "paid-mock" in s_restored and "$0.25" in s_restored,
        s_restored,
    )
    t.type("/subagents", wait=0.2)
    t.key("Enter", wait=0.4)
    ok("/subagents shows the worker model and exact cost", "paid-mock" in t.flat() and "$0.25" in t.flat(), t.screen())
    t.key("Left", wait=0.3)
    t.type("/cost established-delegation", wait=0.2)
    t.key("Enter", wait=0.4)
    ok("/cost reports the exact $0.25 settled total and subagent attribution", "$0.25" in t.flat() and "Subagents" in t.flat(), t.screen())
    Model.to.clear()
    t.close()
    shutil.rmtree(h.dir)


def main(parts):
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Model)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    for part in parts:
        globals()[part](f"http://127.0.0.1:{server.server_port}/v1")
    if not check.passed and not check.failed:
        check.failed.append("no checks ran")
    print(f"\n{len(check.failed)} failed" if check.failed else "\nall passed")
    return bool(check.failed)


# Tests that take about the same time run in parallel. Each has its own model, home directory and
# terminals.
PARTS = [["one_thread", "landing"], ["records", "refreshing", "extending", "editing", "known", "typing", "rewording", "research_home"], ["upgraded", "choosing", "conversing", "beginning", "manual", "many", "helping", "widening", "elsewhere", "roles", "picking", "anchoring", "batching", "preferred_tui", "phase3", "phase4", "daily_driver"]]

if __name__ == "__main__":
    if sys.argv[2:]:
        sys.exit(main(sys.argv[2:]))
    runs = [subprocess.Popen([sys.executable, "-B", __file__, BIN, *p], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True) for p in PARTS]
    try:
        ends = [(r.communicate()[0], r.returncode) for r in runs]
    except (KeyboardInterrupt, SystemExit):
        # Signal all part subprocesses so each runs its own tmux/temp-dir cleanup before exiting.
        for r in runs:
            if r.poll() is None:
                r.terminate()
        for r in runs:
            try:
                r.wait(timeout=5)
            except subprocess.TimeoutExpired:
                r.kill()
                r.wait(timeout=2)
        raise
    print("".join(out.replace("\nall passed\n", "") for out, _ in ends))
    bad = sum(code != 0 for _, code in ends)
    print(f"\n{bad} of {len(ends)} parts failed" if bad else "\nall passed")
    sys.exit(bool(bad))
