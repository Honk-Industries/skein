#!/bin/sh
# Generate journal v2 fixtures with the Rust reference binary.
# Usage: make_fixtures.sh OUTDIR RUST_SKEIN
set -eu

OUT=$1
RUST=$2
rm -rf "$OUT"
mkdir -p "$OUT"

free_port() {
  base=$((42000 + ($$ % 15000)))
  p=$base
  while nc -z 127.0.0.1 "$p" >/dev/null 2>&1; do
    p=$((p + 1))
    if [ "$p" -gt 65000 ]; then p=$base; break; fi
  done
  printf '%s' "$p"
}

make_home() {
  home=$1
  mkdir -p "$home/.config/skein/routes" "$home/.config/skein/roles" "$home/work"
  printf '%s\n' '{"routes":["mock"],"system_prompt":"Be brief."}' > "$home/.config/skein/roles/look.json"
}

# A local route with no listener. Skein records not_sent attempts and an end limit record.
make_not_sent() {
  home=$1
  make_home "$home"
  printf '%s\n' '{"base_url":"http://127.0.0.1:9/v1","model":"mock","billing":"local"}' > "$home/.config/skein/routes/mock.json"
  (cd "$home/work" && HOME="$home" "$RUST" ask -d "hello" >/dev/null 2>&1) || true
  test -f "$home/.local/state/skein/threads/look/hello/journal.hlog"
}

# A successful local response captured by a one-shot nc server.
make_success() {
  home=$1
  make_home "$home"
  port=$(free_port)
  body='{"model":"mock","choices":[{"message":{"content":"hi from mock"}}],"usage":{"prompt_tokens":7,"completion_tokens":3}}'
  len=$(printf '%s' "$body" | wc -c | tr -d ' ')
  printf 'HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: %s\r\nconnection: close\r\n\r\n%s' "$len" "$body" > "$OUT/success.response"
  { cat "$OUT/success.response"; sleep 1; } | nc -l 127.0.0.1 "$port" > "$OUT/success.request" &
  server=$!
  sleep 0.3
  printf '%s\n' "{\"base_url\":\"http://127.0.0.1:$port/v1\",\"model\":\"mock\",\"billing\":\"local\"}" > "$home/.config/skein/routes/mock.json"
  (cd "$home/work" && HOME="$home" "$RUST" ask -d "hello" >/dev/null 2>&1)
  wait "$server" 2>/dev/null || true
  rm -f "$OUT/success.response"
  test -f "$home/.local/state/skein/threads/look/hello/journal.hlog"
}

# A tool turn: mock model asks for exec, Skein runs it, then mock answers.
make_tool() {
  home=$1
  make_home "$home"
  port=$(free_port)
  r1='{"id":"gen-1","provider":"Mock","model":"mock","choices":[{"message":{"role":"assistant","content":null,"tool_calls":[{"id":"c1","type":"function","function":{"name":"exec","arguments":"{\"command\":\"echo hi\"}"}}]}}],"usage":{"prompt_tokens":9,"completion_tokens":3}}'
  r2='{"id":"gen-2","provider":"Mock","model":"mock","choices":[{"message":{"role":"assistant","content":"done"}}],"usage":{"prompt_tokens":12,"completion_tokens":2}}'
  printf '%s' "$r1" > "$OUT/tool.r1"
  printf '%s' "$r2" > "$OUT/tool.r2"
  (
    for f in "$OUT/tool.r1" "$OUT/tool.r2"; do
      b=$(cat "$f")
      len=$(printf '%s' "$b" | wc -c | tr -d ' ')
      { printf 'HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: %s\r\nconnection: close\r\n\r\n%s' "$len" "$b"; sleep 0.3; } | nc -l 127.0.0.1 "$port" >/dev/null
    done
  ) &
  server=$!
  sleep 0.3
  printf '%s\n' "{\"base_url\":\"http://127.0.0.1:$port/v1\",\"model\":\"mock\",\"billing\":\"local\"}" > "$home/.config/skein/routes/mock.json"
  printf '%s\n' '{"routes":["mock"],"system_prompt":"Be brief.","view":{"read":["."],"write":["."]}}' > "$home/.config/skein/roles/look.json"
  (cd "$home/work" && HOME="$home" "$RUST" ask -d "run echo" >/dev/null 2>&1)
  wait "$server" 2>/dev/null || true
  rm -f "$OUT/tool.r1" "$OUT/tool.r2"
  test -f "$home/.local/state/skein/threads/look/run-echo/journal.hlog"
}

make_not_sent "$OUT/not_sent/home"
make_success "$OUT/success/home"
make_tool "$OUT/tool/home"
printf 'fixtures written to %s\n' "$OUT"
