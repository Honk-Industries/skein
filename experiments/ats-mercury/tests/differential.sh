#!/bin/sh
# Differential tests against the Rust reference binary.
# Requires build/skein-ats and mercury/skein_mercury (run `make all` first).
set -eu

ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
WORKTREE=$(CDPATH= cd -- "$ROOT/../.." && pwd)
ATS="$ROOT/build/skein-ats"
MER="$ROOT/mercury/skein_mercury"
RUST=${RUST_SKEIN:-$WORKTREE/target/debug/skein}
TMP=$(mktemp -d "${TMPDIR:-/tmp}/skein-sisyphean.XXXXXX")
trap 'rm -rf "$TMP"' EXIT

test -x "$ATS" || { echo "missing $ATS; run make ats" >&2; exit 2; }
test -x "$MER" || { echo "missing $MER; run make mercury" >&2; exit 2; }
test -x "$RUST" || { echo "missing Rust reference $RUST" >&2; exit 2; }

sh "$ROOT/tests/make_fixtures.sh" "$TMP/fixtures" "$RUST" >/dev/null
sh "$ROOT/tests/make_synthetic.sh" "$TMP/synthetic" >/dev/null

pass=0
fail=0
check_same() {
  what=$1
  rust=$2
  got=$3
  if diff -u "$rust" "$got" > "$TMP/diff.txt"; then
    pass=$((pass + 1))
    printf 'ok %s\n' "$what"
  else
    fail=$((fail + 1))
    printf 'FAIL %s\n' "$what"
    head -40 "$TMP/diff.txt"
  fi
}

# Compare event streams (excluding the final state line, which includes current time).
compare_thread() {
  label=$1
  dir=$2
  home=$3
  rust_out="$TMP/$label.rust"
  (cd "$ROOT" && HOME="$home" "$RUST" show -j "$dir" > "$rust_out" 2>"$TMP/$label.rust.err") || true
  grep -v '"event":"state"' "$rust_out" > "$TMP/$label.rust.events" || true
  "$ATS" journal-stream "$dir" "$TMP/$label.ipc"
  "$MER" events "$TMP/$label.ipc" > "$TMP/$label.mer.events"
  check_same "$label events" "$TMP/$label.rust.events" "$TMP/$label.mer.events"
}

