#!/bin/sh
# Run Skein's mandatory verification suite.
#
# Usage: scripts/check.sh
# Exit status: 0 when every check passes; non-zero on the first failure.

set -eu

if [ "$#" -ne 0 ]; then
	printf 'usage: scripts/check.sh\n' >&2
	exit 2
fi

root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd -P)
cd "$root"

# Always build into this working tree, whatever CARGO_TARGET_DIR the environment names.
export CARGO_TARGET_DIR="$root/target"

command -v mandoc >/dev/null 2>&1 || {
	printf 'check.sh: mandoc is required to lint skein.1\n' >&2
	exit 1
}
command -v tmux >/dev/null 2>&1 || {
	printf 'check.sh: tmux is required for terminal application tests\n' >&2
	exit 1
}

# 1. Formatting, compiler warnings, dependency/SPDX policy, and manual page.
cargo fmt --all --check
cargo clippy --offline --locked --workspace --all-targets --all-features -- -D warnings
python3 -B scripts/check_deps.py
mandoc -T lint skein.1

# 2. Rust workspace tests: forbid ignored tests, require five core invariant tests
#    to exist by exact name, then run every test across all workspace members.
ignored=$(cargo test --offline --locked --workspace -- --ignored --list)
if printf '%s\n' "$ignored" | grep -q ': test$'; then
	printf 'check.sh: ignored tests are not allowed:\n' >&2
	printf '%s\n' "$ignored" | grep ': test$' >&2
	exit 1
fi

required_list=$(cargo test --offline --locked -p skein --test accounting_and_recovery -- --list)
for test_name in \
	pico_usd_amounts_are_exact_and_conserved \
	no_request_is_sent_without_user_input \
	disabled_storage_performs_no_io \
	invalid_settings_fail_closed \
	sigkill_at_every_step_is_recoverable
do
	if ! printf '%s\n' "$required_list" | grep -qx "${test_name}: test"; then
		printf 'check.sh: required test missing: %s\n' "$test_name" >&2
		exit 1
	fi
done

cargo test --offline --locked --workspace --no-fail-fast

# 3. Python unit tests: sign-in, dependency policy, and release safety.
python3 -B -W ignore -m unittest chatgpt-login/test_login.py
python3 -B -W ignore -m unittest scripts/test_deps.py
python3 -B -W ignore -m unittest scripts/test_release.py

# 4. Terminal application builds and suites.
cargo build --offline --release --locked
cargo build --offline --release --locked -p skein-app --features pretend --target-dir "$root/target/pretend"
python3 -B app/tests/check.py
python3 -B app/tests/real.py
