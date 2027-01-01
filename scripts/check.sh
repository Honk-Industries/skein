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

command -v python3 >/dev/null 2>&1 || {
	printf 'check.sh: python3 is required for the development tools\n' >&2
	exit 1
}
command -v mandoc >/dev/null 2>&1 || {
	printf 'check.sh: mandoc is required to lint skein.1\n' >&2
	exit 1
}
command -v tmux >/dev/null 2>&1 || {
	printf 'check.sh: tmux is required for terminal integration tests\n' >&2
	exit 1
}

# 1. Formatting, compiler warnings, dependency/SPDX policy, and manual page.
cargo fmt --all --check
cargo clippy --offline --locked --workspace --all-targets --all-features -- -D warnings
python3 -B scripts/check_deps.py
mandoc -T lint skein.1

# 2. Rust workspace tests: build fixture examples explicitly, forbid ignored tests,
#    require core invariant tests to exist by exact name, then run all workspace tests.
cargo build --offline --locked --examples

ignored=$(cargo test --offline --locked --workspace -- --ignored --list)
if printf '%s\n' "$ignored" | grep -q ': test$'; then
	printf 'check.sh: ignored tests are not allowed:\n' >&2
	printf '%s\n' "$ignored" | grep ': test$' >&2
	exit 1
fi

access_list=$(cargo test --offline --locked -p skein --test access -- --list)
for test_name in access_diff_does_not_report_lower_limits_as_increases access_diff_names_every_field_that_grants_access pending_command_never_runs_after_any_access_increase; do
	if ! printf '%s\n' "$access_list" | grep -qx "${test_name}: test"; then
		printf 'check.sh: required access comparison test missing: %s\n' "$test_name" >&2
		exit 1
	fi
done
unsupported_list=$(cargo test --offline --locked -p skein --test unsupported_formats -- --list)
for test in \
	commands_reject_a_thread_in_an_unsupported_format_and_leave_its_files_unchanged \
	thread_of_version_0_6_0_stays_readable_and_rebuilds_its_requests; do
	if ! printf '%s\n' "$unsupported_list" | grep -qx "$test: test"; then
		printf 'check.sh: required stored format test missing: %s\n' "$test" >&2
		exit 1
	fi
done

required_list=$(cargo test --offline --locked -p skein --test accounting_and_recovery -- --list)
for test_name in \
	pico_usd_amounts_are_exact_and_conserved \
	no_request_is_sent_without_user_input \
	invalid_settings_fail_closed \
	sigkill_at_every_step_is_recoverable
do
	if ! printf '%s\n' "$required_list" | grep -qx "${test_name}: test"; then
		printf 'check.sh: required test missing: %s\n' "$test_name" >&2
		exit 1
	fi
done

cargo test --offline --locked --workspace --no-fail-fast

# 3. Python unit tests: dependency policy and release safety.
python3 -B -W ignore -m unittest scripts/test_deps.py
python3 -B -W ignore -m unittest scripts/test_release.py

# 4. Release binaries and focused real-terminal integration tests.
cargo build --offline --release --locked
python3 -B -W ignore -m unittest scripts/test_terminal.py
