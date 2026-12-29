#!/bin/sh
# Build synthetic journal v2 fixtures for differential and adversarial tests.
# Usage: make_synthetic.sh OUTDIR
set -eu

OUT=$1
HERE=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
MAKE_LOG="$HERE/make_log.sh"
GENESIS=0000000000000000000000000000000000000000000000000000000000000000
rm -rf "$OUT"
HOME_DIR="$OUT/home"
THREADS="$HOME_DIR/.local/state/skein/threads/look"
mkdir -p "$THREADS" "$HOME_DIR/.config/skein/routes" "$HOME_DIR/.config/skein/roles" "$HOME_DIR/work"
printf '%s\n' '{"base_url":"http://127.0.0.1:9/v1","model":"mock","billing":"metered"}' > "$HOME_DIR/.config/skein/routes/mock.json"
printf '%s\n' '{"routes":["mock"],"system_prompt":"Be brief."}' > "$HOME_DIR/.config/skein/roles/look.json"
TMP="$OUT/payload"
mkdir -p "$TMP"

# new_thread NAME ID -> initializes log, prints directory
new_thread() {
  name=$1
  id=$2
  dir="$THREADS/$name"
  mkdir -p "$dir"
  : > "$dir/journal.hlog"
  : > "$dir/writer.lock"
  printf '%s' "$dir"
}

# add DIR SEQ PREV PAYLOAD -> prints new sha
add() {
  dir=$1
  seq=$2
  prev=$3
  payload=$4
  printf '%s' "$payload" > "$TMP/payload.json"
  sh "$MAKE_LOG" "$dir/journal.hlog" "$seq" "$prev" "$TMP/payload.json"
}

open_record() {
  id=$1
  printf '{"at":1798500000000,"kind":"open","thread":"%s","renderer":1,"unix_ms":1798500000000,"role":"look","version":"0.3.1"}' "$id"
}

terms_record() {
  folder=$1
  printf '{"at":1798500000001,"kind":"terms","folder":"%s","system":"Be brief.","reads":[],"delegation":"selective","route":{"name":"mock","base_url":"http://127.0.0.1:9/v1","model":"mock","billing":"metered","settings":{}}}' "$folder"
}

model_intent() {
  id=$1
  printf '{"at":1798500000003,"kind":"intent","id":"%s","effect":{"effect":"model","api":"chat","base_url":"http://127.0.0.1:9/v1","billing":"metered","system":"Be brief.","params":{"model":"mock","prompt_version":2,"stream":false},"request_sha256":"a1d9567448b7ba7516df813bc436db41b5068769af9bcb8334b8bb773e3b297e","reserved":0}}' "$id"
}

# Build a complete thread from a sequence of records with unique IDs.
make_thread() {
  name=$1
  id=$2
  shift 2
  dir=$(new_thread "$name" "$id")
  prev=$GENESIS
  seq=1
  for payload in "$@"; do
    prev=$(add "$dir" "$seq" "$prev" "$payload")
    seq=$((seq + 1))
  done
  printf '%s\n' "$dir"
}

# 1. Settled, unknown and not-metered costs in one thread.
reply() {
  id=$1
  status=$2
  billing=$3
  text=$4
  printf '{"at":1798500000004,"kind":"receipt","id":"%s","duration_ms":5,"outcome":{"outcome":"model","status":"%s","http_status":200,"response_provider":"Mock","response_model":"mock","response_id":null,"prompt_tokens":10,"cached_tokens":2,"completion_tokens":3,"reasoning_tokens":null,"billing":%s,"text":"%s","tool_calls":[],"raw":"","error":null}}' "$id" "$status" "$billing" "$text"
}

settled='{"status":"settled","cost_picos":100000000}'
unknown='{"status":"unknown","reason":"missing_usage_object"}'
plan='{"status":"not_metered"}'
zero='{"status":"verified_zero","reason":"not_sent"}'
make_thread settled-unknown-plan 11111111111111111111111111111111 \
  "$(open_record 11111111111111111111111111111111)" \
  "$(terms_record /tmp)" \
  '{"at":1798500000002,"kind":"say","text":"hi","by":"owner","after":0}' \
  "$(model_intent s1)" "$(reply s1 completed "$settled" "one")" \
  "$(model_intent s2)" "$(reply s2 completed "$unknown" "two")" \
  "$(model_intent s3)" "$(reply s3 completed "$plan" "three")" >/dev/null

# 2. Missing receipt: outcome unknown, no automatic retry.
make_thread missing-receipt 22222222222222222222222222222222 \
  "$(open_record 22222222222222222222222222222222)" \
  "$(terms_record /tmp)" \
  '{"at":1798500000002,"kind":"say","text":"hi","by":"owner","after":0}' \
  "$(model_intent x1)" >/dev/null

