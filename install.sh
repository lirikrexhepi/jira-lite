#!/bin/sh
set -eu

REPO="lirikrexhepi/jira-lite"

case "$(uname -s)" in
  Darwin) os=macos ;;
  Linux) os=linux ;;
  *) echo "Unsupported system: $(uname -s). On Windows use install.ps1." >&2; exit 1 ;;
esac

case "$(uname -m)" in
  x86_64 | amd64) arch=x64 ;;
  arm64 | aarch64) arch=arm64 ;;
  *) echo "Unsupported CPU: $(uname -m)" >&2; exit 1 ;;
esac

asset="jira-lite-$os-$arch"
base="https://github.com/$REPO/releases/latest/download"
dir="$HOME/.jira-lite/bin"
target="$dir/jira-lite"

mkdir -p "$dir"
tmp="$(mktemp "${TMPDIR:-/tmp}/jira-lite.XXXXXX")"
trap 'rm -f "$tmp"' EXIT

echo "Downloading $asset..."
curl -fsSL "$base/$asset" -o "$tmp"

expected="$(curl -fsSL "$base/SHA256SUMS" | awk -v a="$asset" '$2 == a { print $1 }')"
if command -v sha256sum >/dev/null 2>&1; then
  actual="$(sha256sum "$tmp" | awk '{ print $1 }')"
else
  actual="$(shasum -a 256 "$tmp" | awk '{ print $1 }')"
fi
if [ -z "$expected" ] || [ "$expected" != "$actual" ]; then
  echo "Checksum check failed, not installing." >&2
  exit 1
fi

chmod 755 "$tmp"
mv -f "$tmp" "$target"
trap - EXIT

echo "Installed $("$target" --version) to $target"

if [ -z "${JIRA_LITE_NO_LOGIN:-}" ] && (: </dev/tty) 2>/dev/null; then
  if "$target" status >/dev/null 2>&1; then
    echo "Already signed in."
  else
    echo
    "$target" login </dev/tty
  fi
else
  echo "Next: run \"$target login\" in a terminal to sign in."
fi
