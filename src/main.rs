//! watch-reel <url> [seconds-between-frames]   — CLI: prints the output dir
//! watch-reel --mcp                             — MCP stdio server (Claude Desktop) with a `watch_reel` tool
//! Writes $WATCH_REEL_DIR/<id>/ (default ~/.cache/watch-reel/<id>/): frames/*.jpg, transcript.txt,
//! onscreen.txt, caption.txt. The video itself is deleted.
use base64::{Engine, engine::general_purpose::STANDARD as B64};
use serde_json::{Value, json};
use std::{env, fs, io::{BufRead, Write}, path::{Path, PathBuf}, process::{Command, Stdio, exit}};

/// Short id from a reel/post/shorts URL, e.g. instagram.com/reel/ABC123/?igsh=x -> ABC123.
fn reel_id(url: &str) -> Option<&str> {
    let path = url.split(['?', '#']).next()?;
    let segs: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
    segs.windows(2)
        .find(|w| matches!(w[0], "reel" | "reels" | "p" | "shorts"))
        .map(|w| w[1])
}

/// "[m:ss] text" per frame whose text differs from the previous frame's; blank frames skipped.
fn onscreen(lines: &[&str], every: f64) -> String {
    let mut out = String::new();
    let mut prev = "";
    for (i, line) in lines.iter().enumerate() {
        let line = line.trim();
        if !line.is_empty() && line != prev {
            let t = (i as f64 * every) as u64;
            out += &format!("[{}:{:02}] {line}\n", t / 60, t % 60);
        }
        prev = line;
    }
    out
}

/// `n` evenly spread picks from `items` (first and last included).
fn spread<T: Clone>(items: &[T], n: usize) -> Vec<T> {
    if items.len() <= n {
        return items.to_vec();
    }
    if n < 2 {
        return items[..n].to_vec();
    }
    (0..n).map(|i| items[i * (items.len() - 1) / (n - 1)].clone()).collect()
}

// Child stdout is discarded: in --mcp mode our stdout is the protocol channel.
fn run(cmd: &mut Command) -> bool {
    cmd.stdout(Stdio::null()).status().map(|s| s.success()).unwrap_or(false)
}

/// Deletes the temp dir (with the video) however we leave `process`.
struct TempDir(PathBuf);
impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Download, extract frames + audio, OCR, transcribe. Returns the output dir.
fn process(url: &str, every: f64) -> Result<PathBuf, String> {
    let id = reel_id(url).ok_or("not a reel/post/shorts URL")?;
    if !(every.is_finite() && every > 0.0) {
        return Err("interval must be a positive number".into());
    }
    let base = env::var_os("WATCH_REEL_DIR").map(PathBuf::from).unwrap_or_else(|| {
        let home = env::var_os("HOME").or_else(|| env::var_os("USERPROFILE")).unwrap_or_default();
        PathBuf::from(home).join(".cache").join("watch-reel")
    });
    let out = base.join(id);
    let frames = out.join("frames");
    let _ = fs::remove_dir_all(&frames); // a rerun with a different interval would leave stale frames
    fs::create_dir_all(&frames).map_err(|e| format!("mkdir {}: {e}", frames.display()))?;
    let tmp = TempDir(env::temp_dir().join(format!("watch-reel-{}-{id}", std::process::id())));
    fs::create_dir_all(&tmp.0).map_err(|e| format!("mkdir temp: {e}"))?;

    let caption = out.join("caption.txt");
    let ytdlp = |cookies: bool| {
        let _ = fs::remove_file(&caption); // --print-to-file appends; drop any stale copy
        let mut c = Command::new("yt-dlp");
        c.args(["-q", "--no-warnings", "--no-simulate", "-o"])
            .arg(tmp.0.join("v.%(ext)s"))
            .args(["--print-to-file", "%(uploader)s | %(duration)s s\n%(description)s"])
            .arg(&caption);
        if cookies {
            c.args(["--cookies-from-browser", "firefox"]);
        } else {
            c.stderr(Stdio::null());
        }
        run(c.arg(url))
    };
    // Anonymous first; Instagram often needs a login, so fall back to Firefox cookies.
    if !ytdlp(false) && !ytdlp(true) {
        return Err("download failed (log in to instagram.com in Firefox?)".into());
    }
    let vid = fs::read_dir(&tmp.0).ok().and_then(|d| {
        d.flatten().map(|e| e.path()).find(|p| p.file_stem().is_some_and(|s| s == "v"))
    }).ok_or("downloaded video not found")?;

    let ff = |extra: &[&str]| {
        let mut c = Command::new("ffmpeg");
        c.args(["-loglevel", "error", "-y", "-i"]).arg(&vid).args(extra);
        run(&mut c)
    };
    let frame_pat = frames.join("%03d.jpg");
    let vf = format!("fps=1/{every},scale=720:-2");
    if !ff(&["-vf", &vf, "-q:v", "4", frame_pat.to_str().unwrap()]) {
        return Err("frame extraction failed".into());
    }
    let jpgs = list_frames(&out);
    match ocr_command(&tmp.0).args(&jpgs).stderr(Stdio::null()).output() {
        Ok(o) if o.status.success() => {
            let text = String::from_utf8_lossy(&o.stdout);
            let _ = fs::write(out.join("onscreen.txt"), onscreen(&text.lines().collect::<Vec<_>>(), every));
        }
        _ => eprintln!("watch-reel: on-screen text skipped (no OCR helper: see README)"),
    }
    let wav = tmp.0.join("a.wav");
    if !ff(&["-vn", "-ac", "1", "-ar", "16000", wav.to_str().unwrap()]) {
        return Err("audio extraction failed".into());
    }
    let ok = run(transcribe_command().arg(&wav).arg("-o").arg(&tmp.0).stderr(Stdio::null()));
    if !ok || fs::copy(tmp.0.join("a.txt"), out.join("transcript.txt")).is_err() {
        return Err("transcription failed".into());
    }
    Ok(out)
}

