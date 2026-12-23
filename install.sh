#!/usr/bin/env bash
# Install pako from GitHub Releases.
#
# Usage:
#   curl -fsSL https://raw.githubusercontent.com/TNXG/pako/main/install.sh | bash
#   curl -fsSL .../install.sh | bash -s -- --version v0.1.0 --dir ~/.local/bin
#   curl -fsSL .../install.sh | bash -s -- --pacman
set -euo pipefail

REPO="${PAKO_REPO:-TNXG/pako}"
VERSION="${PAKO_VERSION:-latest}"
INSTALL_DIR="${PAKO_INSTALL_DIR:-/usr/local/bin}"
USE_PACMAN=0

usage() {
  cat <<'EOF'
Install pako from GitHub Releases.

Options:
  -v, --version <tag>   Release tag to install (default: latest, e.g. v0.1.0)
  -d, --dir <path>      Binary install directory (default: /usr/local/bin)
      --pacman          Install the prebuilt pacman package instead (Arch Linux)
  -h, --help            Show this help

Environment:
  PAKO_VERSION          Default release tag
  PAKO_INSTALL_DIR      Default binary install directory
  PAKO_REPO             GitHub repository (default: TNXG/pako)
  PAKO_DOWNLOAD_BASE    Override release download base URL
EOF
}

while [ "$#" -gt 0 ]; do
  case "$1" in
    -v|--version)
      [ "$#" -ge 2 ] || { echo "error: --version requires a value" >&2; exit 1; }
      VERSION="$2"
      shift 2
      ;;
    -d|--dir)
      [ "$#" -ge 2 ] || { echo "error: --dir requires a value" >&2; exit 1; }
      INSTALL_DIR="$2"
      shift 2
      ;;
    --pacman)
      USE_PACMAN=1
      shift
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    *)
      echo "error: unknown option '$1'" >&2
      usage >&2
      exit 1
      ;;
  esac
done

if [ "$(uname -s)" != "Linux" ]; then
  echo "error: pako only supports Linux (detected $(uname -s))" >&2
  exit 1
fi

case "$(uname -m)" in
  x86_64|amd64) ARCH="x86_64" ;;
  *)
    echo "error: unsupported architecture '$(uname -m)' (only x86_64 releases are available)" >&2
    exit 1
    ;;
esac

if ! command -v curl >/dev/null 2>&1; then
  echo "error: curl is required to download pako" >&2
  exit 1
fi

if ! command -v sha256sum >/dev/null 2>&1; then
  echo "error: sha256sum is required to verify the download" >&2
  exit 1
fi

if [ "$VERSION" = "latest" ]; then
  TAG="$(curl -fsSL "https://api.github.com/repos/${REPO}/releases/latest" \
    | sed -n 's/.*"tag_name"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' | head -n1)"
  if [ -z "$TAG" ]; then
    echo "error: failed to resolve the latest release from GitHub" >&2
    exit 1
  fi
else
  case "$VERSION" in
    v*) TAG="$VERSION" ;;
    *) TAG="v$VERSION" ;;
  esac
fi

VER="${TAG#v}"
DOWNLOAD_BASE="${PAKO_DOWNLOAD_BASE:-https://github.com/${REPO}/releases/download}"
BASE_URL="${DOWNLOAD_BASE}/${TAG}"

if [ "$USE_PACMAN" -eq 1 ]; then
  if ! command -v pacman >/dev/null 2>&1; then
    echo "error: pacman not found; omit --pacman to install the standalone binary" >&2
    exit 1
  fi
  ASSET="pako-${VER}-1-x86_64.pkg.tar.zst"
else
  ASSET="pako-${TAG}-x86_64-unknown-linux-gnu.tar.gz"
fi

TMPDIR="$(mktemp -d)"
trap 'rm -rf "${TMPDIR}"' EXIT

echo "Downloading pako ${TAG}..."
curl -fsSL -o "${TMPDIR}/${ASSET}" "${BASE_URL}/${ASSET}"
curl -fsSL -o "${TMPDIR}/SHA256SUMS" "${BASE_URL}/SHA256SUMS"

EXPECTED="$(awk -v f="${ASSET}" '$2 == f || $2 == ("*" f) { print $1; exit }' "${TMPDIR}/SHA256SUMS")"
if [ -z "${EXPECTED}" ]; then
  echo "error: ${ASSET} not found in SHA256SUMS" >&2
  exit 1
fi
ACTUAL="$(sha256sum "${TMPDIR}/${ASSET}" | awk '{print $1}')"
if [ "${ACTUAL}" != "${EXPECTED}" ]; then
  echo "error: checksum mismatch for ${ASSET}" >&2
  echo "  expected: ${EXPECTED}" >&2
  echo "  actual:   ${ACTUAL}" >&2
  exit 1
fi
echo "Checksum verified (${EXPECTED})"

if [ "$USE_PACMAN" -eq 1 ]; then
  if [ "$(id -u)" -eq 0 ]; then
    pacman -U "${TMPDIR}/${ASSET}"
  elif command -v sudo >/dev/null 2>&1; then
    sudo pacman -U "${TMPDIR}/${ASSET}"
  else
    echo "error: installing a pacman package requires root or sudo" >&2
    exit 1
  fi
else
  tar -xzf "${TMPDIR}/${ASSET}" -C "${TMPDIR}"
  BIN="${TMPDIR}/pako-${TAG}-x86_64-unknown-linux-gnu/pako"
  if [ ! -f "${BIN}" ]; then
    echo "error: pako binary not found in ${ASSET}" >&2
    exit 1
  fi

  if [ -w "${INSTALL_DIR}" ] || { [ ! -e "${INSTALL_DIR}" ] && [ -w "$(dirname "${INSTALL_DIR}")" ]; }; then
    install -Dm755 "${BIN}" "${INSTALL_DIR}/pako"
  elif command -v sudo >/dev/null 2>&1; then
    sudo install -Dm755 "${BIN}" "${INSTALL_DIR}/pako"
  else
    echo "error: no write access to ${INSTALL_DIR} (re-run as root or pass --dir)" >&2
    exit 1
  fi

  echo "Installed pako to ${INSTALL_DIR}/pako"
  "${INSTALL_DIR}/pako" --version
fi
