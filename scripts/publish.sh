#!/bin/sh
# Verify, build reproducibly, tag, publish a GitHub release, and update the private Homebrew tap.
#
# Usage: scripts/publish.sh [--dry-run] [--upgrade] [--tap-repo OWNER/homebrew-NAME] [--notes TEXT]
# Exit status: 0 on success; 2 on invalid arguments; non-zero on any failed check or safety refusal.

set -eu

dry_run=0
upgrade=0
tap_repo="honk-industries/homebrew-tap"
notes=""

die() {
	printf 'publish: %s\n' "$*" >&2
	exit 1
}

usage_err() {
	printf 'publish: %s\n' "$*" >&2
	printf 'usage: scripts/publish.sh [--dry-run] [--upgrade] [--tap-repo OWNER/homebrew-NAME] [--notes TEXT]\n' >&2
	exit 2
}

while [ "$#" -gt 0 ]; do
	case "$1" in
		--dry-run)
			dry_run=1
			shift
			;;
		--upgrade)
			upgrade=1
			shift
			;;
		--tap-repo)
			[ "$#" -ge 2 ] || usage_err "--tap-repo requires a value"
			tap_repo="$2"
			shift 2
			;;
		--notes)
			[ "$#" -ge 2 ] || usage_err "--notes requires a value"
			notes="$2"
			shift 2
			;;
		-h|--help)
			printf 'usage: scripts/publish.sh [--dry-run] [--upgrade] [--tap-repo OWNER/homebrew-NAME] [--notes TEXT]\n'
			exit 0
			;;
		*)
			usage_err "unrecognized argument: $1"
			;;
	esac
done

