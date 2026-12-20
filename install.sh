#!/bin/sh
# box-adb fast A-Z installer for macOS (Apple Silicon & Intel) and Linux (x86_64).
# Usage:
#   curl -fsSL https://raw.githubusercontent.com/bizbox-asia/box-adb/main/install.sh | sh
# Options (env or flags):
#   --version v0.2.0     (or BOX_ADB_VERSION=v0.2.0)  Install a specific release tag
#   --bin-dir DIR        (or BOX_ADB_BIN_DIR=DIR)     Install directory (default: ~/.local/bin)
#   --no-aliases         (or BOX_ADB_NO_ALIASES=1)    Do not add `alias adb` / `alias scrcpy`
#   --no-shell-rc        (or BOX_ADB_NO_SHELL_RC=1)   Do not edit ~/.zshrc or ~/.bashrc
#   --from-file ARCHIVE  (or BOX_ADB_ARCHIVE=PATH)    Install from a local .tar.gz archive
#   --uninstall                                       Remove box-adb binaries and shell config

set -eu

REPO="${BOX_ADB_REPO:-bizbox-asia/box-adb}"
VERSION="${BOX_ADB_VERSION:-}"
BIN_DIR="${BOX_ADB_BIN_DIR:-${HOME}/.local/bin}"
SHARE_DIR="${XDG_DATA_HOME:-${HOME}/.local/share}/box-adb"
NO_ALIASES="${BOX_ADB_NO_ALIASES:-0}"
NO_SHELL_RC="${BOX_ADB_NO_SHELL_RC:-0}"
LOCAL_ARCHIVE="${BOX_ADB_ARCHIVE:-}"
UNINSTALL=0

# --- Colors (only when stdout is a TTY) ---
if [ -t 1 ]; then
  C_RESET="$(printf '\033[0m')"
  C_BOLD="$(printf '\033[1m')"
  C_GREEN="$(printf '\033[32m')"
  C_YELLOW="$(printf '\033[33m')"
  C_RED="$(printf '\033[31m')"
  C_CYAN="$(printf '\033[36m')"
else
  C_RESET="" C_BOLD="" C_GREEN="" C_YELLOW="" C_RED="" C_CYAN=""
fi

info() { printf "%s==>%s %s\n" "${C_CYAN}${C_BOLD}" "${C_RESET}" "$*"; }
ok()   { printf "%s[OK]%s %s\n" "${C_GREEN}${C_BOLD}" "${C_RESET}" "$*"; }
warn() { printf "%s[WARN]%s %s\n" "${C_YELLOW}${C_BOLD}" "${C_RESET}" "$*" >&2; }
die()  { printf "%s[ERROR]%s %s\n" "${C_RED}${C_BOLD}" "${C_RESET}" "$*" >&2; exit 1; }

usage() {
  cat <<'EOF'
box-adb installer (macOS & Linux)

Usage:
  curl -fsSL https://raw.githubusercontent.com/bizbox-asia/box-adb/main/install.sh | sh
  sh install.sh [OPTIONS]

Options:
  --version <tag>       Install a specific version (e.g. v0.2.0 or 0.2.0)
  --bin-dir <dir>       Install binaries to <dir> (default: ~/.local/bin)
  --no-aliases          Skip adding `alias adb="box-adb"` and `alias scrcpy="box-adb mirror"`
  --no-shell-rc         Do not modify shell rc files (~/.zshrc, ~/.bashrc, etc.)
  --from-file <path>    Install offline from a local box-adb-*.tar.gz archive
  --uninstall           Uninstall box-adb and remove shell rc block
  -h, --help            Show this help message
EOF
}

while [ $# -gt 0 ]; do
  case "$1" in
    --version)
      [ $# -ge 2 ] || die "--version requires a value"
      VERSION="$2"; shift 2 ;;
    --bin-dir)
      [ $# -ge 2 ] || die "--bin-dir requires a value"
      BIN_DIR="$2"; shift 2 ;;
    --from-file)
      [ $# -ge 2 ] || die "--from-file requires a path"
      LOCAL_ARCHIVE="$2"; shift 2 ;;
    --no-aliases)
      NO_ALIASES=1; shift ;;
    --no-shell-rc)
      NO_SHELL_RC=1; shift ;;
    --uninstall)
      UNINSTALL=1; shift ;;
    -h|--help)
      usage; exit 0 ;;
    *)
      die "Unknown option: $1 (use --help for usage)" ;;
  esac