for home in "$TMP/fixtures/not_sent/home" "$TMP/fixtures/success/home" \
            "$TMP/fixtures/tool/home" "$TMP/synthetic/home"; do
  base=$(basename "$(dirname "$home")")
  for dir in "$home"/.local/state/skein/threads/look/*; do
    [ -d "$dir" ] || continue
    name=$(basename "$dir")
    compare_thread "$base-$name" "$dir" "$home"
  done
done

# Request reconstruction: compare SHA-256 of the rebuilt body with the hash
# recorded by Rust before the request was sent.
check_requests() {
  label=$1
  dir=$2
  ipc="$TMP/$label.req.ipc"
  "$ATS" journal-stream "$dir" "$ipc"
  log="$dir/journal.hlog"
  hashes=$(grep -ao '"request_sha256":"[a-f0-9]*"' "$log" | cut -d'"' -f4 || true)
  n=0
  for want in $hashes; do
    n=$((n + 1))
    "$MER" request --intent "$ipc" "$n" > "$TMP/$label.req.body"
    got=$(shasum -a 256 "$TMP/$label.req.body" | cut -d' ' -f1)
    if [ "$got" = "$want" ]; then
      pass=$((pass + 1))
    else
      fail=$((fail + 1))
      printf 'FAIL %s request %s sha: got %s want %s\n' "$label" "$n" "$got" "$want"
    fi
  done
  printf 'ok %s request hashes (%s)\n' "$label" "$n"
}

check_requests success "$TMP/fixtures/success/home/.local/state/skein/threads/look/hello"
check_requests tool "$TMP/fixtures/tool/home/.local/state/skein/threads/look/run-echo"
check_requests not-sent "$TMP/fixtures/not_sent/home/.local/state/skein/threads/look/hello"

# Exact cost accounting across all stored threads in a home.
compare_cost_home() {
  label=$1
  home=$2
  ipcs=""
  for dir in "$home"/.local/state/skein/threads/look/*; do
    [ -d "$dir" ] || continue
    name=$(basename "$dir")
    ipc="$TMP/$label-$name.cost.ipc"
    "$ATS" journal-stream "$dir" "$ipc"
    ipcs="$ipcs $ipc"
  done
  (cd "$ROOT" && HOME="$home" "$RUST" cost -j > "$TMP/$label.rust.cost" 2>/dev/null) || true
  # shellcheck disable=SC2086
  "$MER" cost $ipcs > "$TMP/$label.mer.cost"
  check_same "$label cost" "$TMP/$label.rust.cost" "$TMP/$label.mer.cost"
}

for kind in not_sent success tool; do
  compare_cost_home "fixture-$kind" "$TMP/fixtures/$kind/home"
done

# A clean subset of the synthetic home (valid threads only) for exact cost.
CLEAN="$TMP/clean"
mkdir -p "$CLEAN/home/.config/skein/routes" "$CLEAN/home/.config/skein/roles" \
         "$CLEAN/home/.local/state/skein/threads/look"
cp "$TMP/synthetic/home/.config/skein/routes/mock.json" "$CLEAN/home/.config/skein/routes/mock.json"
cp "$TMP/synthetic/home/.config/skein/roles/look.json" "$CLEAN/home/.config/skein/roles/look.json"
for name in settled-unknown-plan missing-receipt not-sent-only tool-changed ask-answered; do
  cp -R "$TMP/synthetic/home/.local/state/skein/threads/look/$name" \
        "$CLEAN/home/.local/state/skein/threads/look/$name"
done
compare_cost_home synthetic-clean "$CLEAN/home"

# Context accounting: measured/estimated must match Rust's state event.
check_context() {
  label=$1
  dir=$2
  home=$3
  ipc="$TMP/$label.ctx.ipc"
  "$ATS" journal-stream "$dir" "$ipc"
  state=$(cd "$ROOT" && HOME="$home" "$RUST" show -j "$dir" | grep '"event":"state"')
  rust_est=$(printf '%s\n' "$state" | sed -n 's/.*"context_estimated":\([0-9]*\).*/\1/p')
  rust_meas=$(printf '%s\n' "$state" | sed -n 's/.*"context_measured":\([0-9]*\|null\).*/\1/p')
  mer=$("$MER" context "$ipc")
  mer_est=$(printf '%s\n' "$mer" | sed -n 's/.*"estimated":\([0-9]*\).*/\1/p')
  mer_meas=$(printf '%s\n' "$mer" | sed -n 's/.*"measured":\([0-9]*\|null\).*/\1/p')
  if [ "$rust_est" = "$mer_est" ] && [ "$rust_meas" = "$mer_meas" ]; then
    pass=$((pass + 1))
    printf 'ok %s context measured=%s estimated=%s\n' "$label" "$mer_meas" "$mer_est"
  else
    fail=$((fail + 1))
    printf 'FAIL %s context rust=(%s,%s) mercury=(%s,%s)\n' \
      "$label" "$rust_meas" "$rust_est" "$mer_meas" "$mer_est"
  fi
}

check_context success "$TMP/fixtures/success/home/.local/state/skein/threads/look/hello" \
  "$TMP/fixtures/success/home"
check_context tool "$TMP/fixtures/tool/home/.local/state/skein/threads/look/run-echo" \
  "$TMP/fixtures/tool/home"
check_context not-sent "$TMP/fixtures/not_sent/home/.local/state/skein/threads/look/hello" \
  "$TMP/fixtures/not_sent/home"

