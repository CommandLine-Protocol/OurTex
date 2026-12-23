# OurTeX Public Documentation Guide

This document lists all information that should be presented to the public (website, docs site, README, or release notes) so users can correctly install, verify, and use OurTeX (v0.2.0).

---

## 1. What OurTeX Is (and Is Not)

- **One-line pitch:** Write LaTeX. Compile locally. Open your PDF.
- **What it is:** A free, open-source, cross-platform CLI that compiles LaTeX documents locally on the user's computer, with no accounts, no subscriptions, no cloud compilation, and no usage limits.
- **What it is not:** Not a new TeX engine and not an IDE. It drives the user's installed TeX distribution (`latexmk`, `pdflatex`, `xelatex`, `lualatex`).
- **Offline:** Works fully offline once OurTeX and TeX Live are installed. Only `ourtex update` needs a connection; the automatic update check is silent when it fails and never affects a build.
- **Privacy:** Documents never leave the user's computer. Apart from `ourtex update`, there is one automatic network check: at most once every 72 hours, a single anonymous lookup asks GitHub for the latest release. It sends no data about the user, project or machine beyond what an ordinary HTTPS request to GitHub reveals (such as the IP address), and it never downloads or installs anything.
  - **When it runs:** with `compile`, `build`, `watch` and `doctor`, in the background, for at most 2 seconds. It is skipped in CI (`CI` is set), when stderr is not a terminal, and for installs that `ourtex update` cannot replace.
  - **What it shows:** one line on stderr if a newer stable release exists.
  - **Turn it off:** set `OURTEX_NO_UPDATE_CHECK=1`.
  - **Cache file:** `update-check`, holding the time of the last check and the latest version seen, in `$XDG_CACHE_HOME/ourtex` or `~/.cache/ourtex` (Linux), `~/Library/Caches/ourtex` (macOS) or `%LOCALAPPDATA%\ourtex` (Windows). It is safe to delete.
- **Licence:** Dual-licensed under MIT or Apache-2.0. TeX Live is not bundled and has its own licences.

---

## 2. Requirements & Prerequisites

- **Operating systems with prebuilt binaries:**
  - Windows x86_64 (`ourtex-windows-x86_64.zip`) — 64-bit Windows required; ARM64 runs under emulation
  - macOS Apple Silicon (`ourtex-macos-aarch64.tar.gz`)
  - macOS Intel (`ourtex-macos-x86_64.tar.gz`)
  - Linux x86_64 (`ourtex-linux-x86_64.tar.gz`)
- **Required external dependency:** A local TeX distribution (TeX Live recommended). OurTeX does **not** bundle TeX.
  - **Windows:** Installer from <https://tug.org/texlive/windows.html> (`install-tl-windows.exe`); open a new terminal afterwards so `PATH` is refreshed.
  - **macOS:** `brew install --cask mactex-no-gui` or <https://tug.org/mactex/>; open a new terminal afterwards.
  - **Debian / Ubuntu:** `sudo apt install texlive-full latexmk`
  - **Fedora:** `sudo dnf install texlive-scheme-full latexmk`
  - **Arch:** `sudo pacman -S texlive texlive-langextra`
  - **Other / official installer:** <https://tug.org/texlive/>
  - Note: Smaller TeX installs work too, but missing packages must be installed manually (e.g. with `tlmgr`).
- **Recommended helper:** `latexmk` (handles repeated passes, BibTeX, Biber, and MakeIndex automatically). If missing, OurTeX falls back to running the engine twice directly and prints a warning.
- **For the shell installer (macOS/Linux):** `curl` or `wget`, `sha256sum` or `shasum`, `tar`, and `uname`.
- **For `ourtex update` and the update notice:** `curl` and `tar` on `PATH` (Windows 10 and later include both). Without them `ourtex update` exits with code `2` and names the missing tool, and the notice is skipped.

---

## 3. Installing OurTeX

### 3.1 Automated install (recommended)

Both scripts install into a user-writable folder (no administrator rights needed), verify the SHA-256 checksum, and add the directory to `PATH`.

- **macOS and Linux:**
  ```bash
  curl -fsSL https://raw.githubusercontent.com/CommandLine-Protocol/OurTex/main/scripts/install.sh | OURTEX_REPO=CommandLine-Protocol/OurTex sh
  ```
  - Default install location: `~/.local/bin`
  - Environment variables:
    - `OURTEX_VERSION` — release tag to pin, e.g. `v0.2.0` (default: `latest`)
    - `OURTEX_INSTALL_DIR` — custom install directory (default: `~/.local/bin`)
    - `OURTEX_REPO` — GitHub repository (default: `CommandLine-Protocol/OurTex`)
    - `OURTEX_NO_MODIFY_PATH=1` — do not edit shell startup files
    - `OURTEX_BASE_URL` — mirror / alternate download base URL

