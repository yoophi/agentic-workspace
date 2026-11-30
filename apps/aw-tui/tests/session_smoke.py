"""Run from the workspace root after building aw-tui, aw-cli and agentic-workbench-server."""
import json
import os
from pathlib import Path
import shlex
import subprocess
import sys
import tempfile
import time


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


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(dir=Path(tempfile.gettempdir()).resolve()) as temporary:
        exercise(Path(temporary))
    print("Passed agent selection, fresh session creation, resume, prompt, permission, replay and reattach")
