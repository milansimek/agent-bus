#!/bin/sh
set -eu

REPO="milansimek/agent-bus"
INSTALL_DIR="${AGENT_BUS_INSTALL_DIR:-$HOME/.local/bin}"
VERSION="${AGENT_BUS_VERSION:-}"

need_cmd() {
  if ! command -v "$1" >/dev/null 2>&1; then
    echo "error: required command '$1' not found" >&2
    exit 1
  fi
}

need_cmd curl
need_cmd tar

OS=$(uname -s)
ARCH=$(uname -m)

case "$OS/$ARCH" in
  Linux/x86_64|Linux/amd64)
    TARGET="x86_64-unknown-linux-gnu"
    ;;
  Darwin/arm64|Darwin/aarch64)
    TARGET="aarch64-apple-darwin"
    ;;
  Darwin/x86_64)
    TARGET="x86_64-apple-darwin"
    ;;
  *)
    echo "error: no prebuilt binary for $OS/$ARCH (build from source with 'cargo build --release')" >&2
    exit 1
    ;;
esac

if [ -z "$VERSION" ]; then
  VERSION=$(curl -fsSL "https://api.github.com/repos/$REPO/releases/latest" \
    | sed -n 's/.*"tag_name":[[:space:]]*"\([^"]*\)".*/\1/p' \
    | head -n 1)
  if [ -z "$VERSION" ]; then
    echo "error: could not determine latest release tag from GitHub" >&2
    exit 1
  fi
fi

ARCHIVE="agent-bus-${VERSION}-${TARGET}.tar.gz"
URL="https://github.com/$REPO/releases/download/${VERSION}/${ARCHIVE}"

TMP_DIR=$(mktemp -d)
trap 'rm -rf "$TMP_DIR"' EXIT

echo "Downloading $ARCHIVE..."
curl -fsSL "$URL" -o "$TMP_DIR/$ARCHIVE"
tar -xzf "$TMP_DIR/$ARCHIVE" -C "$TMP_DIR"

mkdir -p "$INSTALL_DIR"
install -m 0755 "$TMP_DIR/agent-bus" "$INSTALL_DIR/agent-bus"
echo "Installed $INSTALL_DIR/agent-bus ($("$INSTALL_DIR/agent-bus" --version))"

if [ "${AGENT_BUS_NO_SKILL:-0}" != "1" ]; then
  SKILL_URL="https://raw.githubusercontent.com/$REPO/${VERSION}/skills/agent-bus/SKILL.md"
  if curl -fsSL "$SKILL_URL" -o "$TMP_DIR/SKILL.md"; then
    for dir in "$HOME/.agents/skills/agent-bus" "$HOME/.claude/skills/agent-bus"; do
      if [ -L "$dir" ]; then
        echo "Skipping symlinked skill dir $dir"
      else
        mkdir -p "$dir"
        install -m 0644 "$TMP_DIR/SKILL.md" "$dir/SKILL.md"
        echo "Installed skill to $dir/SKILL.md"
      fi
    done
  fi
fi

case ":${PATH:-}:" in
  *":$INSTALL_DIR:"*) ;;
  *)
    echo ""
    echo "Note: $INSTALL_DIR is not on PATH. Add it to your shell profile or call $INSTALL_DIR/agent-bus directly."
    ;;
esac

echo ""
echo "Ready! Run 'agent-bus --help' or see https://github.com/$REPO#auto-connect-on-session-start to wire SessionStart hooks."