- **Windows (PowerShell):**
  ```powershell
  $env:OURTEX_REPO = "CommandLine-Protocol/OurTex"
  irm https://raw.githubusercontent.com/CommandLine-Protocol/OurTex/main/scripts/install.ps1 | iex
  ```
  - Default install location: `%LOCALAPPDATA%\Programs\OurTeX\bin`
  - Parameters / env vars:
    - `-Version` / `OURTEX_VERSION` (default: `latest`)
    - `-InstallDir` / `OURTEX_INSTALL_DIR`
    - `-Repo` / `OURTEX_REPO` (default: `CommandLine-Protocol/OurTex`)
    - `-NoModifyPath` — do not modify the user `PATH`

### 3.2 Manual install

1. Download the archive for your OS/architecture from the GitHub Releases page.
2. Verify it against `SHA256SUMS`.
3. Extract and place `ourtex` (or `ourtex.exe`) in a folder on your `PATH`.
   - Each release archive contains the executable, both licences, and `INSTALL.txt`.

### 3.3 Build from source

Requires Rust (1.85+):
```bash
cargo install --git https://github.com/CommandLine-Protocol/OurTex
```

### 3.4 First-run security warnings (unsigned binaries)

Current release binaries are **not code-signed or notarized**:

- **macOS (Gatekeeper):** The install script clears the quarantine flag automatically. For manual downloads, run `xattr -d com.apple.quarantine ./ourtex` or right-click and choose **Open** once.
- **Windows (SmartScreen):** The install script unblocks `ourtex.exe` automatically. For manual downloads, choose **More info → Run anyway** or run `Unblock-File .\ourtex.exe`.
- Users can always verify downloads with `SHA256SUMS` or build from source.

---

## 4. Verifying the Setup

Tell users to run:
```bash
ourtex doctor
```
And optionally:
```bash
ourtex engines
ourtex --version
```
Users should know to open a new terminal after installing TeX Live or OurTeX so `PATH` updates take effect.

---

## 5. Quick Start

```bash
ourtex doctor
ourtex build main.tex --open
```

Note that input paths accept either `main.tex` or `main` (without the `.tex` extension).

---

## 6. Commands & Options

| Command | Description |
|---|---|
| `ourtex compile <file>` | Compile a LaTeX document to PDF |
| `ourtex build <file> [--open]` | Compile, optionally opening the PDF in the default viewer |
| `ourtex watch <file> [--open]` | Watch project files for changes and recompile automatically |
| `ourtex clean <file> [--all]` | Remove allow-listed build files in `build/` (add `--all` to also remove `<stem>.pdf` beside the source) |
| `ourtex open <file>` | Open an existing PDF in the default viewer (passing a `.tex` path opens its PDF) |
| `ourtex engines` | Show available compilation engines (`pdflatex`, `xelatex`, `lualatex`) |
| `ourtex doctor` | Check the installation and dependencies, including `curl` and `tar` |
| `ourtex update [--check] [--version <vX.Y.Z>] [-y]` | Update OurTeX itself after asking for confirmation; `--check` only reports, and `-y`/`--yes` skips the question (required when stdin is not a terminal). Needs `curl` and `tar`. See the README's "Updating" section for which installs qualify |

Options shared by `compile`, `build`, and `watch`:

| Option | Meaning |
|---|---|
| `-e, --engine <ENGINE>` | Select `pdflatex`, `xelatex`, or `lualatex` |
| `-o, --output-dir <DIR>` | Write **only the PDF** to `<DIR>`; build files use a temporary folder that is deleted afterwards, so these builds always start from scratch |
| `-v, --verbose` | Show the full output of `latexmk` / the engine |

---

## 7. Build Output Layout & Cleanup

This is important to highlight clearly since it changed in v0.1.1:

