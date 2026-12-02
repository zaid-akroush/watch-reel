# watch-reel

**Turn short-form videos into context an LLM can actually read.**

LLMs can't watch video. `watch-reel` takes a Reel / Short / post URL and turns it into the three things a model needs to "watch" it:

| Output | What it captures | How |
|---|---|---|
| `transcript.txt` | everything that's **said** | Whisper (local, Apple Silicon via MLX) |
| `onscreen.txt` | everything that's **written**: captions, titles, overlays, code, timestamped | Apple Vision OCR on every frame, deduped |
| `frames/*.jpg` | what it **looks like** | ffmpeg, 1 frame/sec |

The video itself is deleted after processing. Everything runs locally.

It ships as a **CLI** and as an **MCP server**, so Claude Desktop, Claude Code, or any MCP client can watch a video when you paste a link.

## Example

```console
$ watch-reel https://www.youtube.com/shorts/jNQXAC9IVRw
/Users/you/.cache/watch-reel/jNQXAC9IVRw

$ cat ~/.cache/watch-reel/jNQXAC9IVRw/transcript.txt
Alright, so here we are, one of the elephants.
The cool thing about these guys is that they have really, really, really long fronts.
And that's cool.
```

(Real output, mishearing included: he says "trunks".)

For a reel with burned-in captions and overlays, `onscreen.txt` looks like this (illustrative):

```text
[0:00] 3 tips for your first job / Watch till the end!
[0:04] Number one,
[0:05] negotiate your offer
[0:41] Free guide / Link in bio
```

Through MCP, a single `watch_reel` tool call returns the caption, transcript, on-screen text, and 8 evenly spread frames as images.

## Install (macOS, Apple Silicon)

```sh
# 1. dependencies
uv tool install yt-dlp
uv tool install mlx-whisper --with imageio-ffmpeg     # or: brew install ffmpeg
# (if no system ffmpeg) expose the bundled one:
ln -sf "$(find ~/.local/share/uv/tools/mlx-whisper -name 'ffmpeg-macos-*' -type f | head -1)" ~/.local/bin/ffmpeg

# 2. OCR helper (Apple Vision, needs Xcode command line tools)
git clone https://github.com/zaid-akroush/watch-reel && cd watch-reel
swiftc -O ocr/reel-ocr.swift -o ~/.local/bin/reel-ocr

# 3. watch-reel itself
cargo install --path .
```

Make sure `~/.local/bin` and `~/.cargo/bin` are on your `PATH`. The first run downloads the Whisper model (~1.5 GB).

## Usage

```sh
watch-reel <url> [seconds-between-frames]   # default 1; use 0.5 for fast captions
watch-reel --mcp                            # MCP server over stdio
```

Output goes to `$WATCH_REEL_DIR/<id>/` (default `~/.cache/watch-reel/<id>/`).

### Claude Desktop (MCP)

Add to `~/Library/Application Support/Claude/claude_desktop_config.json`, then restart Claude:

```json
{
  "mcpServers": {
    "watch-reel": {
      "command": "/Users/YOU/.cargo/bin/watch-reel",
      "args": ["--mcp"],
      "env": { "PATH": "/Users/YOU/.local/bin:/usr/bin:/bin", "HOME": "/Users/YOU" }
    }
  }
}
```

Paste a reel link in chat and Claude calls `watch_reel`.

### Claude Code

```sh
claude mcp add watch-reel -- ~/.cargo/bin/watch-reel --mcp
```

Or skip MCP: Claude Code can run the CLI and read the output files directly.

## How it works

```
URL ─▶ yt-dlp ─▶ video (temp) ─┬─▶ ffmpeg frames ─▶ reel-ocr (Vision) ─▶ onscreen.txt
                               │                 └─────────────────────▶ frames/*.jpg
                               └─▶ ffmpeg 16k wav ─▶ mlx_whisper ──────▶ transcript.txt
                                   temp dir (incl. video) deleted on exit
```

- `src/main.rs`: the pipeline, CLI and a dependency-light MCP stdio server (`serde_json` + `base64` only).
- `ocr/reel-ocr.swift`: ~20 lines wrapping `VNRecognizeTextRequest`, reading lines top to bottom.
- If an anonymous download fails, it retries with Firefox cookies (`--cookies-from-browser firefox`), so log in to the site in Firefox for login-walled posts.

## Limits

- Frames are stills about 1 s apart, so it doesn't capture motion. Text that flashes for less than the interval can be missed.
- Audio becomes words only: no music, tone or sound effects.
- macOS on Apple Silicon only (MLX Whisper + Apple Vision). Swapping in `whisper.cpp` and Tesseract would make it portable.

## Responsible use

For personal use on content you're allowed to access. Respect each platform's terms of service and creators' rights. Don't redistribute downloaded media. `watch-reel` keeps only derived text and stills, never the video.

## License

MIT