done

remove_rc_block() {
  rc_file="$1"
  [ -f "${rc_file}" ] || return 0
  if grep -q "# >>> box-adb >>>" "${rc_file}" 2>/dev/null; then
    tmp_rc="$(mktemp "${rc_file}.box-adb.XXXXXX")"
    awk '
      /^# >>> box-adb >>>$/ { skip=1; next }
      /^# <<< box-adb <<<$/ { skip=0; next }
      !skip { print }
    ' "${rc_file}" > "${tmp_rc}"
    mv "${tmp_rc}" "${rc_file}"
    ok "Removed box-adb block from ${rc_file}"
  fi
}

do_uninstall() {
  info "Uninstalling box-adb..."
  if [ -x "${BIN_DIR}/box-adb" ]; then
    "${BIN_DIR}/box-adb" daemon stop >/dev/null 2>&1 || true
  fi
  for f in box-adb box-mirror box-device-cli box-device-mcp; do
    if [ -e "${BIN_DIR}/${f}" ] || [ -L "${BIN_DIR}/${f}" ]; then
      rm -f "${BIN_DIR}/${f}"
      ok "Removed ${BIN_DIR}/${f}"
    fi
  done
  if [ -d "${SHARE_DIR}" ]; then
    rm -rf "${SHARE_DIR}"
    ok "Removed ${SHARE_DIR}"
  fi
  for rc in "${HOME}/.zshrc" "${HOME}/.bashrc" "${HOME}/.bash_profile" "${HOME}/.profile"; do
    remove_rc_block "${rc}"
  done
  ok "box-adb uninstalled. Restart your shell to clear active aliases."
  exit 0
}

[ "${UNINSTALL}" -eq 1 ] && do_uninstall

# --- 1. Detect platform ---
detect_target() {
  os="$(uname -s)"
  arch="$(uname -m)"
  case "${os}" in
    Darwin)
      echo "macos-universal"
      ;;
    Linux)
      case "${arch}" in
        x86_64|amd64) echo "linux-x86_64" ;;
        *) die "Unsupported Linux architecture: ${arch} (currently supported: x86_64)" ;;
      esac
      ;;
    *)
      die "Unsupported OS: ${os}. On Windows, use install.ps1 in PowerShell."
      ;;
  esac
}

http_get() {
  url="$1"
  out="$2"
  if command -v curl >/dev/null 2>&1; then
    curl -fsSL --retry 3 --retry-delay 1 -o "${out}" "${url}"
  elif command -v wget >/dev/null 2>&1; then
    wget -qO "${out}" "${url}"
  else
    die "Neither curl nor wget is installed."
  fi
}

resolve_latest_tag() {
  # Prefer redirect resolution first (avoids GitHub REST API rate limits)
  if command -v curl >/dev/null 2>&1; then
    final_url="$(curl -fsSLI -o /dev/null -w '%{url_effective}' "https://github.com/${REPO}/releases/latest" 2>/dev/null || true)"
    case "${final_url}" in
      */releases/tag/*)
        echo "${final_url##*/releases/tag/}"
        return 0
        ;;
    esac
    # Fallback to GitHub Releases API
    api_tag="$(curl -fsSL "https://api.github.com/repos/${REPO}/releases/latest" 2>/dev/null \
      | sed -n 's/.*"tag_name"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' | head -n 1 || true)"
    if [ -n "${api_tag}" ]; then
      echo "${api_tag}"
      return 0
    fi
  elif command -v wget >/dev/null 2>&1; then
    api_tag="$(wget -qO- "https://api.github.com/repos/${REPO}/releases/latest" 2>/dev/null \
      | sed -n 's/.*"tag_name"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' | head -n 1 || true)"
    if [ -n "${api_tag}" ]; then
      echo "${api_tag}"
      return 0
    fi
  fi
  return 1
}

verify_sha256() {
  archive_file="$1"
  sha_file="$2"
  expected="$(awk '{print $1}' "${sha_file}" | head -n 1)"
  [ -n "${expected}" ] || die "Invalid SHA-256 checksum file."

  if command -v shasum >/dev/null 2>&1; then
    actual="$(shasum -a 256 "${archive_file}" | awk '{print $1}')"
  elif command -v sha256sum >/dev/null 2>&1; then
    actual="$(sha256sum "${archive_file}" | awk '{print $1}')"
  else
    warn "No shasum/sha256sum available; skipping checksum verification."
    return 0
  fi

  if [ "${actual}" != "${expected}" ]; then
    die "SHA-256 mismatch! Expected ${expected}, got ${actual}"
  fi
  ok "Verified SHA-256 checksum (${actual})"
}

