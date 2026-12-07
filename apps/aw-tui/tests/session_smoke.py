"""Run from the workspace root after building aw-tui, aw-cli and agentic-workbench-server.

For native desktop parity, share an empty AW_PARITY_DIR with session-parity.mjs.
Set AW_PARITY_DATA_DIR to a fresh app support directory for that isolated Tauri identifier.
"""
import http.client
import json
import os
from pathlib import Path
import shlex
import subprocess
import sys
import tempfile
import time
from urllib.parse import urlsplit
import uuid


def exercise(root):
    binaries = Path.cwd() / "target/debug"
    agent = Path("crates/workbench-core/tests/support/agents/fake_acp_permission_agent.py").resolve()
    directory = root / "project"
    directory.mkdir()
    home = root / "home"
    sessions = home / ".claude/projects/example"
    sessions.mkdir(parents=True)
    session_id = "fake-session"
    record = dict(type="user", sessionId=session_id, cwd=str(directory),
                  timestamp="2026-11-01T00:00:00Z", message={"content": "Saved chat"})
    (sessions / "saved.jsonl").write_text(json.dumps(record) + "\n")
    log = root / "agent.log"
    catalog = root / "catalog.json"
    command = shlex.join([sys.executable, str(agent), "--echo", "--log", str(log),
                          "--log-session", "--tool-events", "--load-session", session_id])
    fresh_log = root / "codex.log"
    gate = root / "stream-gate"
    gate.write_text("initial")
    fresh_command = shlex.join([sys.executable, str(agent), "--echo", "--log", str(fresh_log), "--log-session", "--test-model",
                                "--end-turn-gate", str(gate), "--after-gate-chunk"])
    catalog.write_text(json.dumps([dict(id="claude-code", label="Test agent", command=command),
                                   dict(id="codex", label="Test Codex", command=fresh_command)]))
    env = {**os.environ, "HOME": str(home), "ACP_AGENT_CATALOG_PATH": str(catalog),
           "CODEX_HOME": str(home / ".codex"), "CLAUDE_CONFIG_DIR": str(home / ".claude"),
           "PI_CODING_AGENT_SESSION_DIR": str(home / ".pi"), "KIRO_SESSION_DIR": str(home / ".kiro")}
    descriptor = root / "workbench/server/server.json"
    tmux = ["tmux", "-L", f"aw-chat-test-{os.getpid()}"]

    target = "chat"

    def keys(*args):
        subprocess.run([*tmux, "send-keys", "-t", target, *args], check=True)

    def expect(text):
        deadline = time.monotonic() + 15
        while time.monotonic() < deadline:
            screen = subprocess.check_output([*tmux, "capture-pane", "-p", "-t", target], text=True)
            if text in screen:
                return screen
            time.sleep(0.1)
        raise AssertionError(f"Missing {text!r}\n{screen}")

    def active_runs():
        result = subprocess.run([binaries / "aw", "call", "bench.list", "--descriptor", descriptor,
                                 "--input", "-"], input="{}", capture_output=True, text=True, check=True)
        benches = json.loads(result.stdout)["data"]
        return {run["runId"] for bench in benches for run in bench["runs"]}

    def turn(prompt, rendered=None):
        keys("-l", prompt)
        keys("Enter")
        expect(f"echo:{rendered or prompt}")
        expect("F2 to choose")
        keys("F2")
        expect("press option number")
        keys("1")
        expect("Ready")

    with subprocess.Popen([binaries / "agentic-workbench-server", "serve", "--data-dir", root],
                          env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL) as server:
        try:
            for _ in range(100):
                if descriptor.exists():
                    break
                time.sleep(0.05)
            retry = root / "retry"
            retry.mkdir(mode=0o700)
            subprocess.run([binaries / "aw", "call", "project.create", "--input", "-",
                            "--descriptor", descriptor, "--state-dir", retry,
                            "--idempotency-key", "make-project"],
                           input=json.dumps(dict(name="TUI Project", workingDirectory=str(directory))),
                           text=True, check=True, stdout=subprocess.DEVNULL)
            tui = shlex.join([str(binaries / "aw-tui"), "--descriptor", str(descriptor)])
            subprocess.run([*tmux, "new-session", "-d", "-s", "chat", "-x", "110", "-y", "28",
                            tui + "; echo TUI_EXIT=$?; sleep 10"], check=True)
            expect("TUI Project")
            keys("Enter")
            expect("s saved sessions")
            keys("s")
            expect("[not running] claude-code")
            keys("Enter")
            expect("Ready")
            turn("**first question**", rendered="first question")
            expect("You: **first question**")
            keys("-l", "hold permission")
            keys("Enter")
            expect("● Running · Read manifest")
            expect("F2 to choose")
            keys("Escape")
            expect("s saved sessions")
            keys("s")
            expect("[busy] claude-code")
            keys("Escape")
            expect("s saved sessions")
            keys("Escape")
            expect("Enter/o open")
            keys("Tab", "Tab")
            expect("[busy]")
            keys("Enter")
            expect("echo:first question")
            keys("F2")
            expect("press option number")
            keys("1")
            expect("Ready")
            screen = expect("✓ Ran · Read manifest")
            assert screen.count("Read manifest") == 1
            assert "line-four" not in expect("+ 2 lines (^T to expand)")
            keys("C-t")
            expect("line-five")
            keys("C-t")
            expect("+ 2 lines (^T to expand)")
            turn("second question")
            keys("Escape")
            expect("open run")
            # A stale provider record must surface the load error, never create a fresh session.
            missing = {**record, "sessionId": "missing", "message": {"content": "Missing session"},
                       "timestamp": "2026-11-02T00:00:00Z"}
            (sessions / "missing.jsonl").write_text(json.dumps(missing) + "\n")
            keys("Tab")
            expect("Enter/o open")
            keys("Enter")
            expect("s saved sessions")
            keys("s")
            expect("Missing session")
            expect("[idle] claude-code")
            keys("Enter")
            expect("Unknown session")
            keys("Escape")
            expect("s saved sessions")
            keys("n")
            expect("Enter create")
            expect("Test Codex")
            keys("Escape")
            expect("n new session")
            assert not fresh_log.exists()
            keys("n")
            expect("Test Codex")
            keys("Down", "Enter")
            expect("Ready")
            turn("new conversation")
            assert fresh_log.read_text().splitlines().count("session/new") == 1
            keys("Escape")
            expect("n new session")
            original = active_runs()
            assert len(original) == 2
            target = "second"
            subprocess.run([*tmux, "new-session", "-d", "-s", target, "-x", "110", "-y", "28",
                            tui + "; echo TUI_EXIT=$?; sleep 10"], check=True)
            expect("TUI Project")
            keys("Enter")
            expect("n new session")
            keys("n")
            expect("Test Codex")
            keys("Down", "Enter")
            expect("Ready")
            assert len(active_runs() - original) == 1
            keys("C-c")
            expect("TUI_EXIT=0")
            assert active_runs() == original, "second TUI must only close its own open run"
            target = "chat"
            keys("q")
            expect("TUI_EXIT=0")
            assert not active_runs(), "TUI exit left an agent run active"
            lines = log.read_text().splitlines()
            assert lines.count(f"loaded {session_id}") == 1
            assert "session/new" not in lines
            assert sum(line.startswith("prompt-text:") for line in lines) == 3

            # Both checkouts register one project, while sessions run in the selected worktree.
            primary = root / "primary repository"
            linked = root / "linked checkout"
            subprocess.run(["git", "init", "-q", primary], check=True)
            subprocess.run(["git", "-C", primary, "-c", "user.name=AW test",
                            "-c", "user.email=test@example.invalid", "commit", "-qm", "initial",
                            "--allow-empty"], check=True)
            subprocess.run(["git", "-C", primary, "worktree", "add", "-q", "--detach", linked], check=True)
            subdir = linked / "subdirectory"
            subdir.mkdir()
            native = {**record, "cwd": str(linked), "id": session_id}
            (sessions / "linked.jsonl").write_text(json.dumps(native) + "\n")

            def query(operation):
                return json.loads(subprocess.check_output(
                    [binaries / "aw", "call", operation, "--descriptor", descriptor,
                     "--input", "-"], input="{}", text=True))["data"]

            for index, flags in enumerate([[], ["--new"], ["--resume"]]):
                target = f"direct-{index}"
                call = shlex.join([str(binaries / "aw"), "--acp", "claude-code", "--descriptor",
                                   str(descriptor), *flags, str(subdir)])
                before = log.read_text().splitlines()
                subprocess.run([*tmux, "new-session", "-d", "-s", target, "-x", "110", "-y", "28",
                                call + "; echo TUI_EXIT=$?; sleep 10"], check=True)
                expect("Ready")
                after = log.read_text().splitlines()[len(before):]
                assert ("session/new" in after) == (flags != ["--resume"]), after
                assert (f"loaded {session_id}" in after) == (flags == ["--resume"]), after
                projects = query("project.list")
                assert sum(p["workingDirectory"] == str(primary) for p in projects) == 1
                assert all(p["workingDirectory"] != str(linked) for p in projects)
                assert any(b["workingDirectory"] == str(linked) and b["runs"] for b in query("bench.list"))
                keys("C-c")
                expect("TUI_EXIT=0")
                assert not active_runs()
            target = "direct-model"
            call = shlex.join([str(binaries / "aw"), "--acp", "codex", "--model", "gpt-6.2-sol/medium",
                               "--descriptor", str(descriptor), "."])
            subprocess.run([*tmux, "new-session", "-d", "-s", target, "-c", str(subdir),
                            "-x", "110", "-y", "28", call + "; echo TUI_EXIT=$?; sleep 10"], check=True)
            expect("Ready")
            applied = fresh_log.read_text().splitlines()
            assert "config:model=gpt-6.2-sol" in applied and "config:reasoning_effort=medium" in applied
            assert sum(b["workingDirectory"] == str(linked) for b in query("bench.list")) == 1
            gate.unlink()
            keys("-l", "ac")
            keys("Left")
            keys("-l", "b")
            keys("End", "M-Enter")
            keys("-l", " ".join(f"word{i:04}" for i in range(400)))
            keys("Enter")
            expect("F2 to choose")
            sent = next(l for l in reversed(fresh_log.read_text().splitlines()) if l.startswith("prompt-text:"))
            assert json.loads(sent.split(":", 2)[2]).startswith("abc\nword0000")
            keys("F2", "1")
            keys("PageUp")
            before = expect("reading history").splitlines()[1:16]
            gate.write_text("new-output-during-scroll")
            after = expect("Ready").splitlines()[1:16]
            assert before == after
            keys("C-End")
            expect("after-gate:new-output-during-scroll")
            keys("-l", "/ex")
            expect("Tab → /exit")
            keys("Tab")
            assert "Tab → /exit" not in expect("│/exit")
            keys("Enter")
            expect("TUI_EXIT=0")
            assert not active_runs()
            assert not any(line.endswith(':"/exit"') for line in fresh_log.read_text().splitlines())
        finally:
            subprocess.run([*tmux, "kill-server"], stderr=subprocess.DEVNULL)
            server.terminate()


