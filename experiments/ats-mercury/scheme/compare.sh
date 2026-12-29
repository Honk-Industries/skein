#!/bin/sh
# Differential comparison and metrics for the Chez Scheme reference implementation.
# Usage: compare.sh [RUST_SKEIN]
# Writes metrics.md next to this script. Rerunnable when ATS/Mercury binaries appear.
set -eu

HERE=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
ROOT=$(CDPATH= cd -- "$HERE/.." && pwd)
RUST_ROOT=$(CDPATH= cd -- "$ROOT/../.." && pwd)
RUST_SKEIN=${1:-${RUST_SKEIN:-$RUST_ROOT/target/debug/skein}}
ATS=${ATS:-"$ROOT/build/skein-ats"}
MER=${MER:-"$ROOT/mercury/skein_mercury"}
METRICS="$HERE/metrics.md"

TMP=$(mktemp -d "${TMPDIR:-/tmp}/skein-scheme-compare.XXXXXX")
trap 'rm -rf "$TMP"' EXIT

measure_start=$(date -u '+%Y-%m-%dT%H:%M:%SZ')
measure_start_epoch=$(date +%s)
IMPL_STARTED=$(TZ=UTC stat -f "%SB" -t "%Y-%m-%dT%H:%M:%SZ" "$HERE" 2>/dev/null || printf 'unavailable')

printf 'Generating fixtures...\n'
if [ -x "$RUST_SKEIN" ]; then
  sh "$ROOT/tests/make_fixtures.sh" "$TMP/fixtures" "$RUST_SKEIN" >/dev/null
else
  printf 'Rust reference binary unavailable: %s\n' "$RUST_SKEIN"
fi
sh "$ROOT/tests/make_synthetic.sh" "$TMP/synthetic" >/dev/null

