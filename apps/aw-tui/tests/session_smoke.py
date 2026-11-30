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
                          "--log-session", "--load-session", session_id])
    fresh_log = root / "codex.log"
    fresh_command = shlex.join([sys.executable, str(agent), "--echo", "--log", str(fresh_log), "--log-session"])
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
                return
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
        finally:
            subprocess.run([*tmux, "kill-server"], stderr=subprocess.DEVNULL)
            server.terminate()


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(dir=Path(tempfile.gettempdir()).resolve()) as temporary:
        exercise(Path(temporary))
    print("Passed agent selection, fresh session creation, resume, prompt, permission, replay and reattach")
