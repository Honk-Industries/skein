#!/bin/sh
# Measure real `skein` and `skein-app` CPU usage, wakeups, memory footprint,
# typing overhead, and CLI startup latency using standard system utilities
# (`tmux`, `pgrep`, `top`, `/usr/bin/time`).
#
# Usage: sh scripts/measure.sh [SECONDS]
# Default sampling window per scenario is 10 seconds.

set -eu

seconds="${1:-10}"
case "$seconds" in
	''|*[!0-9]*)
		printf 'usage: sh scripts/measure.sh [SECONDS]\n' >&2
		exit 2
		;;
esac

root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd -P)
skein="$root/target/release/skein"
skein_app="$root/target/release/skein-app"

if [ ! -x "$skein" ] || [ ! -x "$skein_app" ]; then
	printf 'measure.sh: build release binaries first: cargo build --offline --release --locked\n' >&2
	exit 1
fi
command -v tmux >/dev/null 2>&1 || {
	printf 'measure.sh: tmux is required\n' >&2
	exit 1
}

home=$(cd "$(mktemp -d "${TMPDIR:-/tmp}/skein-measure-XXXXXX")" && pwd -P)
sock="skm-$$"
cleanup() {
	tmux -L "$sock" kill-server >/dev/null 2>&1 || true
	rm -rf "$home"
}
trap cleanup EXIT
trap 'cleanup; exit 130' INT
trap 'cleanup; exit 143' TERM

mkdir -p "$home/work/.git" "$home/.config/skein/roles" "$home/.config/skein/routes"
printf '{"base_url":"http://127.0.0.1:9/v1","model":"mock","billing":"local"}\n' \
	>"$home/.config/skein/routes/mock.json"
printf '{"routes":["mock"],"view":{"read":["."]}}\n' \
	>"$home/.config/skein/roles/look.json"

sample_app() {
	label="$1"
	goose="$2"
	type_text="$3"
	printf '=== %s (%ss) ===\n' "$label" "$seconds"
	HOME="$home" TMPDIR="$home" SKEIN_BELL=0 SKEIN_GOOSE="$goose" TERM=xterm-256color \
		tmux -L "$sock" -f /dev/null new-session -d -s m -x 100 -y 30 \
		-c "$home/work" "$skein_app"
	sleep 1
	pane_pid=$(tmux -L "$sock" display -p -t m '#{pane_pid}')
	app_pid=$(pgrep -P "$pane_pid" 2>/dev/null | head -n 1 || true)
	if [ -z "$app_pid" ]; then
		app_pid="$pane_pid"
	fi
	if [ -n "$type_text" ]; then
		tmux -L "$sock" send-keys -t m -l -- "$type_text"
	fi
	if [ "$(uname -s)" = "Darwin" ]; then
		top -l 2 -s "$seconds" -pid "$app_pid" -stats pid,command,cpu,idlew,mem | tail -n 3
	else
		sleep "$seconds"
		ps -p "$app_pid" -o pid=,comm=,%cpu=,rss=
	fi
	tmux -L "$sock" kill-server >/dev/null 2>&1 || true
}

sample_app "idle start screen (goose off)" 0 ""
sample_app "opening screen (Gossamer awake)" 1 ""
sample_app "typing 27 characters" 0 "where is the journal locked"

printf '\n=== CLI startup (20 runs, /usr/bin/time -p) and peak RSS (/usr/bin/time -l) ===\n'
for sub in "-V" "list"; do
	printf -- '-- skein %s (20x) --\n' "$sub"
	/usr/bin/time -p sh -c '
		i=0
		while [ "$i" -lt 20 ]; do
			HOME="$1" "$2" "$3" >/dev/null
			i=$((i + 1))
		done
	' _ "$home" "$skein" "$sub" 2>&1 | sed 's/^/  /'
	HOME="$home" /usr/bin/time -l "$skein" "$sub" 2>&1 >/dev/null \
		| grep -E 'real|maximum resident|peak memory footprint' | sed 's/^/  /'
done