# 3. not_sent reply: excluded from requests and turns.
make_thread not-sent-only 33333333333333333333333333333333 \
  "$(open_record 33333333333333333333333333333333)" \
  "$(terms_record /tmp)" \
  '{"at":1798500000002,"kind":"say","text":"hi","by":"owner","after":0}' \
  "$(model_intent n1)" "$(reply n1 not_sent "$zero" "")" >/dev/null

# 4. Tool intent, changed files, tool receipt.
tool_intent='{"at":1798500000003,"kind":"intent","id":"t1","effect":{"effect":"tool","id":"c1","type":"function","function":{"name":"exec","arguments":"{\"command\":\"echo hi\"}"}}}'
changed='{"at":1798500000004,"kind":"changed","id":"t1","files":[{"path":"out.txt","before":null,"after":{"blob":null,"len":2,"mode":420},"added":1,"removed":0,"patch":"+hi"}],"ignored":[],"lost":[]}'
tool_receipt='{"at":1798500000005,"kind":"receipt","id":"t1","duration_ms":7,"outcome":{"outcome":"tool","ran":true,"error":null,"content":"{\"output\":\"hi\\n\",\"exit_code\":0}","used":{"user_us":1000,"system_us":2000,"peak_rss_bytes":1234}}}'
make_thread tool-changed 44444444444444444444444444444444 \
  "$(open_record 44444444444444444444444444444444)" \
  "$(terms_record /tmp)" \
  '{"at":1798500000002,"kind":"say","text":"run","by":"owner","after":0}' \
  "$tool_intent" "$changed" "$tool_receipt" >/dev/null

# 5. Open question and valid answer.
ask='{"at":1798500000006,"kind":"ask","id":"q1","ask_kind":"permission","title":"Run command?","facts":[["command","rm x"]],"choices":[["Yes","run it"],["No","stop"]],"waits":"command"}'
answer='{"at":1798500000007,"kind":"answer","id":"q1","choice":0,"text":"Yes","granted":"exec"}'
make_thread ask-answered 55555555555555555555555555555555 \
  "$(open_record 55555555555555555555555555555555)" \
  "$(terms_record /tmp)" \
  "$ask" "$answer" >/dev/null

# 6. Invalid state transitions and malformed records.
make_thread bad-duplicate-intent 66666666666666666666666666666666 \
  "$(open_record 66666666666666666666666666666666)" \
  "$(terms_record /tmp)" \
  "$(model_intent d1)" "$(model_intent d1)" >/dev/null
make_thread bad-receipt-orphan 77777777777777777777777777777777 \
  "$(open_record 77777777777777777777777777777777)" \
  "$(terms_record /tmp)" \
  "$(reply o1 completed "$settled" "orphan")" >/dev/null
make_thread bad-second-open 88888888888888888888888888888888 \
  "$(open_record 88888888888888888888888888888888)" \
  "$(open_record 88888888888888888888888888888888)" >/dev/null
make_thread bad-answer-no-ask 99999999999999999999999999999999 \
  "$(open_record 99999999999999999999999999999999)" \
  "$answer" >/dev/null
make_thread bad-wrong-outcome aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa \
  "$(open_record aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa)" \
  "$(model_intent w1)" \
  '{"at":1798500000004,"kind":"receipt","id":"w1","duration_ms":1,"outcome":{"outcome":"tool","ran":true,"error":null,"content":"{}","used":null}}' >/dev/null
make_thread bad-thread-id bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb \
  '{"at":1798500000000,"kind":"open","thread":"not-a-thread-id","renderer":1,"unix_ms":1798500000000,"role":"look","version":"0.3.1"}' >/dev/null

# 7. Torn tail: copy the tool-changed thread and remove the last 5 bytes.
cp -R "$THREADS/tool-changed" "$THREADS/torn-tail"
size=$(wc -c < "$THREADS/torn-tail/journal.hlog" | tr -d ' ')
head -c $((size - 5)) "$THREADS/tool-changed/journal.hlog" > "$THREADS/torn-tail/journal.hlog"

# 8. Corrupt frame: flip one byte in the payload of a valid copy.
cp -R "$THREADS/tool-changed" "$THREADS/corrupt-frame"
dd if=/dev/zero of="$THREADS/corrupt-frame/journal.hlog" bs=1 seek=60 count=1 conv=notrunc 2>/dev/null

rm -rf "$TMP"
printf 'synthetic fixtures written to %s\n' "$OUT"