- **Default build (no `-o`):**
  - All auxiliary files (`.aux`, `.log`, `.fls`, `.fdb_latexmk`, `.bbl`, `.blg`, `.synctex.gz`, and latexmk's own PDF copy) are placed in `<source dir>/build/`.
  - On every successful build (including up-to-date rebuilds), the PDF is copied beside the source file: `<source dir>/<stem>.pdf`.
  - Source folder contains only `main.tex`, `main.pdf`, and `build/`.
  - **`.gitignore` guidance:** Recommend adding `build/` to `.gitignore`.
  - **SyncTeX caveat:** SyncTeX data lives in `build/<stem>.synctex.gz`; some PDF viewers expect it beside the PDF.
  - **Locked PDF note (Windows):** If the PDF cannot be overwritten (e.g. locked by a viewer), OurTeX exits with code `1` and names the file.

- **Build with `-o <DIR>`:**
  - `<DIR>` receives **only** `<stem>.pdf` (no auxiliary files).
  - Compilation runs in a temporary directory that is always deleted afterwards (every `-o` build starts from scratch).
  - On success, `<stem>.synctex.gz` is copied to `<source dir>/build/<stem>.synctex.gz`.
  - On failure, `<stem>.log` is copied to `<source dir>/build/<stem>.log` so the `Full log:` hint stays valid.

- **Cleaning (`ourtex clean`):**
  - `ourtex clean main.tex` removes only `<stem>.<ext>` files inside `<source dir>/build/` matching the allow-list: `aux`, `log`, `fls`, `fdb_latexmk`, `toc`, `out`, `lof`, `lot`, `bbl`, `blg`, `bcf`, `run.xml`, `idx`, `ind`, `ilg`, `glo`, `gls`, `glg`, `nav`, `snm`, `vrb`, `xdv`, `dvi`, `synctex.gz`, `pdf`.
  - Never deletes `.tex`, `.bib`, `.sty`, `.cls`, images, or other files.
  - Removes `build/` only if it is empty.
  - Keeps `<source dir>/<stem>.pdf` unless `--all` is passed.
  - Nothing to clean is not an error; a missing input file exits with code `2`.

---

## 8. Choosing the Engine

Priority order:

1. `--engine` CLI flag
2. Magic comment near the top of the `.tex` file: `% !TEX program = xelatex`
3. `OURTEX_ENGINE` environment variable
4. Default: `pdflatex`

Supported engines: `pdflatex`, `xelatex`, `lualatex`.

---

## 9. Watch Mode Behaviour

- Watches project files with extensions: `tex`, `bib`, `sty`, `cls`, `bst`, `cfg`, `def`, `png`, `jpg`, `jpeg`, `gif`, `pdf`, `eps`, `svg`, `tikz`, `csv`, `dat` (up to 6 directories deep).
- Ignores dotfiles/hidden directories, `build/`, `target/`, `node_modules/`, the output PDF, and any `-o` output directory.
- Stops on `Ctrl+C`.

---

## 10. Errors, Hints & Exit Codes

- Errors are printed in editor-friendly `file:line: message` format with up to 2 lines of context and actionable hints for common issues (missing packages with `tlmgr install`, undefined control sequence, Unicode / `fontspec` engine mismatch, unbalanced `$`).
- The `Full log:` hint always points to `<source dir>/build/<stem>.log` (including for `-o` builds).
- If `NO_COLOR` is set or stdout/stderr is not a TTY, coloured output is disabled.

| Exit code | Meaning |
|---|---|
| `0` | Success |
| `1` | Compilation or runtime failure (e.g. TeX error, locked PDF copy failure) |
| `2` | Usage problem or missing dependency (missing input file, no TeX engine installed, `curl` or `tar` missing for `update`, `update` without a terminal or `--yes`) |

---

## 11. Editor Integration

- **VS Code:** Copy `editors/vscode/tasks.json` into `.vscode/tasks.json` in the project (also preconfigured in `examples/hello-world/`).
  - `Ctrl+Shift+B` / `Cmd+Shift+B` builds and opens the current file.
  - **Terminal → Run Task…** provides *Build & Open*, *Compile*, *Watch*, and *Doctor*.
  - Diagnostics appear in the **Problems** panel via the `file:line: message` matcher.
- **Other editors (IntelliJ IDEA, Antigravity, Neovim, etc.):** Invoke `ourtex build <file> --open` (or `ourtex compile <file>`) as an external tool or run configuration.

---

## 12. Troubleshooting

- **`ourtex` command not found:** Open a new terminal or verify `~/.local/bin` (macOS/Linux) or `%LOCALAPPDATA%\Programs\OurTeX\bin` (Windows) is on `PATH`.
- **TeX engine not found:** Install TeX Live and run `ourtex doctor`; use `--engine` if another installed engine is available.
- **`latexmk not found` warning:** Compilation still runs via two direct engine passes, but BibTeX/Biber/MakeIndex are not run automatically—install `latexmk`.
- **Missing `.sty` / package:** Follow the `tlmgr install <pkg>` hint or install the corresponding distro `texlive-*` package.
- **Unicode / `fontspec` errors under `pdflatex`:** Switch to `--engine xelatex` or `--engine lualatex` (or add `% !TEX program = xelatex`).
- **macOS Gatekeeper / Windows SmartScreen warnings:** Link to the unsigned-binary instructions in Section 3.4.
- **PDF copy failure (Windows):** Close the PDF viewer locking `<stem>.pdf` and re-run.
- **Reporting issues / checksum verification:** Link to the GitHub repository, Releases page, and `SECURITY.md`.