def shared_run(root, report):
    """Drive the TUI against the same server as a desktop smoke driver using milestone files."""
    report.mkdir(parents=True, exist_ok=True)
    binaries = Path.cwd() / "target/debug"
    directory = root / "project"
    subprocess.run(["git", "init", "-q", directory], check=True)
    home = root / "home"
    sessions = home / ".claude/projects/example"
    sessions.mkdir(parents=True)
    record = dict(type="user", sessionId="fake-session", cwd=str(directory),
                  timestamp="2026-11-01T00:00:00Z", message={"content": "Shared conversation"})
    (sessions / "saved.jsonl").write_text(json.dumps(record) + "\n")
    agent = Path("crates/workbench-core/tests/support/agents/fake_acp_permission_agent.py").resolve()
    command = shlex.join([sys.executable, str(agent), "--echo", "--load-session", "fake-session",
                          "--history-file", str(root / "history"), "--log", str(report / "agent.log")])
    catalog = root / "catalog.json"
    # The desktop's ordinary primary tab starts its default Codex profile in the same fixture.
    catalog.write_text(json.dumps([dict(id="claude-code", label="Test agent", command=command),
                                   dict(id="codex", label="Test Codex", command=command)]))
    env = {**os.environ, "HOME": str(home), "CLAUDE_CONFIG_DIR": str(home / ".claude"),
           "ACP_AGENT_CATALOG_PATH": str(catalog)}
    data_dir = root
    if os.environ.get("AW_PARITY_DATA_DIR"):
        data_dir = Path(os.environ["AW_PARITY_DATA_DIR"])
        data_dir.mkdir(mode=0o700, exist_ok=False)
    (data_dir / "worktree-workspace-layouts.json").write_text(json.dumps([{
        "workingDirectory": str(directory), "outerPanelWidthPx": 414,
        "panelWidthsPx": {"files": 210}, "viewMode": "tiles",
    }]))
    descriptor = data_dir / "workbench/server/server.json"
    tmux = ["tmux", "-L", f"aw-parity-{os.getpid()}"]
    target = "fresh"

    def publish(name, data):
        tmp = report / f"{name}.tmp"
        tmp.write_text(json.dumps(data, indent=2))
        tmp.replace(report / f"{name}.json")

    def wait_for(name):
        deadline = time.monotonic() + 240
        while time.monotonic() < deadline:
            if (report / "error.json").exists():
                raise AssertionError((report / "error.json").read_text())
            if (report / f"{name}.json").exists():
                return json.loads((report / f"{name}.json").read_text())
            time.sleep(0.1)
        raise AssertionError(f"Timed out waiting for desktop milestone {name}")

    def capture():
        return subprocess.check_output([*tmux, "capture-pane", "-p", "-t", target], text=True)

    def expect(text, absent=None):
        deadline = time.monotonic() + 25
        while time.monotonic() < deadline:
            screen = capture()
            if text in screen and (not absent or absent not in screen):
                return screen
            time.sleep(0.1)
        raise AssertionError(f"Missing {text!r} or unexpected {absent!r}\n{screen}")

    def keys(*args):
        subprocess.run([*tmux, "send-keys", "-t", target, *args], check=True)

    def query(operation, params):
        return json.loads(subprocess.check_output(
            [binaries / "aw", "call", operation, "--descriptor", descriptor, "--input", "-"],
            input=json.dumps(params), text=True))["data"]

    def start(flag):
        call = shlex.join([str(binaries / "aw"), "--acp", "claude-code", flag, "--descriptor",
                           str(descriptor), str(directory)])
        subprocess.run([*tmux, "new-session", "-d", "-s", target, "-x", "110", "-y", "55",
                        call + "; echo TUI_EXIT=$?; sleep 10"], check=True)
        expect("Ready")
        bench, = [b for b in query("bench.list", {}) if b["runs"]]
        run, = bench["runs"]
        project, = query("project.list", {})
        return dict(runId=run["runId"], benchId=bench["benchId"], projectId=project["id"],
                    cwd=str(directory), descriptorPath=str(descriptor))

    def verify_rows(screen, prompts):
        offset = -1
        for prompt in prompts:
            for row in [f"You: {prompt}", f"echo:{prompt}"]:
                assert screen.count(row) == 1 and screen.index(row) > offset, screen
                offset = screen.index(row)

    def journal(meta, label):
        endpoint = json.loads(descriptor.read_text())
        address = urlsplit(endpoint["baseUrl"])
        assert address.hostname in ("localhost", "127.0.0.1", "::1")
        connection = http.client.HTTPConnection(address.hostname, address.port, timeout=5)
        try:
            body = dict(protocolVersion=1, operation="run.replay", requestId=f"req_{uuid.uuid4().hex}",
                        input=dict(benchId=meta["benchId"], runId=meta["runId"], afterSequence=0))
            connection.request("POST", "/v1/calls", json.dumps(body), {
                "Authorization": "Bearer " + endpoint["ownerToken"], "Content-Type": "application/json",
            })
            response = connection.getresponse()
            assert response.status == 200
            publish(label, json.loads(response.read())["output"])
        finally:
            connection.close()

    with (report / "server.log").open("w") as server_log, subprocess.Popen(
        [binaries / "agentic-workbench-server", "serve", "--data-dir", data_dir],
        env=env, stdout=server_log, stderr=subprocess.STDOUT,
    ) as server:
        try:
            for _ in range(200):
                if descriptor.exists():
                    break
                time.sleep(0.05)
            meta = start("--new")
            publish("client-ready", meta)
            keys("-l", "from tui")
            keys("Enter")
            screen = expect("F2 to choose")
            verify_rows(screen, ["from tui"])
            (report / "tui-first.txt").write_text(screen)
            publish("tui-sent", {"text": "from tui"})
            wait_for("desktop-first-resolved")
            expect("Ready", absent="F2 to choose")
            publish("tui-first-resolved", {})
            desktop_prompt = wait_for("desktop-sent")["text"]
            screen = expect("F2 to choose")
            verify_rows(screen, ["from tui", desktop_prompt])
            (report / "tui-second.txt").write_text(screen)
            keys("F2", "1")
            expect("Ready", absent="F2 to choose")
            journal(meta, "fresh-journal")
            publish("tui-second-resolved", {})
            wait_for("desktop-verified")
            keys("C-c")
            expect("TUI_EXIT=0")
            target = "resumed"
            resumed = start("--resume")
            screen = expect(f"echo:{desktop_prompt}")
            verify_rows(screen, ["from tui", desktop_prompt])
            (report / "tui-resumed.txt").write_text(screen)
            journal(resumed, "resumed-journal")
            publish("resume-ready", resumed)
            assert wait_for("resume-confirmed")["sessionTabsVerified"]
            submitted = [json.loads(line.split(":", 2)[2]) for line in
                         (report / "agent.log").read_text().splitlines() if line.startswith("prompt-text:")]
            ordinary, = [text for text in submitted if text.endswith("ordinary desktop tab")]
            assert "aw_*_child_*" not in ordinary and "aw_report_*" not in ordinary, ordinary
            keys("C-c")
            expect("TUI_EXIT=0")
        except Exception as error:
            publish("tui-error", {"error": str(error)})
            raise
        finally:
            subprocess.run([*tmux, "kill-server"], stderr=subprocess.DEVNULL)
            server.terminate()


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(dir=Path(tempfile.gettempdir()).resolve()) as temporary:
        if os.environ.get("AW_PARITY_DIR"):
            shared_run(Path(temporary), Path(os.environ["AW_PARITY_DIR"]))
            print("Passed native desktop/TUI bidirectional prompts, replay, resume and cross-client permissions")
        else:
            exercise(Path(temporary))
            print("Passed agent selection, fresh session creation, resume, prompt, permission, replay and reattach")