TARGET="$(detect_target)"
TMP_DIR="$(mktemp -d "${TMPDIR:-/tmp}/box-adb-install.XXXXXX")"
trap 'rm -rf "${TMP_DIR}"' EXIT INT TERM

ARCHIVE_PATH=""

if [ -n "${LOCAL_ARCHIVE}" ]; then
  [ -f "${LOCAL_ARCHIVE}" ] || die "Local archive not found: ${LOCAL_ARCHIVE}"
  info "Installing box-adb (${TARGET}) from local archive: ${LOCAL_ARCHIVE}"
  ARCHIVE_PATH="${LOCAL_ARCHIVE}"
  if [ -f "${LOCAL_ARCHIVE}.sha256" ]; then
    verify_sha256 "${ARCHIVE_PATH}" "${LOCAL_ARCHIVE}.sha256"
  fi
else
  if [ -z "${VERSION}" ]; then
    info "Checking latest release for ${REPO}..."
    VERSION="$(resolve_latest_tag || true)"
    [ -n "${VERSION}" ] || die "Could not find a published release at https://github.com/${REPO}/releases. Pass --version v0.2.0 or --from-file <archive>."
  fi

  case "${VERSION}" in
    v*) TAG="${VERSION}"; VER_NUM="${VERSION#v}" ;;
    *)  TAG="v${VERSION}"; VER_NUM="${VERSION}" ;;
  esac

  ASSET_NAME="box-adb-${VER_NUM}-${TARGET}.tar.gz"
  BASE_URL="https://github.com/${REPO}/releases/download/${TAG}"
  ARCHIVE_PATH="${TMP_DIR}/${ASSET_NAME}"
  SHA_PATH="${TMP_DIR}/${ASSET_NAME}.sha256"

  info "Downloading ${ASSET_NAME} (${TAG})..."
  http_get "${BASE_URL}/${ASSET_NAME}" "${ARCHIVE_PATH}" \
    || die "Download failed: ${BASE_URL}/${ASSET_NAME}"

  if http_get "${BASE_URL}/${ASSET_NAME}.sha256" "${SHA_PATH}" 2>/dev/null; then
    verify_sha256 "${ARCHIVE_PATH}" "${SHA_PATH}"
  else
    warn "Checksum file ${ASSET_NAME}.sha256 not found; continuing without verification."
  fi
fi

# --- 2. Extract archive ---
info "Extracting archive..."
EXTRACT_DIR="${TMP_DIR}/extracted"
mkdir -p "${EXTRACT_DIR}"
tar -xzf "${ARCHIVE_PATH}" -C "${EXTRACT_DIR}"

# Locate extracted box-adb binary (works with nested top-level folder or flat archive)
FOUND_BIN="$(find "${EXTRACT_DIR}" -maxdepth 3 -type f -name 'box-adb' | head -n 1 || true)"
[ -n "${FOUND_BIN}" ] || die "Archive does not contain a 'box-adb' binary."
BUNDLE_DIR="$(dirname "${FOUND_BIN}")"

# --- 3. Stop running daemon & install binaries atomically ---
mkdir -p "${BIN_DIR}" "${SHARE_DIR}"

if [ -x "${BIN_DIR}/box-adb" ]; then
  "${BIN_DIR}/box-adb" daemon stop >/dev/null 2>&1 || true
fi

install_atomic() {
  src="$1"
  dst="$2"
  tmp_dst="$(mktemp "${dst}.tmp.XXXXXX")"
  cp -p "${src}" "${tmp_dst}"
  chmod 755 "${tmp_dst}"
  if [ "$(uname -s)" = "Darwin" ] && command -v xattr >/dev/null 2>&1; then
    xattr -d com.apple.quarantine "${tmp_dst}" >/dev/null 2>&1 || true
  fi
  mv -f "${tmp_dst}" "${dst}"
}

install_atomic "${BUNDLE_DIR}/box-adb" "${BIN_DIR}/box-adb"
ok "Installed ${BIN_DIR}/box-adb"

if [ -f "${BUNDLE_DIR}/box-mirror" ]; then
  install_atomic "${BUNDLE_DIR}/box-mirror" "${BIN_DIR}/box-mirror"
  ok "Installed ${BIN_DIR}/box-mirror"
