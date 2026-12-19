# Changelog

## 0.2.0 - 2026-12-20

- Added `ourtex update`: `--check` reports a newer release, `update` installs it and `update --version vX.Y.Z` installs a specific one. It asks for confirmation, verifies the SHA-256 checksum, and only replaces script installs.
- The install scripts now write a `.ourtex-install` marker beside the binary.

## 0.1.1 - 2026-12-19

- Default builds now keep all auxiliary files inside `build/` beside the source and copy only the PDF next to the `.tex` file.
- `-o/--output-dir` now writes only the PDF to the target directory, builds in a temporary folder that is always deleted afterwards (so `-o` builds start from scratch), copies SyncTeX to `build/` on success, and copies the `.log` to `build/` on failure.
- Added `ourtex clean <file> [--all]` to remove allow-listed build artifacts from `build/` (and the PDF beside the source with `--all`), removing `build/` only if empty.
- Log parsing now reads from the directory used for the build (`build/` or the temp folder) while keeping the `Full log:` hint pointed at `<source dir>/build/<stem>.log`.
- `ourtex watch` now ignores the `build/` directory when snapshotting files.

## 0.1.0 - 2026-12-10

First MVP release.

- `ourtex compile`, `build [--open]`, `watch`, `open`, `doctor`, `engines`
- pdfLaTeX, XeLaTeX and LuaLaTeX via latexmk (direct engine fallback when latexmk is missing)
- Engine selection: `--engine`, `% !TEX program = ...` magic comment, `OURTEX_ENGINE`
- `file:line: message` diagnostics with hints for common problems
- Install scripts for macOS/Linux/Windows with SHA-256 verification
- GitHub Actions CI and tag-triggered releases
- VS Code task configuration
