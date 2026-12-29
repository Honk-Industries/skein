#!/bin/sh
# Run the Chez Scheme unit tests and verify request SHA-256 against Rust fixtures.
set -eu
HERE=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
SCHEME_DIR=$(CDPATH= cd -- "$HERE/.." && pwd)
RUST_SKEIN=${RUST_SKEIN:-/Users/sein/Code/honk-industries/skein/target/debug/skein}

cd "$SCHEME_DIR"
scheme-script tests/test.scm

if [ ! -x "$RUST_SKEIN" ]; then
  printf 'skip Rust fixture SHA checks: %s is not executable\n' "$RUST_SKEIN"
  exit 0
fi

TMP=$(mktemp -d "${TMPDIR:-/tmp}/skein-scheme.XXXXXX")
trap 'rm -rf "$TMP"' EXIT
sh ../tests/make_fixtures.sh "$TMP/fixtures" "$RUST_SKEIN" >/dev/null

checked=0
failed=0
for home in "$TMP/fixtures/not_sent/home" "$TMP/fixtures/success/home" "$TMP/fixtures/tool/home"; do
  for dir in "$home"/.local/state/skein/threads/look/*; do
    [ -d "$dir" ] || continue
    label=$(basename "$(dirname "$home")")-$(basename "$dir")
    scheme-script tests/journal2ipc.scm "$dir/journal.hlog" "$dir" > "$TMP/$label.ipc"
    scheme-script tests/list_intents.scm "$TMP/$label.ipc" > "$TMP/$label.intents"
    while read -r index recorded; do
      [ -n "$index" ] || continue
      ./skein-scheme request "$TMP/$label.ipc" "$index" > "$TMP/$label.$index.body"
      got=$(shasum -a 256 "$TMP/$label.$index.body" | cut -d' ' -f1)
      checked=$((checked + 1))
      if [ "$got" = "$recorded" ]; then
        printf 'ok request %s record %s %s\n' "$label" "$index" "$got"
      else
        failed=$((failed + 1))
        printf 'FAIL request %s record %s: expected %s got %s\n' \
          "$label" "$index" "$recorded" "$got"
      fi
    done < "$TMP/$label.intents"
  done
done

printf 'request SHA checks: %d checked, %d failed\n' "$checked" "$failed"
test "$failed" -eq 0
