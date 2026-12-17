# insta-watch

Reel links are handled by the global `watch-reel` skill (`~/.claude/skills/watch-reel/SKILL.md`), which works in any folder.

This repo is the tool itself:
- `src/main.rs`: Rust CLI `watch-reel <url> [interval]`, plus `watch-reel --mcp` (stdio MCP server registered in Claude Desktop's config). Reinstall: `cargo install --path .`
- `ocr/reel-ocr.swift`: Apple Vision OCR helper → `~/.local/bin/reel-ocr` (macOS)
- `ocr/reel-ocr.ps1`: Windows.Media.Ocr helper, embedded via `include_str!` and run through PowerShell (Windows)
- Needs on PATH: yt-dlp, ffmpeg, plus mlx_whisper + reel-ocr (macOS) or whisper-ctranslate2 (Windows/Linux, `uv tool install -p 3.12`: newer Pythons break its `av` dependency). Cookie fallback: Firefox.
- Output: `$WATCH_REEL_DIR/<id>/`, default `~/.cache/watch-reel/<id>/` (videos are never kept).