/// OCR helper: prints one line of text per image argument, in order.
#[cfg(windows)]
fn ocr_command(tmp: &Path) -> Command {
    // Built-in Windows.Media.Ocr via PowerShell; the script ships inside the binary.
    let script = tmp.join("reel-ocr.ps1");
    let _ = fs::write(&script, include_str!("../ocr/reel-ocr.ps1"));
    let mut c = Command::new("powershell");
    c.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"]).arg(script);
    c
}
#[cfg(not(windows))]
fn ocr_command(_tmp: &Path) -> Command {
    Command::new("reel-ocr") // ocr/reel-ocr.swift (Apple Vision)
}

/// Whisper CLI that writes `<input stem>.txt` into the dir passed after `-o`.
#[cfg(target_os = "macos")]
fn transcribe_command() -> Command {
    let mut c = Command::new("mlx_whisper");
    c.args(["--model", "mlx-community/whisper-large-v3-turbo", "-f", "txt", "--verbose", "False"]);
    c
}
#[cfg(not(target_os = "macos"))]
fn transcribe_command() -> Command {
    // faster-whisper on CPU; int8 keeps it quick without a GPU or CUDA install.
    let mut c = Command::new("whisper-ctranslate2");
    c.args(["--model", "turbo", "--device", "cpu", "--compute_type", "int8", "-f", "txt", "--verbose", "False"]);
    c
}

fn list_frames(out: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = fs::read_dir(out.join("frames")).into_iter().flatten().flatten().map(|e| e.path()).collect();
    v.sort();
    v
}

/// MCP tools/call result: caption, transcript, on-screen text, and up to 8 frames as images.
fn tool_result(url: &str, every: f64) -> Value {
    let out = match process(url, every) {
        Ok(o) => o,
        Err(e) => return json!({ "isError": true, "content": [{ "type": "text", "text": e }] }),
    };
    let read = |f: &str| fs::read_to_string(out.join(f)).unwrap_or_default();
    let text = format!(
        "Saved in {}\n\n## Uploader | duration / caption\n{}\n## Transcript (what's said)\n{}\n## On-screen text (OCR, 1 line per change)\n{}\n## Frames\nEvenly spread stills follow, every {every}s sampling.",
        out.display(), read("caption.txt"), read("transcript.txt"), read("onscreen.txt")
    );
    let mut content = vec![json!({ "type": "text", "text": text })];
    for f in spread(&list_frames(&out), 8) {
        if let Ok(bytes) = fs::read(&f) {
            content.push(json!({ "type": "image", "mimeType": "image/jpeg", "data": B64.encode(bytes) }));
        }
    }
    json!({ "content": content })
}