mkdir -p "$TMP/ipc" "$TMP/events"
THREADS="$TMP/threads.tsv"
: > "$THREADS"
idx=0
add_threads() {
  base=$1
  home_root=$2
  for home in "$home_root"/home; do
    [ -d "$home" ] || continue
    for dir in "$home"/.local/state/skein/threads/look/*; do
      [ -d "$dir" ] || continue
      idx=$((idx + 1))
      label="$base-$(basename "$dir")"
      # Keep labels unique when fixture and synthetic both use hello/run-echo.
      label="$label-$idx"
      printf '%s\t%s\t%s\t%s\n' "$label" "$home" "$dir" "$base" >> "$THREADS"
    done
  done
}
if [ -d "$TMP/fixtures" ]; then
  add_threads fixture-not_sent "$TMP/fixtures/not_sent"
  add_threads fixture-success "$TMP/fixtures/success"
  add_threads fixture-tool "$TMP/fixtures/tool"
fi
add_threads synthetic "$TMP/synthetic"

IPC_METHOD="skein-ats journal-stream"
if [ ! -x "$ATS" ]; then
  IPC_METHOD="Scheme tests/journal2ipc.scm (skein-ats not built)"
fi
while IFS='	' read -r label home dir kind; do
  ipc="$TMP/ipc/$label.ipc"
  if [ -x "$ATS" ]; then
    "$ATS" journal-stream "$dir" "$ipc"
  else
    (cd "$HERE" && scheme-script tests/journal2ipc.scm "$dir/journal.hlog" "$dir") > "$ipc"
  fi
done < "$THREADS"

# ---- correctness: events -------------------------------------------------
scheme_pass=0
scheme_fail=0
mer_pass=0
mer_fail=0
rust_available=0
mer_available=0
[ -x "$RUST_SKEIN" ] && rust_available=1
[ -x "$MER" ] && mer_available=1
DIFFS="$TMP/diffs.txt"
: > "$DIFFS"

while IFS='	' read -r label home dir kind; do
  ipc="$TMP/ipc/$label.ipc"
  rust_out="$TMP/events/$label.rust"
  scheme_out="$TMP/events/$label.scheme"
  mer_out="$TMP/events/$label.mer"
  (cd "$HERE" && ./skein-scheme events "$ipc") > "$scheme_out" 2>"$scheme_out.err" || true
  if [ "$rust_available" -eq 1 ]; then
    (cd "$HERE" && HOME="$home" "$RUST_SKEIN" show -j "$dir" 2>/dev/null) \
      | grep -v '"event":"state"' > "$rust_out" || true
    if diff -u "$rust_out" "$scheme_out" > "$TMP/diff.txt"; then
      scheme_pass=$((scheme_pass + 1))
    else
      scheme_fail=$((scheme_fail + 1))
      {
        printf '### %s (Scheme vs Rust)\n' "$label"
        sed "s|$TMP|TMP|g" "$TMP/diff.txt" | head -20
        printf '\n'
      } >> "$DIFFS"
    fi
  fi
  if [ "$mer_available" -eq 1 ]; then
    "$MER" events "$ipc" > "$mer_out" 2>"$mer_out.err" || true
    if [ "$rust_available" -eq 1 ]; then
      reference="$rust_out"
    else
      reference="$scheme_out"
    fi
    if diff -u "$reference" "$mer_out" > "$TMP/diff-mer.txt"; then
      mer_pass=$((mer_pass + 1))
    else
      mer_fail=$((mer_fail + 1))
      {
        printf '### %s (Mercury vs reference)\n' "$label"
        sed "s|$TMP|TMP|g" "$TMP/diff-mer.txt" | head -20
        printf '\n'
      } >> "$DIFFS"
    fi
  fi
done < "$THREADS"

# ---- request SHA checks on Rust-generated fixtures ----------------------
req_checked=0
req_fail=0
mer_req_checked=0
mer_req_fail=0
mer_req_attempts=0
mer_req_unavailable=0
if [ "$rust_available" -eq 1 ]; then
  while IFS='	' read -r label home dir kind; do
    case "$kind" in fixture-*) ;; *) continue ;; esac
    ipc="$TMP/ipc/$label.ipc"
    (cd "$HERE" && scheme-script tests/list_intents.scm "$ipc") > "$TMP/intents.txt"
    while read -r index recorded; do
      [ -n "$index" ] || continue
      body="$TMP/body.$label.$index"
      (cd "$HERE" && ./skein-scheme request "$ipc" "$index") > "$body" 2>/dev/null || true
      got=$(shasum -a 256 "$body" | cut -d' ' -f1)
      req_checked=$((req_checked + 1))
      if [ "$got" != "$recorded" ]; then
        req_fail=$((req_fail + 1))
        printf 'request SHA mismatch %s record %s expected %s got %s\n' \
          "$label" "$index" "$recorded" "$got" >> "$DIFFS"
      fi
      if [ "$mer_available" -eq 1 ]; then
        mer_req_attempts=$((mer_req_attempts + 1))
        if "$MER" request "$ipc" "$index" > "$body.mer" 2>/dev/null; then
          mgot=$(shasum -a 256 "$body.mer" | cut -d' ' -f1)
          mer_req_checked=$((mer_req_checked + 1))
          if [ "$mgot" != "$recorded" ]; then
            mer_req_fail=$((mer_req_fail + 1))
            printf 'Mercury request SHA mismatch %s record %s expected %s got %s\n' \
              "$label" "$index" "$recorded" "$mgot" >> "$DIFFS"
          fi
        else
          mer_req_unavailable=1
        fi
      fi
    done < "$TMP/intents.txt"
  done < "$THREADS"
fi

# ---- source lines --------------------------------------------------------
scheme_runtime_files="util.scm ipc.scm money.scm accounting.scm journal.scm context.scm events.scm request.scm main.scm"
scheme_test_files="tests/test.scm tests/journal2ipc.scm tests/list_intents.scm tests/run.sh compare.sh"
scheme_lines=0
for f in $scheme_runtime_files; do
  n=$(wc -l < "$HERE/$f" | tr -d ' ')
  scheme_lines=$((scheme_lines + n))
done
scheme_test_lines=0
for f in $scheme_test_files; do
  n=$(wc -l < "$HERE/$f" | tr -d ' ')
  scheme_test_lines=$((scheme_test_lines + n))
done
mer_lines=0
if ls "$ROOT"/mercury/*.m >/dev/null 2>&1; then
  mer_lines=$(wc -l "$ROOT"/mercury/*.m | tail -1 | awk '{print $1}')
fi
rust_files="$RUST_ROOT/src/journal.rs $RUST_ROOT/src/events.rs $RUST_ROOT/src/money.rs $RUST_ROOT/src/accounting.rs $RUST_ROOT/src/context_usage.rs $RUST_ROOT/shared/src/context.rs $RUST_ROOT/src/provider/chat.rs $RUST_ROOT/src/provider/mod.rs $RUST_ROOT/src/prompts/runtime.rs $RUST_ROOT/src/prompts/historical.rs $RUST_ROOT/docs/json.md"
rust_lines=0
for f in $rust_files; do
  if [ -f "$f" ]; then
    n=$(wc -l < "$f" | tr -d ' ')
    rust_lines=$((rust_lines + n))
  fi
done

# ---- throughput and peak memory -----------------------------------------
total_records=0
total_ipc_bytes=0
total_journal_bytes=0
while IFS='	' read -r label home dir kind; do
  ipc="$TMP/ipc/$label.ipc"
  r=$(grep -c '^F ' "$ipc" || true)
  total_records=$((total_records + r))
  b=$(wc -c < "$ipc" | tr -d ' ')
  total_ipc_bytes=$((total_ipc_bytes + b))
  jb=$(wc -c < "$dir/journal.hlog" | tr -d ' ')
  total_journal_bytes=$((total_journal_bytes + jb))
done < "$THREADS"

measure_impl() {
  impl=$1
  mode=$2
  case "$mode" in
    rust) input_bytes=$total_journal_bytes ;;
    *) input_bytes=$total_ipc_bytes ;;
  esac
  script="$TMP/run.$impl.sh"
  : > "$script"
  while IFS='	' read -r label home dir kind; do
    ipc="$TMP/ipc/$label.ipc"
    case "$mode" in
      rust)
        printf "env HOME='%s' '%s' show -j '%s' >/dev/null 2>&1 || true\n" \
          "$home" "$RUST_SKEIN" "$dir" >> "$script"
        ;;
      scheme)
        printf "'%s/skein-scheme' events '%s' >/dev/null 2>&1 || true\n" \
          "$HERE" "$ipc" >> "$script"
        ;;
      mercury)
        printf "'%s' events '%s' >/dev/null 2>&1 || true\n" \
          "$MER" "$ipc" >> "$script"
        ;;
    esac
  done < "$THREADS"
  tfile="$TMP/time.$impl"
  start_ts=$(date -u '+%Y-%m-%dT%H:%M:%SZ')
  start_epoch=$(date +%s)
  /usr/bin/time -l sh "$script" 2>"$tfile" || true
  end_ts=$(date -u '+%Y-%m-%dT%H:%M:%SZ')
  end_epoch=$(date +%s)
  real=$(awk '$2=="real"{print $1; exit}' "$tfile")
  user=$(awk '$2=="real"{print $3; exit}' "$tfile")
  sys=$(awk '$2=="real"{print $5; exit}' "$tfile")
  rss=$(awk '/maximum resident set size/{print $1; exit}' "$tfile")
  awk -v impl="$impl" -v records="$total_records" -v bytes="$input_bytes" \
      -v start="$start_ts" -v end="$end_ts" \
      -v se="$start_epoch" -v ee="$end_epoch" \
      -v real="${real:-0}" -v user="${user:-0}" -v sys="${sys:-0}" \
      -v rss="${rss:-0}" '
    BEGIN {
      dur = real;
      rec_rate = (dur > 0) ? records / dur : 0;
      byte_rate = (dur > 0) ? bytes / dur : 0;
      printf "%s\treal=%.3f\tuser=%.3f\tsys=%.3f\tmaxrss_bytes=%.0f\trecords_per_s=%.2f\tbytes_per_s=%.2f\tstart=%s\tend=%s\telapsed_s=%.0f\n", impl, real, user, sys, rss, rec_rate, byte_rate, start, end, (ee - se)
    }'
}

printf 'Measuring implementations...\n'
if [ "$rust_available" -eq 1 ]; then
  measure_impl rust rust > "$TMP/perf.rust"
fi
measure_impl scheme scheme > "$TMP/perf.scheme"
if [ "$mer_available" -eq 1 ]; then
  measure_impl mercury mercury > "$TMP/perf.mercury"
fi

# ---- startup latency -----------------------------------------------------
printf 'SKIPC1\nT clean 0\nZ\n' > "$TMP/minimal.ipc"
measure_startup() {
  impl=$1
  command=$2
  tfile="$TMP/startup.$impl.time"
  : > "$tfile"
  /usr/bin/time -p sh -c "i=0; while [ \$i -lt 10 ]; do $command; i=\$((i+1)); done" >/dev/null 2>"$tfile" || true
  real=$(awk '$1=="real"{sum += $2} END{print sum}' "$tfile")
  awk -v impl="$impl" -v real="$real" 'BEGIN{printf "%s\tavg_ms=%.2f\n", impl, (real / 10) * 1000}'
}
: > "$TMP/startup.scheme.time"
measure_startup scheme "'$HERE/skein-scheme' events '$TMP/minimal.ipc' >/dev/null 2>&1" > "$TMP/startup.out.scheme"
if [ "$mer_available" -eq 1 ]; then
  : > "$TMP/startup.mercury.time"
  measure_startup mercury "'$MER' events '$TMP/minimal.ipc' >/dev/null 2>&1" > "$TMP/startup.out.mercury"
fi
if [ "$rust_available" -eq 1 ]; then
  s_label=""
  s_home=""
  s_dir=""
  while IFS='	' read -r l h d k; do
    if [ "$k" = "synthetic" ]; then
      s_label=$l
      s_home=$h
      s_dir=$d
      break
    fi
  done < "$THREADS"
  if [ -n "$s_dir" ]; then
    : > "$TMP/startup.rust.time"
    measure_startup rust "env HOME='$s_home' '$RUST_SKEIN' show -j '$s_dir' >/dev/null 2>&1" > "$TMP/startup.out.rust"
  fi
fi

measure_end=$(date -u '+%Y-%m-%dT%H:%M:%SZ')
measure_end_epoch=$(date +%s)
measure_elapsed=$((measure_end_epoch - measure_start_epoch))

# ---- write metrics.md ----------------------------------------------------
{
  printf '# Chez Scheme reference implementation metrics\n\n'
  printf 'Generated by `scheme/compare.sh` on %s.\n\n' "$measure_end"
  printf '## Methodology\n\n'
  printf -- '- Fixtures: Rust `tests/make_fixtures.sh` (mock HTTP server and dead port) when the Rust binary is available, plus `tests/make_synthetic.sh`.\n'
  printf -- '- IPC input: %s.\n' "$IPC_METHOD"
  printf -- '- Correctness: Rust `skein show -j` event lines (excluding the final `state` line) compared by `diff -u` with `skein-scheme events`; Mercury compared when built.\n'
  printf -- '- Request reconstruction: external `shasum -a 256` of `skein-scheme request <ipc> <record-index>` compared with the recorded `request_sha256` in Rust-generated fixtures.\n'
  printf -- '- Execution time, throughput and peak memory: `/usr/bin/time -l` around one shell loop over all threads; throughput uses total F-frame records and input bytes (journal bytes for Rust, IPC bytes for Scheme/Mercury); peak memory is the maximum reported `maximum resident set size` in bytes.\n'
  printf -- '- Startup latency: average wall time of 10 invocations on a minimal `SKIPC1` stream (`T clean 0`, `Z`) for Scheme/Mercury, and on the smallest synthetic thread for Rust.\n'
  printf -- '- Source lines: `wc -l` over the listed files.\n'
  printf -- '- Model expenditure: unavailable. The session harness does not report token counts or model expenditure; no figures are invented.\n\n'
  printf '## Environment\n\n'
  printf -- '- Date (UTC): %s\n' "$measure_end"
  printf -- '- Chez Scheme: %s\n' "$(chez --version 2>/dev/null | head -1 || printf 'Chez Scheme (scheme-script present)')"
  printf -- '- Rust reference: %s (%s)\n' "$RUST_SKEIN" "$(if [ "$rust_available" -eq 1 ]; then printf 'available'; else printf 'unavailable'; fi)"
  printf -- '- ATS binary: %s (%s)\n' "$ATS" "$(if [ -x "$ATS" ]; then printf 'available'; else printf 'unavailable'; fi)"
  printf -- '- Mercury binary: %s (%s)\n' "$MER" "$(if [ "$mer_available" -eq 1 ]; then printf 'available'; else printf 'unavailable'; fi)"
  printf -- '- Implementation directory started (UTC): %s\n' "$IMPL_STARTED"
  printf -- '- Measurement started (UTC): %s\n' "$measure_start"
  printf -- '- Measurement ended (UTC): %s (elapsed %ss)\n\n' "$measure_end" "$measure_elapsed"

  printf '## Source lines (`wc -l`)\n\n'
  printf -- '- Scheme runtime (util, ipc, money, accounting, journal, context, events, request, main): %s\n' "$scheme_lines"
  printf -- '- Scheme tests and comparison tooling: %s\n' "$scheme_test_lines"
  printf -- '- Scheme total: %s\n' "$((scheme_lines + scheme_test_lines))"
  printf -- '- Mercury `.m` files currently present (partial experiment runtime): %s\n' "$mer_lines"
  printf -- '- Rust reference files read for behaviour: %s\n\n' "$rust_lines"

  printf '## Correctness (events)\n\n'
  if [ "$rust_available" -eq 1 ]; then
    printf -- '- Scheme vs Rust: %d passed, %d failed\n' "$scheme_pass" "$scheme_fail"
  else
    printf -- '- Scheme vs Rust: unavailable (Rust binary missing)\n'
  fi
  if [ "$mer_available" -eq 1 ]; then
    printf -- '- Mercury vs reference: %d passed, %d failed\n' "$mer_pass" "$mer_fail"
  else
    printf -- '- Mercury vs reference: unavailable (Mercury binary not built)\n'
  fi
  printf -- '- Request SHA-256 (Scheme): %d checked, %d failed\n' "$req_checked" "$req_fail"
  if [ "$mer_available" -eq 1 ] && [ "$mer_req_unavailable" -eq 0 ]; then
    printf -- '- Request SHA-256 (Mercury): %d checked, %d failed\n' "$mer_req_checked" "$mer_req_fail"
  elif [ "$mer_available" -eq 1 ]; then
    printf -- '- Request SHA-256 (Mercury): unavailable (Mercury request command failed or is unsupported; %d of %d attempts succeeded)\n' "$mer_req_checked" "$mer_req_attempts"
  else
    printf -- '- Request SHA-256 (Mercury): unavailable (Mercury binary not built)\n'
  fi
  printf '\n'
  if [ -s "$DIFFS" ]; then
    printf '### Correctness differences\n\n```diff\n'
    cat "$DIFFS"
    printf '```\n\n'
  else
    printf 'No correctness differences were recorded.\n\n'
  fi

  printf '## Performance (all threads)\n\n'
  printf 'Total F-frame records: %s. Input bytes: Rust journal %s; IPC %s.\n\n' \
    "$total_records" "$total_journal_bytes" "$total_ipc_bytes"
  printf '```\n'
  [ -f "$TMP/perf.rust" ] && cat "$TMP/perf.rust"
  cat "$TMP/perf.scheme"
  [ -f "$TMP/perf.mercury" ] && cat "$TMP/perf.mercury"
  printf '```\n\n'

  printf '## Startup latency\n\n'
  printf '```\n'
  [ -f "$TMP/startup.out.rust" ] && cat "$TMP/startup.out.rust"
  cat "$TMP/startup.out.scheme"
  [ -f "$TMP/startup.out.mercury" ] && cat "$TMP/startup.out.mercury"
  printf '```\n\n'

  printf '## Implementation elapsed time\n\n'
  printf -- '- Scheme implementation directory birth timestamp (UTC): %s\n' "$IMPL_STARTED"
  printf -- '- Metrics run ended (UTC): %s\n' "$measure_end"
  printf -- '- Measurement elapsed: %ss\n\n' "$measure_elapsed"

  printf '## Model expenditure\n\n'
  printf 'Unavailable. The session harness does not report token counts or model expenditure; this run records no invented values.\n\n'

  printf '## Scope and limitations\n\n'
  printf -- '- Request reconstruction supports Chat Completions API requests with `prompt_version: 2`. Historical `prompt_version: 1`, Responses API and Claude Code request bodies fail with explicit errors.\n'
  printf -- '- User-requested subagent result blocks appended to a `Say` turn are not reconstructed; the request command reports an explicit unsupported-feature error rather than emitting an inexact body.\n'
  printf -- '- Events follow the Rust reference source used by the comparison run, including the `why` field on `lost` events and its payer wording. If compared with a Rust binary built before that field was added, `lost` lines differ only by that field.\n'
  printf -- '- `show` emits events plus a state line derived from IPC records; directory/config-dependent fields (`name`, `new_price`, `new_route`, `context_limit`, `waiting`, `resume_command`) are left empty/null rather than fabricated.\n'
  printf -- '- The Scheme implementation never shells out to other languages at runtime; external `shasum` and `journal2ipc` test helpers are used only by the test/comparison harness.\n'
} > "$METRICS"

printf 'Scheme events: %d passed, %d failed\n' "$scheme_pass" "$scheme_fail"
printf 'Mercury events: %s\n' "$(if [ "$mer_available" -eq 1 ]; then printf '%d passed, %d failed' "$mer_pass" "$mer_fail"; else printf 'unavailable'; fi)"
printf 'Scheme request SHA: %d checked, %d failed\n' "$req_checked" "$req_fail"
printf 'Wrote %s\n' "$METRICS"

test "$scheme_fail" -eq 0
test "$req_fail" -eq 0
