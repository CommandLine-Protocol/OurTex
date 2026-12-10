# Changelog

## 0.1.0 - 2026-12-10

First MVP release.

- `ourtex compile`, `build [--open]`, `watch`, `open`, `doctor`, `engines`
- pdfLaTeX, XeLaTeX and LuaLaTeX via latexmk (direct engine fallback when latexmk is missing)
- Engine selection: `--engine`, `% !TEX program = ...` magic comment, `OURTEX_ENGINE`
- `file:line: message` diagnostics with hints for common problems
- Install scripts for macOS/Linux/Windows with SHA-256 verification
- GitHub Actions CI and tag-triggered releases
- VS Code task configuration