fn mcp() {
    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout();
    for line in stdin.lock().lines().map_while(Result::ok) {
        let Ok(msg) = serde_json::from_str::<Value>(&line) else { continue };
        let Some(id) = msg.get("id").cloned() else { continue }; // notifications need no reply
        let params = &msg["params"];
        let reply = match msg["method"].as_str().unwrap_or("") {
            "initialize" => json!({ "result": {
                "protocolVersion": params["protocolVersion"].as_str().unwrap_or("2025-06-18"),
                "capabilities": { "tools": {} },
                "serverInfo": { "name": "watch-reel", "version": env!("CARGO_PKG_VERSION") },
            }}),
            "ping" => json!({ "result": {} }),
            "tools/list" => json!({ "result": { "tools": [{
                "name": "watch_reel",
                "description": "Watch an Instagram reel/post (or YouTube short): returns the spoken transcript, timestamped on-screen text (captions/overlays), caption, and evenly spread frames as images. Use whenever the user shares a reel link.",
                "inputSchema": { "type": "object", "required": ["url"], "properties": {
                    "url": { "type": "string", "description": "Reel/post/shorts URL" },
                    "interval": { "type": "number", "description": "Seconds between frames (default 1; 0.5 for fast captions)" },
                }},
            }]}}),
            "tools/call" if params["name"] == "watch_reel" => match params["arguments"]["url"].as_str() {
                Some(url) => json!({ "result": tool_result(url, params["arguments"]["interval"].as_f64().unwrap_or(1.0)) }),
                None => json!({ "error": { "code": -32602, "message": "missing url" } }),
            },
            m => json!({ "error": { "code": -32601, "message": format!("unknown method {m}") } }),
        };
        let mut reply = reply;
        reply["jsonrpc"] = json!("2.0");
        reply["id"] = id;
        let _ = writeln!(stdout, "{reply}");
        let _ = stdout.flush();
    }
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.get(1).is_some_and(|a| a == "--mcp") {
        return mcp();
    }
    let die = |msg: &str| -> ! {
        eprintln!("watch-reel: {msg}");
        exit(1)
    };
    let url = args.get(1).unwrap_or_else(|| die("usage: watch-reel <url> [seconds-between-frames] | --mcp"));
    // 1s default: burned-in captions change about once a second.
    let every: f64 = args.get(2).map_or(1.0, |s| s.parse().unwrap_or_else(|_| die("interval must be a number")));
    match process(url, every) {
        Ok(out) => println!("{}", out.display()),
        Err(e) => die(&e),
    }
}

#[cfg(test)]
mod tests {
    use super::{onscreen, process, reel_id, spread};
    // Regression: ISSUE-001 — interval <= 0 downloaded the video, then failed inside ffmpeg
    // Found by /qa on 2026-12-17
    #[test]
    fn rejects_bad_interval_before_download() {
        for every in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            assert_eq!(process("https://www.instagram.com/reel/ABC/", every), Err("interval must be a positive number".into()));
        }
    }
    #[test]
    fn onscreen_dedupes_and_stamps() {
        let lines = ["Hi there", "Hi there", "", "Next", "Next", "Bye"];
        assert_eq!(onscreen(&lines, 1.0), "[0:00] Hi there\n[0:03] Next\n[0:05] Bye\n");
        assert_eq!(onscreen(&["", "x"], 30.0), "[0:30] x\n");
    }
    #[test]
    fn spread_picks_evenly() {
        let v: Vec<u32> = (0..101).collect();
        assert_eq!(spread(&v, 5), vec![0, 25, 50, 75, 100]);
        assert_eq!(spread(&[1, 2, 3], 8), vec![1, 2, 3]);
        assert_eq!(spread::<u32>(&[], 8), Vec::<u32>::new());
    }
    #[test]
    fn ids() {
        assert_eq!(reel_id("https://www.instagram.com/reel/ABC123/?igsh=xyz"), Some("ABC123"));
        assert_eq!(reel_id("https://instagram.com/reels/DEF456"), Some("DEF456"));
        assert_eq!(reel_id("https://www.instagram.com/user/p/GHI789/"), Some("GHI789"));
        assert_eq!(reel_id("https://www.youtube.com/shorts/jNQXAC9IVRw"), Some("jNQXAC9IVRw"));
        assert_eq!(reel_id("https://www.instagram.com/someuser/"), None);
    }
}
