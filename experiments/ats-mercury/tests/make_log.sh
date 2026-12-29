#!/bin/sh
# Append a HJNL2 frame to a log using the system SHA-256 tool.
# Usage: make_log.sh LOG SEQ PREV_SHA PAYLOAD_FILE
# Prints the new frame SHA to stdout.
set -eu
log=$1
seq=$2
prev=$3
payload=$4
len=$(wc -c < "$payload" | tr -d ' ')
sha=$({ printf 'HJNL2|%s|%s|' "$seq" "$prev"; cat "$payload"; } | shasum -a 256 | cut -d' ' -f1)
{
  printf 'HJNL2 %s %s %s %s\n' "$seq" "$len" "$prev" "$sha"
  cat "$payload"
  printf '\nEND %s\n' "$sha"
} >> "$log"
printf '%s\n' "$sha"
