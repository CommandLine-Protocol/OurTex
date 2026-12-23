# OurTeX

**Write LaTeX. Compile locally. Open your PDF.**

OurTeX is a free, open-source, cross-platform command-line tool that compiles LaTeX documents on your own computer. Write in VS Code, IntelliJ IDEA, Antigravity or any editor you like, run one command and get your PDF.

- No subscriptions, no paid tiers, no compile-time or usage limits
- No accounts, no cloud compilation
- Works offline once OurTeX and TeX Live are installed; a failed or offline update check is silent and never affects a build
- Windows, macOS and Linux
- Works great with AI assistants: let one write your `.tex`, then build it locally

> OurTeX is **not** a new TeX engine and **not** an IDE. It manages and invokes the proven TeX Live tools (latexmk, pdfLaTeX, XeLaTeX, LuaLaTeX) behind one simple CLI.

For a complete reference of what to know to install, verify, and use OurTeX, see [DOCS.md](DOCS.md).

## Quick start

```bash
# 1. Install OurTeX (see below) and TeX Live
# 2. Check your setup
ourtex doctor

# 3. Write main.tex in your editor, then:
ourtex build main.tex --open
```

## Installation

### macOS and Linux

```bash
curl -fsSL https://raw.githubusercontent.com/CommandLine-Protocol/OurTex/main/scripts/install.sh | OURTEX_REPO=CommandLine-Protocol/OurTex sh
```

### Windows (PowerShell)

```powershell
$env:OURTEX_REPO = "CommandLine-Protocol/OurTex"
irm https://raw.githubusercontent.com/CommandLine-Protocol/OurTex/main/scripts/install.ps1 | iex
```

The scripts detect your OS and architecture, download the matching release, **verify its SHA-256 checksum**, install into a user-writable folder (no administrator rights) and add it to your PATH.

| Platform | Release asset | Install location |
|---|---|---|
| Windows x86_64 | `ourtex-windows-x86_64.zip` | `%LOCALAPPDATA%\Programs\OurTeX\bin` |
| macOS Apple Silicon | `ourtex-macos-aarch64.tar.gz` | `~/.local/bin` |
| macOS Intel | `ourtex-macos-x86_64.tar.gz` | `~/.local/bin` |
| Linux x86_64 | `ourtex-linux-x86_64.tar.gz` | `~/.local/bin` |

Installer options: `OURTEX_VERSION=v0.2.0` (pin a release), `OURTEX_INSTALL_DIR=...`, `OURTEX_NO_MODIFY_PATH=1`.

### Manual install