# Malformed JSON inside a validly hashed frame: both Rust and the experimental
# pipeline must reject it (Rust reports a damaged state; ATS emits an X stream).
BAD="$TMP/badjson"
mkdir -p "$BAD"
printf '%s' '{"at":1798500000000,"kind":"open","thread":"dddddddddddddddddddddddddddddddd","renderer":1,"unix_ms":1798500000000,"role":"look","version":"0.3.1"}' > "$BAD/open.json"
printf '%s' '{"at":1798500000001,"kind":"terms","folder":"/tmp","system":"Be brief.","reads":[],"delegation":"selective","route":{"name":"mock","base_url":"http://127.0.0.1:9/v1","model":"mock","billing":"local","settings":{}}}' > "$BAD/terms.json"
printf '%s' '{"at":1798500000002,"kind":"say","text":' > "$BAD/bad.json"
mkdir -p "$BAD/thread"
prev=0000000000000000000000000000000000000000000000000000000000000000
prev=$(sh "$ROOT/tests/make_log.sh" "$BAD/thread/journal.hlog" 1 "$prev" "$BAD/open.json")
prev=$(sh "$ROOT/tests/make_log.sh" "$BAD/thread/journal.hlog" 2 "$prev" "$BAD/terms.json")
sh "$ROOT/tests/make_log.sh" "$BAD/thread/journal.hlog" 3 "$prev" "$BAD/bad.json" >/dev/null
if (cd "$ROOT" && HOME="$TMP/fixtures/success/home" "$RUST" show -j "$BAD/thread" | grep -q '"state":"damaged"'); then
  pass=$((pass + 1))
  printf 'ok malformed-json rust damaged\n'
else
  fail=$((fail + 1)); printf 'FAIL malformed-json rust did not report damaged\n'
fi
if "$ATS" journal-stream "$BAD/thread" "$BAD/bad.ipc" >/dev/null 2>&1; then
  if head -1 "$BAD/bad.ipc" | grep -q '^SKIPC1$' && \
     grep -q '^F 1 ' "$BAD/bad.ipc" && grep -q '^F 2 ' "$BAD/bad.ipc" && \
     grep -q '^T corrupt ' "$BAD/bad.ipc" && grep -q '^Z$' "$BAD/bad.ipc" && \
     ! grep -q '^X ' "$BAD/bad.ipc"; then
    pass=$((pass + 1)); printf 'ok malformed-json ATS corrupt tail stream\n'
  else
    fail=$((fail + 1)); printf 'FAIL malformed-json ATS stream missing corrupt prefix/tail\n'
  fi
else
  fail=$((fail + 1)); printf 'FAIL malformed-json ATS rejected stream\n'
fi
if "$MER" events "$BAD/bad.ipc" > "$BAD/bad.mer.events"; then
  (cd "$ROOT" && HOME="$TMP/fixtures/success/home" "$RUST" show -j "$BAD/thread" 2>/dev/null) \
    | grep -v '"event":"state"' > "$BAD/bad.rust.events" || true
  check_same "malformed-json prefix events" "$BAD/bad.rust.events" "$BAD/bad.mer.events"
else
  fail=$((fail + 1)); printf 'FAIL malformed-json Mercury failed on corrupt tail\n'
fi

# Recovery: torn tail becomes clean; corrupt log is refused and unchanged.
cp -R "$TMP/synthetic/home/.local/state/skein/threads/look/torn-tail" "$TMP/recover-torn"
"$ATS" journal-recover "$TMP/recover-torn"
if "$ATS" frame-check "$TMP/recover-torn/journal.hlog" v2 | grep -q '^tail clean '; then
  pass=$((pass + 1)); printf 'ok recover torn tail\n'
else
  fail=$((fail + 1)); printf 'FAIL recover torn tail\n'
fi
cp -R "$TMP/synthetic/home/.local/state/skein/threads/look/corrupt-frame" "$TMP/recover-corrupt"
before=$(shasum -a 256 "$TMP/recover-corrupt/journal.hlog" | cut -d' ' -f1)
if "$ATS" journal-recover "$TMP/recover-corrupt" >/dev/null 2>&1; then
  fail=$((fail + 1)); printf 'FAIL recover accepted corrupt log\n'
else
  after=$(shasum -a 256 "$TMP/recover-corrupt/journal.hlog" | cut -d' ' -f1)
  if [ "$before" = "$after" ]; then
    pass=$((pass + 1)); printf 'ok recover refused corrupt log unchanged\n'
  else
    fail=$((fail + 1)); printf 'FAIL recover modified corrupt log\n'
  fi
fi

printf 'differential: %d passed, %d failed\n' "$pass" "$fail"
test "$fail" -eq 0