else
  ln -sfn "${BIN_DIR}/box-adb" "${BIN_DIR}/box-mirror"
  ok "Linked ${BIN_DIR}/box-mirror -> box-adb"
fi

# Compatibility links for CLI / MCP tool names
ln -sfn "${BIN_DIR}/box-adb" "${BIN_DIR}/box-device-cli"
ln -sfn "${BIN_DIR}/box-adb" "${BIN_DIR}/box-device-mcp"

# Copy license, notice, and build metadata
for meta_file in LICENSE LICENSE-LGPL-2.1 NOTICE BUILD_INFO.txt SHA256SUMS; do
  if [ -f "${BUNDLE_DIR}/${meta_file}" ]; then
    cp -f "${BUNDLE_DIR}/${meta_file}" "${SHARE_DIR}/${meta_file}"
  fi
done

# --- 4. Configure shell PATH, zero-fork daemon init, and optional drop-in aliases ---
SHELL_NAME="$(basename "${SHELL:-sh}")"
RC_FILE=""
INIT_SHELL=""

case "${SHELL_NAME}" in
  zsh)
    RC_FILE="${HOME}/.zshrc"
    INIT_SHELL="zsh"
    ;;
  bash)
    if [ "$(uname -s)" = "Darwin" ] && [ -f "${HOME}/.bash_profile" ]; then
      RC_FILE="${HOME}/.bash_profile"
    else
      RC_FILE="${HOME}/.bashrc"
    fi
    INIT_SHELL="bash"
    ;;
  *)
    RC_FILE="${HOME}/.profile"
    INIT_SHELL=""
    ;;
esac

if [ "${NO_SHELL_RC}" -ne 1 ] && [ -n "${RC_FILE}" ]; then
  touch "${RC_FILE}"
  remove_rc_block "${RC_FILE}"

  {
    printf '\n# >>> box-adb >>>\n'
    printf 'export PATH="%s:$PATH"\n' "${BIN_DIR}"
    if [ "${NO_ALIASES}" -ne 1 ]; then
      printf 'alias adb="box-adb"\n'
      printf 'alias scrcpy="box-adb mirror"\n'
    fi
    if [ -n "${INIT_SHELL}" ]; then
      printf 'eval "$(box-adb init %s 2>/dev/null || true)"\n' "${INIT_SHELL}"
    fi
    printf '# <<< box-adb <<<\n'
  } >> "${RC_FILE}"

  ok "Updated ${RC_FILE} (PATH + daemon acceleration$([ "${NO_ALIASES}" -ne 1 ] && printf ' + adb/scrcpy aliases' || true))"
fi

# --- 5. Start background daemon & verify ---
"${BIN_DIR}/box-adb" daemon start >/dev/null 2>&1 || true
INSTALLED_VER="$("${BIN_DIR}/box-adb" --box-version 2>/dev/null || echo "box-adb")"

printf "\n%s%s%s installed successfully!\n" "${C_GREEN}${C_BOLD}" "${INSTALLED_VER}" "${C_RESET}"
printf "  Binary : %s\n" "${BIN_DIR}/box-adb"
if [ -f "${BUNDLE_DIR}/box-mirror" ]; then
  printf "  Mirror : %s\n" "${BIN_DIR}/box-mirror"
fi
printf "  Docs   : %s\n" "${SHARE_DIR}"

if ! command -v adb >/dev/null 2>&1; then
  printf "\n"
  if [ "$(uname -s)" = "Darwin" ]; then
    warn "Platform Tools 'adb' not found on PATH. For full adb pass-through, run: brew install --cask android-platform-tools"
  else
    warn "Platform Tools 'adb' not found on PATH. For full adb pass-through, install android-tools-adb / Android Platform Tools."
  fi
fi

printf "\n%sNext steps:%s\n" "${C_BOLD}" "${C_RESET}"
if [ "${NO_SHELL_RC}" -ne 1 ] && [ -n "${RC_FILE}" ]; then
  printf "  1. Reload shell : source %s\n" "${RC_FILE}"
else
  printf "  1. Add to PATH  : export PATH=\"%s:\$PATH\"\n" "${BIN_DIR}"
fi
printf "  2. Check devices: box-adb devices -l\n"
printf "  3. Screen mirror: box-adb mirror\n"
printf "  4. AI Agent MCP : box-adb mcp\n"