Download an archive from the [Releases](https://github.com/CommandLine-Protocol/OurTex/releases) page, check it against `SHA256SUMS`, and put `ourtex` on your PATH. Each archive contains the executable, both licences and `INSTALL.txt`.

### From source

```bash
cargo install --git https://github.com/CommandLine-Protocol/OurTex
```

### Updating

```bash
ourtex update --check            # is there a newer release? changes nothing
ourtex update                    # install the latest release
ourtex update --version v0.2.0   # install a specific release, older ones included
ourtex update --yes              # do not ask first (-y); required in scripts
```

`ourtex update` asks "Are you sure?" before it replaces anything, verifies the SHA-256 checksum, and leaves your current binary in place if anything fails. Without a terminal to ask on, it stops with exit code 2 unless you pass `--yes`. It needs `curl` and `tar` on your PATH; `ourtex doctor` shows whether you have them.

**Update notice.** At most once every 72 hours, `compile`, `build`, `doctor` or `watch` asks GitHub whether a newer release exists. It never downloads or installs anything by itself. If there is a newer release, OurTeX prints one line after the command's output (`watch` prints it once, at startup). The check runs in the background and gives up after 2 seconds. It is skipped in CI, when output is not a terminal, and for copies that `ourtex update` cannot replace (listed below). Set `OURTEX_NO_UPDATE_CHECK=1` to turn it off.

`ourtex update` works on installs made by the install scripts, including any `ourtex` in their default folder. It will not touch other copies:

- installed with `cargo install`: run `cargo install --git https://github.com/CommandLine-Protocol/OurTex --force`
- installed by a package manager: update it there
- script install in a custom folder, made before this feature: run the install script once more with the same `OURTEX_INSTALL_DIR`

Releases up to v0.1.1 have no `update` command; upgrade those with the install script. Set `OURTEX_BASE_URL` to update from a mirror, which must hold the release files, `SHA256SUMS` and a `VERSION` file containing the latest tag.

### Install a TeX distribution

OurTeX does not bundle TeX. Install **TeX Live** once:

| OS | Command |
|---|---|
| Windows | Run the installer from <https://tug.org/texlive/windows.html> |
| macOS | `brew install --cask mactex-no-gui` (or <https://tug.org/mactex/>) |
| Debian/Ubuntu | `sudo apt install texlive-full latexmk` |
| Fedora | `sudo dnf install texlive-scheme-full latexmk` |
| Arch | `sudo pacman -S texlive texlive-langextra` |

A smaller install works too, but then missing packages must be added with `tlmgr`. `ourtex doctor` tells you what it finds.

### First-run security warnings

v0.2.0 binaries are **not code-signed or notarized** yet, so your OS may warn you:

- **macOS (Gatekeeper):** the install script clears the quarantine flag. For a manual download run `xattr -d com.apple.quarantine ./ourtex`, or right-click the binary and choose **Open** once.
- **Windows (SmartScreen):** choose **More info → Run anyway**, or run `Unblock-File .\ourtex.exe`. The install script unblocks the file for you.

You can always verify downloads against the published SHA-256 checksums, or build from source.

## Commands

```bash
ourtex compile main.tex                      # compile with the default engine
ourtex compile main.tex --engine xelatex     # pick an engine (pdflatex | xelatex | lualatex)
ourtex build main.tex --open                 # compile, then open the PDF
ourtex watch main.tex                        # recompile when files change (add --open)
ourtex clean main.tex                        # remove build files in build/ (keeps main.pdf)
ourtex clean main.tex --all                  # also remove main.pdf
ourtex open main.pdf                         # open a PDF in your default viewer
ourtex engines                               # list engines and what is installed
ourtex doctor                                # check TeX installation and tools
ourtex update                                # update OurTeX itself (see Updating)
```

Useful options for `compile`, `build` and `watch`:

| Option | Meaning |
|---|---|
| `-e, --engine <name>` | `pdflatex`, `xelatex` or `lualatex` |
| `-o, --output-dir <dir>` | writes only the PDF there; build files use a temporary folder that is deleted afterwards, so these builds always start from scratch |
| `-v, --verbose` | show the complete latexmk/engine output |

### Choosing the engine

In order of priority:

1. `--engine` on the command line
2. A magic comment near the top of your file: `% !TEX program = xelatex`
3. The `OURTEX_ENGINE` environment variable
4. `pdflatex`

### Errors

Errors are printed as `file:line: message` with the offending source line and, where possible, a hint (for example, which package to install or which engine to try). The full log path is always shown.

```text
main.tex:3: Undefined control sequence.
    l.3 Hello \foo
                   world
    hint: Check for a typo, or a missing \usepackage{...} that defines this command.
error: compilation failed (1 error)
```

### Exit codes

| Code | Meaning |
|---|---|
| 0 | success |
| 1 | compilation or runtime failure |
| 2 | usage problem or missing dependency (file not found, no TeX installed, `update` without a terminal or `--yes`) |

## VS Code

No extension needed yet. Copy [`editors/vscode/tasks.json`](editors/vscode/tasks.json) to `.vscode/tasks.json` in your project (the `examples/hello-world` folder already has it). Then:

- **Ctrl/Cmd+Shift+B** builds and opens the current file
- **Terminal → Run Task…** offers *Build & Open (main.tex)*, *Compile*, *Watch* and *Doctor*

Errors appear in the **Problems** panel. The same CLI works from any editor, so IntelliJ IDEA or Antigravity can call `ourtex build ${file} --open` from an external tool or run configuration.

## How it works

For each build OurTeX picks an engine, then runs `latexmk` in the document's directory with `-interaction=nonstopmode -file-line-error -synctex=1`. latexmk handles repeated runs plus BibTeX, Biber and MakeIndex automatically. If latexmk is missing, OurTeX runs the engine twice directly and warns you.

By default, all auxiliary files (`.aux`, `.log`, `.fls`, `.fdb_latexmk`, `.synctex.gz`, etc.) stay inside a `build/` folder beside your source file, and the finished PDF is copied beside your `.tex` file (so your source folder only contains `main.tex`, `main.pdf`, and `build/`). Add `build/` to your `.gitignore`. Note that SyncTeX data lives in `build/<name>.synctex.gz`, and some PDF viewers expect it beside the PDF.

When you pass `-o <dir>`, OurTeX builds in a temporary folder, copies only the PDF into `<dir>`, saves `.synctex.gz` (or `.log` on failure) into `build/`, and deletes the temporary folder afterwards.

Afterwards it parses the `.log` for readable diagnostics. Your documents never leave your computer. OurTeX connects to GitHub only when you run `ourtex update`, and at most once every 72 hours to ask whether a newer release exists (see [Updating](#updating)).

```
src/
  main.rs        CLI definition (clap)
  commands/      compile/build, watch, clean, open, doctor, engines, update
  compiler/      latexmk invocation and log parsing
  engines/       engine definitions, selection, supporting tools
```

## Development

```bash
cargo build
cargo test         # TeX-dependent tests skip themselves if TeX is not installed
cargo clippy --all-targets -- -D warnings
cargo fmt
```

`Cargo.lock` is committed. Keep it in version control so release builds are reproducible.

### Releasing

1. Update the version in `Cargo.toml` and `CHANGELOG.md`, commit and push.
2. Tag and push:
   ```bash
   git tag v0.2.0
   git push origin v0.2.0
   ```
3. GitHub Actions builds all four targets, runs tests, creates the archives and `SHA256SUMS`, and publishes the GitHub Release. The workflow fails if the tag does not match the `Cargo.toml` version.

## Roadmap

- **v0.3.0:** better configuration, improved diagnostics, dedicated VS Code extension, nicer installation
- **v0.4.0:** IntelliJ IDEA plugin, Antigravity compatibility, package management help, more engines and utilities

## Licence

Dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option. TeX Live is not bundled and has its own licences.