# Derive Homebrew tap name and formula ref from `<owner>/homebrew-<name>`.
case "$tap_repo" in
	*/homebrew-*)
		owner="${tap_repo%%/homebrew-*}"
		short="${tap_repo#*/homebrew-}"
		case "$owner$short" in
			*/*|*[[:space:]]*|"")
				die "tap repository '$tap_repo' must have the form <owner>/homebrew-<name>"
				;;
		esac
		[ -n "$owner" ] && [ -n "$short" ] || die "tap repository '$tap_repo' must have the form <owner>/homebrew-<name>"
		tap_name="$owner/$short"
		formula_ref="$tap_name/skein"
		;;
	*)
		die "tap repository '$tap_repo' must have the form <owner>/homebrew-<name>"
		;;
esac

root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd -P)
cd "$root"

release_commit() {
	dir="$1"
	status=$(git -C "$dir" status --porcelain)
	if [ -n "$status" ]; then
		die "working tree is not clean; commit or stash changes first:
$status"
	fi
	branch=$(git -C "$dir" rev-parse --abbrev-ref HEAD)
	if [ "$branch" != "main" ]; then
		die "publish must run from branch 'main', not '$branch'"
	fi
	git -C "$dir" rev-parse HEAD
}

require_candidate() {
	dir="$1"
	expected="$2"
	actual=$(release_commit "$dir")
	if [ "$actual" != "$expected" ]; then
		die "main changed during verification of $expected. Restart verification."
	fi
}

verify_sha256sums_file() {
	sums_file="$1"
	target_name="$2"
	expected_digest="$3"
	label="$4"
	rc=0
	awk -v target="$target_name" -v expected="$expected_digest" '
		NF == 0 { next }
		{
			if (length($0) < 67 || substr($0, 65, 2) != "  ") { err = 10; exit 10 }
			digest = substr($0, 1, 64)
			name = substr($0, 67)
			if (digest !~ /^[0-9a-f]+$/ || name == "" || name ~ /[[:space:]]/) { err = 10; exit 10 }
			if ((name in seen) && seen[name] != digest) { err = 11; exit 11 }
			seen[name] = digest
		}
		END {
			if (err) { exit err }
			if (!(target in seen) || seen[target] != expected) { exit 12 }
		}
	' "$sums_file" || rc=$?
	case "$rc" in
		0) return 0 ;;
		10) die "$label contains a malformed SHA-256 entry" ;;
		11) die "$label contains conflicting digests" ;;
		12) die "$label does not match rebuilt archive ($expected_digest)" ;;
		*) die "could not verify $label" ;;
	esac
}

ensure_tag() {
	tag_name="$1"
	target_commit="$2"
	ver="$3"
	has_local=0
	if git rev-parse -q --verify "refs/tags/$tag_name" >/dev/null 2>&1; then
		has_local=1
		local_commit=$(git rev-list -n 1 "$tag_name")
		if [ "$local_commit" != "$target_commit" ]; then
			die "local tag $tag_name points to $local_commit, not HEAD $target_commit; bump version first"
		fi
	fi

	remote_lines=$(git ls-remote --tags origin "refs/tags/$tag_name" "refs/tags/$tag_name^{}")
	remote_commit=$(printf '%s\n' "$remote_lines" | awk -v t="$tag_name" '
		$2 == "refs/tags/" t "^{}" { peeled = $1 }
		$2 == "refs/tags/" t { direct = $1 }
		END { print (peeled != "" ? peeled : direct) }
	')
	if [ -n "$remote_commit" ] && [ "$remote_commit" != "$target_commit" ]; then
		die "remote tag $tag_name points to $remote_commit, not HEAD $target_commit; bump version first"
	fi

	if [ "$has_local" -eq 0 ]; then
		if [ -n "$remote_commit" ]; then
			# Reuse the exact remote tag object on resume instead of minting a new annotated tag.
			git fetch origin "refs/tags/$tag_name:refs/tags/$tag_name"
		else
			git tag -a "$tag_name" -m "Skein $ver" "$target_commit"
		fi
	fi
	if [ -z "$remote_commit" ]; then
		git push origin "refs/tags/$tag_name"
	fi
}

ensure_release() {
	tag_name="$1"
	ver="$2"
	arch_path="$3"
	arch_name="$4"
	sums_path="$5"
	rel_notes="$6"
	work_room="$7"

	expected_sha=$(shasum -a 256 "$arch_path" | awk '{print $1}')
	verify_sha256sums_file "$sums_path" "$arch_name" "$expected_sha" "$sums_path"

	probe_out="$work_room/gh-view.out"
	probe_err="$work_room/gh-view.err"
	probe_rc=0
	gh release view "$tag_name" --json isDraft,assets >"$probe_out" 2>"$probe_err" || probe_rc=$?
	if [ "$probe_rc" -eq 0 ]; then
		# Existing release: verify it is published (not draft), complete, and byte-identical.
		python3 -B -c '
import json, sys
meta = json.load(open(sys.argv[1], encoding="utf-8"))
tag, arch = sys.argv[2], sys.argv[3]
if meta.get("isDraft"):
    sys.exit(f"publish: existing GitHub release {tag} is still a draft; delete or finish it before publishing")
names = {a.get("name") for a in meta.get("assets", []) if isinstance(a, dict)}
missing = sorted({arch, "SHA256SUMS"} - names)
if missing:
    sys.exit(f"publish: existing GitHub release {tag} is missing required asset(s): " + ", ".join(missing))
' "$probe_out" "$tag_name" "$arch_name"

		verify_dir="$work_room/verify-release"
		mkdir -p "$verify_dir"
		gh release download "$tag_name" --pattern "$arch_name" --pattern SHA256SUMS --dir "$verify_dir"
		verify_sha256sums_file "$verify_dir/SHA256SUMS" "$arch_name" "$expected_sha" "GitHub release $tag_name SHA256SUMS"
		downloaded_sha=$(shasum -a 256 "$verify_dir/$arch_name" | awk '{print $1}')
		if [ "$downloaded_sha" != "$expected_sha" ]; then
			die "existing GitHub release $tag_name archive SHA-256 ($downloaded_sha) does not match rebuilt archive ($expected_sha)"
		fi
		printf 'verified existing GitHub release %s assets and SHA-256 (%s); reusing for resume\n' "$tag_name" "$expected_sha"
		return 0
	fi

	detail=$(cat "$probe_err" "$probe_out")
	if ! printf '%s' "$detail" | grep -iqE 'release not found|404'; then
		die "could not inspect GitHub release $tag_name: ${detail:-gh exited $probe_rc}"
	fi
	if [ -z "$rel_notes" ]; then
		rel_notes="Skein $ver (Apple silicon macOS archive and SHA256SUMS)."
	fi
	gh release create "$tag_name" "$arch_path" "$sums_path" --title "Skein $ver" --notes "$rel_notes"
}

upgrade_homebrew() {
	ver="$1"
	# No global `brew update` runs, so unrelated formulae stay untouched.
	export HOMEBREW_NO_AUTO_UPDATE=1
	tap_repo_dir=$(brew --repository "$tap_name")
	if [ -d "$tap_repo_dir" ]; then
		git -C "$tap_repo_dir" pull --ff-only
	else
		brew tap "$tap_name"
	fi
	installed=$(brew list --versions "$formula_ref" 2>/dev/null || true)
	if [ -z "$installed" ]; then
		brew install "$formula_ref"
	else
		case " $installed " in
			*" $ver "*)
				brew reinstall "$formula_ref"
				;;
			*)
				brew upgrade "$formula_ref"
				;;
		esac
	fi
	brew test "$formula_ref"
}

# Pre-flight checks before cloning or building.
commit=$(release_commit "$root")
host=$(rustc -vV | sed -n 's/^host: //p')
if [ "$host" != "aarch64-apple-darwin" ]; then
	die "Homebrew publication requires Apple silicon macOS, not $host"
fi
command -v mandoc >/dev/null 2>&1 || die "mandoc is required to lint skein.1"

version=$(python3 -B "$root/scripts/release.py" --version "$commit")
tag="v$version"

verify_room=""
pub_room=""
cleanup() {
	if [ -n "$verify_room" ]; then
		rm -rf "$verify_room"
		verify_room=""
	fi
	if [ -n "$pub_room" ]; then
		rm -rf "$pub_room"
		pub_room=""
	fi
}
trap cleanup EXIT
trap 'cleanup; exit 130' INT
trap 'cleanup; exit 143' TERM

# 1. Verify the exact candidate commit in an isolated local clone.
# Resolve physical path (pwd -P) so macOS Seatbelt sees /private/var instead of /var.
verify_room=$(cd "$(mktemp -d "${TMPDIR:-/tmp}/skein-verify-XXXXXX")" && pwd -P)
git clone --quiet --local --single-branch --branch main "$root" "$verify_room/skein"
require_candidate "$verify_room/skein" "$commit"
printf 'verifying %s: sh scripts/check.sh\n' "$commit"
(cd "$verify_room/skein" && sh scripts/check.sh)
require_candidate "$verify_room/skein" "$commit"
rm -rf "$verify_room"
verify_room=""
require_candidate "$root" "$commit"

# 2. Build reproducibly twice from the exact commit and test the archive in isolation.
pub_room=$(cd "$(mktemp -d "${TMPDIR:-/tmp}/skein-publish-XXXXXX")" && pwd -P)
out_dir="$pub_room/out"
python3 -B "$root/scripts/release.py" --twice --target "$host" --revision "$commit" "$out_dir"
archive_name="skein-${version}-macos-arm64.tar.gz"
archive="$out_dir/$archive_name"
python3 -B "$root/scripts/test_archive.py" "$archive"
rb=$(python3 -B "$root/scripts/release.py" --formula --github --tag "$tag" "$archive")
require_candidate "$root" "$commit"

if [ "$dry_run" -eq 1 ]; then
	printf '\n--- dry-run: would tag %s, publish release, and update %s ---\n\n' "$tag" "$tap_repo"
	printf '%s\n' "$rb"
	exit 0
fi

# 3. Verify tap privacy before mutating remote branch, tags, or GitHub releases.
is_private=$(gh repo view "$tap_repo" --json isPrivate --jq .isPrivate)
if [ "$is_private" != "true" ]; then
	die "refusing to update non-private tap repository $tap_repo"
fi

require_candidate "$root" "$commit"
git push origin "$commit:refs/heads/main"
ensure_tag "$tag" "$commit" "$version"
ensure_release "$tag" "$version" "$archive" "$archive_name" "$out_dir/SHA256SUMS" "$notes" "$pub_room"

tap_dir="$pub_room/tap"
gh repo clone "$tap_repo" "$tap_dir"
python3 -B "$root/scripts/release.py" --write-tap "$tap_dir" --github --tag "$tag" "$archive"
git -C "$tap_dir" add Formula/skein.rb
if git -C "$tap_dir" diff --cached --quiet; then
	printf 'tap %s already at %s\n' "$tap_repo" "$version"
else
	git -C "$tap_dir" commit -m "skein $version"
	git -C "$tap_dir" push origin main
fi

if [ "$upgrade" -eq 1 ]; then
	upgrade_homebrew "$version"
fi
printf 'published %s and updated %s\n' "$tag" "$tap_repo"
