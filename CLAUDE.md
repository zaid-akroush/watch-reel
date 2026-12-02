# insta-watch

Reel links are handled by the global `watch-reel` skill (`~/.claude/skills/watch-reel/SKILL.md`), which works in any folder.

This repo is the tool itself:
- `src/main.rs`: Rust CLI `watch-reel <url> [interval]`, plus `watch-reel --mcp` (stdio MCP server registered in Claude Desktop's config). Reinstall: `cargo install --path .`
- `ocr/reel-ocr.swift`: Apple Vision OCR helper → `~/.local/bin/reel-ocr`
- Needs on PATH (`~/.local/bin`): yt-dlp, ffmpeg, mlx_whisper, reel-ocr. Cookie fallback: Firefox.
- Output: `$WATCH_REEL_DIR/<id>/`, default `~/.cache/watch-reel/<id>/` (videos are never kept).
