#!/usr/bin/env bash
set -euo pipefail

if [[ "$(uname -s)" != "Linux" ]]; then
  echo "Linux is required" >&2
  exit 2
fi
if [[ $# -ne 1 ]]; then
  echo "usage: $0 /absolute/path/to/process-supervisor-tree-fixture" >&2
  exit 2
fi

fixture="$(realpath "$1")"
unit="aw-045-crash-${GITHUB_RUN_ID:-local}-${GITHUB_RUN_ATTEMPT:-1}"
result="$(mktemp /tmp/aw-045-linux-crash.XXXXXX)"
rm -f "$result"

cleanup() {
  sudo systemctl stop "$unit.service" >/dev/null 2>&1 || true
  sudo systemctl reset-failed "$unit.service" >/dev/null 2>&1 || true
  rm -f "$result"
}
trap cleanup EXIT

sudo systemd-run \
  --unit="$unit" \
  --service-type=exec \
  --property=Delegate=yes \
  --property=KillMode=control-group \
  --uid="$(id -u)" \
  --gid="$(id -g)" \
  "$fixture" \
  linux-delegated-owner \
  "$result"

deadline=$((SECONDS + 10))
while [[ ! -s "$result" ]]; do
  if (( SECONDS >= deadline )); then
    echo "delegated owner did not report process identities" >&2
    exit 1
  fi
  sleep 0.02
done

IFS=: read -r direct_pid descendant_pid < "$result"
[[ "$direct_pid" =~ ^[0-9]+$ ]]
[[ "$descendant_pid" =~ ^[0-9]+$ ]]

identity() {
  python3 - "$1" <<'PY'
import pathlib
import sys

data = pathlib.Path(f"/proc/{sys.argv[1]}/stat").read_text(encoding="utf-8")
close = data.rfind(")")
if close < 0:
    raise SystemExit("malformed proc stat")
fields = data[close + 2:].split()
print(fields[19])
PY
}

direct_start="$(identity "$direct_pid")"
descendant_start="$(identity "$descendant_pid")"
sudo systemctl kill --kill-who=main --signal=KILL "$unit.service"

same_identity_exists() {
  local pid="$1"
  local expected="$2"
  local observed
  observed="$(identity "$pid" 2>/dev/null || true)"
  [[ -n "$observed" && "$observed" == "$expected" ]]
}

deadline=$((SECONDS + 5))
while same_identity_exists "$direct_pid" "$direct_start" || \
      same_identity_exists "$descendant_pid" "$descendant_start"; do
  if (( SECONDS >= deadline )); then
    echo "systemd did not remove the recorded descendant identities" >&2
    exit 1
  fi
  sleep 0.02
done

result_state="$(sudo systemctl show "$unit.service" --property=Result --value)"
if [[ "$result_state" != "signal" && "$result_state" != "exit-code" ]]; then
  echo "unexpected transient service result: $result_state" >&2
  exit 1
fi
printf 'delegated_owner_hard_kill=true kill_mode=control-group direct_identity_gone=true descendant_identity_gone=true service_result=%s\n' \
  "$result_state"
