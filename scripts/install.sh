#!/usr/bin/env sh
# OurTeX installer for macOS and Linux.
#
#   curl -fsSL https://raw.githubusercontent.com/CommandLine-Protocol/OurTex/main/scripts/install.sh | sh
#
# Environment variables:
#   OURTEX_VERSION      release tag to install, e.g. v0.1.0 (default: latest)
#   OURTEX_INSTALL_DIR  install directory (default: ~/.local/bin)
#   OURTEX_REPO         GitHub repository (default: CommandLine-Protocol/OurTex)
#   OURTEX_NO_MODIFY_PATH=1  do not edit shell startup files
#   OURTEX_BASE_URL     download assets from this URL instead of GitHub (mirrors, testing)
set -eu

REPO="${OURTEX_REPO:-CommandLine-Protocol/OurTex}"
VERSION="${OURTEX_VERSION:-latest}"
INSTALL_DIR="${OURTEX_INSTALL_DIR:-$HOME/.local/bin}"

say() { printf '%s\n' "$*"; }
err() { printf 'error: %s\n' "$*" >&2; exit 1; }
need() { command -v "$1" >/dev/null 2>&1 || err "required command not found: $1"; }


# 1. Detect OS and architecture
os="$(uname -s)"
arch="$(uname -m)"
case "$os" in
  Linux)  os_name="linux" ;;
  Darwin) os_name="macos" ;;
  *) err "unsupported operating system: $os (use install.ps1 on Windows)" ;;
esac
case "$arch" in
  x86_64|amd64)  arch_name="x86_64" ;;
  arm64|aarch64) arch_name="aarch64" ;;
  *) err "unsupported architecture: $arch" ;;
esac
asset="ourtex-${os_name}-${arch_name}.tar.gz"
case "$asset" in
  ourtex-linux-x86_64.tar.gz|ourtex-macos-x86_64.tar.gz|ourtex-macos-aarch64.tar.gz) ;;
  *) err "no prebuilt binary for ${os_name}/${arch_name} in this release. Build from source: cargo install --git https://github.com/${REPO}" ;;
esac

if [ -n "${OURTEX_BASE_URL:-}" ]; then
  base="$OURTEX_BASE_URL"
elif [ "$VERSION" = "latest" ]; then
  base="https://github.com/${REPO}/releases/latest/download"
else
  base="https://github.com/${REPO}/releases/download/${VERSION}"
fi

# Downloader
if command -v curl >/dev/null 2>&1; then
  download() { curl -fsSL "$1" -o "$2"; }
elif command -v wget >/dev/null 2>&1; then
  download() { wget -q "$1" -O "$2"; }
else
  err "need curl or wget to download files"
fi

# SHA-256 tool
if command -v sha256sum >/dev/null 2>&1; then
  sha256() { sha256sum "$1" | cut -d ' ' -f 1; }
elif command -v shasum >/dev/null 2>&1; then
  sha256() { shasum -a 256 "$1" | cut -d ' ' -f 1; }
else
  err "need sha256sum or shasum to verify the download"
fi
need tar
need uname

tmp="$(mktemp -d 2>/dev/null || mktemp -d -t ourtex)"
trap 'rm -rf "$tmp"' EXIT INT TERM

# 2. Download
say "Downloading ${asset} (${VERSION}) ..."
download "${base}/${asset}" "${tmp}/${asset}" || err "download failed: ${base}/${asset}"
download "${base}/SHA256SUMS" "${tmp}/SHA256SUMS" || err "could not download checksums: ${base}/SHA256SUMS"

# 3. Verify checksum
expected="$(grep " ${asset}\$" "${tmp}/SHA256SUMS" | head -n 1 | cut -d ' ' -f 1)"
[ -n "$expected" ] || err "no checksum listed for ${asset}"
actual="$(sha256 "${tmp}/${asset}")"
if [ "$expected" != "$actual" ]; then
  err "checksum mismatch for ${asset}
  expected: ${expected}
  actual:   ${actual}"
fi
say "Checksum OK (sha256 ${actual})"

# 4. Extract
tar -xzf "${tmp}/${asset}" -C "$tmp"
bin="$(find "$tmp" -type f -name ourtex | head -n 1)"
[ -n "$bin" ] || err "the archive did not contain an 'ourtex' executable"

# 5. Install into a user-writable directory
mkdir -p "$INSTALL_DIR"
cp "$bin" "${INSTALL_DIR}/ourtex"
chmod +x "${INSTALL_DIR}/ourtex"
# Tells `ourtex update` that it may replace this binary.
printf 'install.sh\n' > "${INSTALL_DIR}/.ourtex-install"
if [ "$os_name" = "macos" ] && command -v xattr >/dev/null 2>&1; then
  xattr -d com.apple.quarantine "${INSTALL_DIR}/ourtex" 2>/dev/null || true
fi
say "Installed to ${INSTALL_DIR}/ourtex"

# 6. Add to PATH where possible
case ":${PATH}:" in
  *":${INSTALL_DIR}:"*) on_path=1 ;;
  *) on_path=0 ;;
esac
if [ "$on_path" -eq 0 ] && [ "${OURTEX_NO_MODIFY_PATH:-0}" != "1" ]; then
  case "$(basename "${SHELL:-sh}")" in
    zsh)  rc="${ZDOTDIR:-$HOME}/.zshrc" ;;
    bash) if [ "$os_name" = "macos" ]; then rc="$HOME/.bash_profile"; else rc="$HOME/.bashrc"; fi ;;
    fish) rc="" ;;
    *)    rc="$HOME/.profile" ;;
  esac
  line="export PATH=\"${INSTALL_DIR}:\$PATH\""
  if [ -n "$rc" ]; then
    if ! grep -qs "$INSTALL_DIR" "$rc" 2>/dev/null; then
      printf '\n# Added by the OurTeX installer\n%s\n' "$line" >> "$rc"
      say "Added ${INSTALL_DIR} to PATH in ${rc} (open a new terminal to pick it up)."
    fi
  else
    say "Add ${INSTALL_DIR} to your PATH, e.g.:  fish_add_path ${INSTALL_DIR}"
  fi
fi

# 7. Verify
if "${INSTALL_DIR}/ourtex" --version >/dev/null 2>&1; then
  say "$("${INSTALL_DIR}/ourtex" --version) is ready."
else
  err "installed binary did not run: ${INSTALL_DIR}/ourtex"
fi
if [ "$on_path" -eq 0 ]; then
  say "Note: ${INSTALL_DIR} is not on PATH in this shell yet; run: export PATH=\"${INSTALL_DIR}:\$PATH\""
fi
say ""
say "Next: install TeX Live if you have not (https://tug.org/texlive/), then run:  ourtex doctor"
