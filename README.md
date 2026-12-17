<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset=".github/logo-dark.svg">
    <img src=".github/logo-light.svg" alt="watch-reel" height="72">
  </picture>
</p>

<p align="center">
  <b>Turn short-form videos into context an LLM can actually read.</b><br>
  Paste a Reel, Short or post link. You get what's said, what's written on screen, and what it looks like. Everything runs on your computer.
</p>

<p align="center">
  <a href="#install"><b>Install</b></a> ·
  <a href="#usage">Usage</a> ·
  <a href="#use-it-from-claude">Claude setup</a> ·
  <a href="#how-it-works">How it works</a>
</p>

<p align="center">
  <a href="https://github.com/zaid-akroush/watch-reel/releases/latest"><img alt="Version 0.2.0" src="https://img.shields.io/badge/version-0.2.0-e1306c"></a>
  <a href="LICENSE"><img alt="MIT license" src="https://img.shields.io/badge/license-MIT-blue"></a>
  <a href="https://github.com/zaid-akroush/watch-reel/actions/workflows/build.yml"><img alt="Build status" src="https://github.com/zaid-akroush/watch-reel/actions/workflows/build.yml/badge.svg"></a>
  <img alt="Windows and macOS" src="https://img.shields.io/badge/platform-Windows%20%7C%20macOS-555">
  <img alt="Built with Rust" src="https://img.shields.io/badge/built%20with-Rust-b7410e">
  <img alt="MCP server" src="https://img.shields.io/badge/MCP-server-6b5bd6">
  <img alt="Runs offline" src="https://img.shields.io/badge/runs-locally-2e7d32">
</p>

## What you get

LLMs can't watch video. `watch-reel` turns one into three files a model can read:

| Output | What it captures | macOS | Windows |
|---|---|---|---|
| `transcript.txt` | everything that's **said** | MLX Whisper (Apple Silicon) | faster-whisper on CPU |
| `onscreen.txt` | everything that's **written**: captions, titles, overlays, code, with timestamps | Apple Vision OCR | Windows OCR (built in) |
| `frames/*.jpg` | what it **looks like** | ffmpeg, 1 frame a second | same |

It also saves `caption.txt`, the uploader and the post's own caption. The video is deleted after processing.

It ships as a **CLI** and as an **MCP server**, so Claude Desktop, Claude Code or any MCP client can watch a video when you paste a link.

## Example

```console
$ watch-reel https://www.instagram.com/reel/Dg_ZZM7R3BE/
C:\Users\you\.cache\watch-reel\Dg_ZZM7R3BE

$ cat transcript.txt
If somebody doesn't respond to your LinkedIn note and you really want to work at this company,
I would go ahead and get the Hermes email format, Hermes company email format.
I use RocketReach 90% of the time.

$ cat onscreen.txt
[0:00] HOW TO BREAK INTO YOUR / DREAM COMPANIES4 / (step-by-step) / Kristin Politte @
[0:02] and you really want / Kristin
[0:03] to work at this company / Kristin Politte@-w
```

Through MCP, one `watch_reel` tool call returns the caption, transcript, on-screen text and 8 evenly spread frames as images.

## Install

### Windows

```powershell
# 1. dependencies
winget install Gyan.FFmpeg
uv tool install yt-dlp
uv tool install -p 3.12 whisper-ctranslate2

# 2. watch-reel itself (needs Rust: https://rustup.rs)
cargo install --git https://github.com/zaid-akroush/watch-reel
```

Or download `watch-reel.exe` from [Releases](https://github.com/zaid-akroush/watch-reel/releases/latest) and put it on your `PATH`.

On-screen text uses the OCR engine built into Windows 10 and 11, so there is nothing else to install. It reads the languages installed in Settings › Time & language. Transcription runs on the CPU. The first run downloads the Whisper turbo model (about 1.6 GB).

### macOS (Apple Silicon)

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

Make sure `~/.local/bin` and `~/.cargo/bin` are on your `PATH`. The first run downloads the Whisper model (about 1.5 GB).

## Usage

```sh
watch-reel <url> [seconds-between-frames]   # default 1; use 0.5 for fast captions
watch-reel --mcp                            # MCP server over stdio
```

Output goes to `$WATCH_REEL_DIR/<id>/`, by default `~/.cache/watch-reel/<id>/` (`%USERPROFILE%\.cache\watch-reel\<id>\` on Windows).

## Use it from Claude

### Claude Code

```sh
claude mcp add watch-reel -- watch-reel --mcp
```

Or skip MCP: Claude Code can run the CLI and read the output files directly.

### Claude Desktop

Add this to `claude_desktop_config.json`, then restart Claude. The file is in `~/Library/Application Support/Claude/` on macOS and `%APPDATA%\Claude\` on Windows.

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

On Windows use `"command": "C:\\Users\\YOU\\.cargo\\bin\\watch-reel.exe"` and drop the `env` block. Paste a reel link in chat and Claude calls `watch_reel`.

## How it works

```
URL ─▶ yt-dlp ─▶ video (temp) ─┬─▶ ffmpeg frames ─▶ OCR ─────▶ onscreen.txt
                               │                 └──────────▶ frames/*.jpg
                               └─▶ ffmpeg 16k wav ─▶ Whisper ─▶ transcript.txt
                                   temp dir (incl. video) deleted on exit
```

- `src/main.rs`: the pipeline, the CLI and a small MCP stdio server (`serde_json` and `base64` only).
- `ocr/reel-ocr.swift`: about 20 lines wrapping Apple Vision's `VNRecognizeTextRequest`.
- `ocr/reel-ocr.ps1`: the Windows counterpart, using `Windows.Media.Ocr`. It is compiled into the binary and runs through PowerShell.
- If an anonymous download fails, it retries with Firefox cookies (`--cookies-from-browser firefox`). Log in to the site in Firefox to read login-walled posts.

## Limits

- Frames are stills about 1 s apart, so motion is lost. Text that flashes for less than the interval can be missed.
- Audio becomes words only: no music, tone or sound effects.
- Windows OCR is weaker than Apple Vision on small or stylised text.
- Linux builds and transcribes with `whisper-ctranslate2`, but has no OCR helper yet.

## Responsible use

For personal use on content you're allowed to access. Respect each platform's terms of service and creators' rights. Don't redistribute downloaded media. `watch-reel` keeps only derived text and stills, never the video.

## License

MIT
