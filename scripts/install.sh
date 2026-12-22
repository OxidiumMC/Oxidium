#!/usr/bin/env bash
set -euo pipefail

REPO="${OXIDIUM_REPO:-OxidiumMC/Oxidium}"
INSTALL_DIR="${OXIDIUM_DIR:-$HOME/oxidium-server}"
ASSET_NAME="oxidium-linux-x86_64"
SUMS_NAME="SHA256SUMS.txt"

fail() {
  echo "[Oxidium Installer] ERROR: $*" >&2
  exit 1
}

require_cmd() {
  command -v "$1" >/dev/null 2>&1 || fail "Required command '$1' is not installed."
}

require_cmd curl
require_cmd sha256sum
require_cmd uname
require_cmd mktemp

OS="$(uname -s)"
ARCH="$(uname -m)"
if [ "$OS" != "Linux" ]; then
  fail "This installer targets Linux x86_64 (detected OS: $OS). Download the binary for your OS from https://github.com/${REPO}/releases"
fi
if [ "$ARCH" != "x86_64" ] && [ "$ARCH" != "amd64" ]; then
  fail "Prebuilt Linux binaries currently target x86_64 (detected architecture: $ARCH)."
fi

if [ -n "${OXIDIUM_TAG:-}" ]; then
  TAG="$OXIDIUM_TAG"
  BIN_URL="https://github.com/${REPO}/releases/download/${TAG}/${ASSET_NAME}"
  SUMS_URL="https://github.com/${REPO}/releases/download/${TAG}/${SUMS_NAME}"
else
  echo "[Oxidium Installer] Querying latest release (including prereleases) from ${REPO}..."
  RELEASES_JSON="$(curl -fsSL -H "Accept: application/vnd.github+json" "https://api.github.com/repos/${REPO}/releases?per_page=20")" \
    || fail "Failed to query GitHub Releases API for ${REPO}."

  BIN_URL="$(printf '%s' "$RELEASES_JSON" \
    | grep -Eo "https://github\.com/${REPO}/releases/download/[^\"'[:space:]]+/${ASSET_NAME}" \
    | head -n 1 || true)"

  if [ -z "$BIN_URL" ]; then
    fail "No release containing '${ASSET_NAME}' found yet in https://github.com/${REPO}/releases. Wait for the release workflow to finish and retry."
  fi

  BASE_URL="${BIN_URL%/${ASSET_NAME}}"
  TAG="${BASE_URL##*/}"
  SUMS_URL="${BASE_URL}/${SUMS_NAME}"
fi

TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT

echo "[Oxidium Installer] Downloading Oxidium ${TAG} (${ASSET_NAME})..."
curl -fL --progress-bar "$BIN_URL" -o "${TMP_DIR}/${ASSET_NAME}" \
  || fail "Failed to download ${BIN_URL}"

echo "[Oxidium Installer] Downloading ${SUMS_NAME}..."
curl -fsSL "$SUMS_URL" -o "${TMP_DIR}/${SUMS_NAME}" \
  || fail "Failed to download ${SUMS_URL}"

EXPECTED_LINE="$(grep -E "[[:space:]](\./)?${ASSET_NAME}$" "${TMP_DIR}/${SUMS_NAME}" | head -n 1 || true)"
if [ -z "$EXPECTED_LINE" ]; then
  fail "Checksum entry for '${ASSET_NAME}' not found in ${SUMS_NAME}."
fi

echo "[Oxidium Installer] Verifying SHA-256 checksum..."
printf '%s\n' "$EXPECTED_LINE" > "${TMP_DIR}/expected.sha256"
(
  cd "$TMP_DIR"
  sha256sum -c expected.sha256
) || fail "SHA-256 verification failed! Refusing to install binary."

mkdir -p "$INSTALL_DIR"
install -m 0755 "${TMP_DIR}/${ASSET_NAME}" "${INSTALL_DIR}/oxidium"

echo ""
echo "================================================================"
echo "  Oxidium ${TAG} installed successfully!"
echo "  Binary: ${INSTALL_DIR}/oxidium"
echo "================================================================"
echo ""
echo "Quick start (foreground):"
echo "  cd \"${INSTALL_DIR}\" && ./oxidium"
echo ""
echo "Quick start (detached in tmux):"
echo "  tmux new-session -d -s oxidium \"cd '${INSTALL_DIR}' && ./oxidium\""
echo "  tmux attach -t oxidium"
echo ""
echo "Notes:"
echo "  - Default Minecraft Java port: 25565/tcp (open in firewall, e.g. 'sudo ufw allow 25565/tcp')."
echo "  - For systemd auto-restart, see scripts/oxidium.service in https://github.com/${REPO}"
echo ""
