use std::collections::HashMap;
use std::fs::File;
use std::io::{self, BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;

/// Serves the opened video over `http://127.0.0.1` with byte ranges.
///
/// The webviews cannot all stream a custom URI scheme into their media stack (WebKitGTK hands
/// `<video>` sources to GStreamer, which only knows real protocols), so the preview goes
/// through loopback HTTP instead. Each file is reachable only through an unguessable token and
/// only the most recently shared file is served.
pub struct MediaServer {
    port: u16,
    files: Arc<Mutex<HashMap<String, PathBuf>>>,
}

impl MediaServer {
    /// Binds a random loopback port and serves requests on background threads.
    ///
    /// # Errors
    /// The socket error when no port can be bound.
    pub fn start() -> io::Result<Self> {
        let listener = TcpListener::bind(("127.0.0.1", 0))?;
        let port = listener.local_addr()?.port();
        let files: Arc<Mutex<HashMap<String, PathBuf>>> = Arc::default();
        let shared = Arc::clone(&files);

        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let files = Arc::clone(&shared);
                thread::spawn(move || {
                    let _ = handle(stream, &files);
                });
            }
        });

        Ok(Self { port, files })
    }

    /// Makes `path` the only file served.
    ///
    /// # Returns
    /// The URL to give to the `<video>` element.
    ///
    /// # Errors
    /// A message when no random token can be generated.
    pub fn share(&self, path: &Path) -> Result<String, String> {
        let mut bytes = [0u8; 16];
        getrandom::fill(&mut bytes).map_err(|error| error.to_string())?;
        let token: String = bytes.iter().map(|b| format!("{b:02x}")).collect();

        let mut files = self
            .files
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        files.clear();
        files.insert(token.clone(), path.to_path_buf());
        Ok(format!("http://127.0.0.1:{}/{token}", self.port))
    }
}

/// Parses a single `Range: bytes=…` value against a file of `size` bytes.
///
/// # Returns
/// The inclusive byte span, or `None` when the range cannot be satisfied.
pub fn parse_range(value: &str, size: u64) -> Option<(u64, u64)> {
    let spec = value.trim().strip_prefix("bytes=")?;
    if spec.contains(',') || size == 0 {
        return None;
    }
    let (start, end) = spec.split_once('-')?;
    let (start, end) = match (start.trim(), end.trim()) {
        ("", suffix) => {
            let length: u64 = suffix.parse().ok()?;
            (size.saturating_sub(length), size - 1)
        }
        (start, "") => (start.parse().ok()?, size - 1),
        (start, end) => (start.parse().ok()?, end.parse::<u64>().ok()?.min(size - 1)),
    };
    (start <= end && start < size).then_some((start, end))
}

fn content_type(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("mp4" | "m4v") => "video/mp4",
        Some("mov") => "video/quicktime",
        Some("webm") => "video/webm",
        Some("mkv") => "video/x-matroska",
        Some("ts" | "m2ts" | "mts") => "video/mp2t",
        Some("avi") => "video/x-msvideo",
        _ => "application/octet-stream",
    }
}

fn respond(stream: &mut TcpStream, status: &str) -> io::Result<()> {
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
    )
}

fn handle(mut stream: TcpStream, files: &Mutex<HashMap<String, PathBuf>>) -> io::Result<()> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut request_line = String::new();
    reader.by_ref().take(8192).read_line(&mut request_line)?;
    let mut range = None;
    loop {
        let mut line = String::new();
        if reader.by_ref().take(8192).read_line(&mut line)? == 0 || line.trim().is_empty() {
            break;
        }
        if let Some((name, value)) = line.split_once(':') {
            if name.trim().eq_ignore_ascii_case("range") {
                range = Some(value.trim().to_string());
            }
        }
    }

    let mut parts = request_line.split_whitespace();
    let (method, target) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
    if method != "GET" && method != "HEAD" {
        return respond(&mut stream, "405 Method Not Allowed");
    }
    let path = files
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .get(target.trim_start_matches('/'))
        .cloned();
    let Some(path) = path else {
        return respond(&mut stream, "404 Not Found");
    };
    let mut file = File::open(&path)?;
    let size = file.metadata()?.len();

    let (status, start, end) = match range {
        Some(value) => match parse_range(&value, size) {
            Some((start, end)) => ("206 Partial Content", start, end),
            None => {
                return write!(stream, "HTTP/1.1 416 Range Not Satisfiable\r\nContent-Range: bytes */{size}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
            }
        },
        None => ("200 OK", 0, size.saturating_sub(1)),
    };
    let length = if size == 0 { 0 } else { end - start + 1 };

    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: {}\r\nContent-Length: {length}\r\nAccept-Ranges: bytes\r\nCache-Control: no-store\r\nConnection: close\r\n",
        content_type(&path)
    )?;
    if status.starts_with("206") {
        write!(stream, "Content-Range: bytes {start}-{end}/{size}\r\n")?;
    }
    stream.write_all(b"\r\n")?;
    if method == "GET" {
        file.seek(SeekFrom::Start(start))?;
        io::copy(&mut file.take(length), &mut stream)?;
    }
    stream.flush()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_ranges() {
        assert_eq!(parse_range("bytes=0-99", 1000), Some((0, 99)));
        assert_eq!(parse_range("bytes=900-", 1000), Some((900, 999)));
        assert_eq!(parse_range("bytes=-100", 1000), Some((900, 999)));
        assert_eq!(parse_range("bytes=990-5000", 1000), Some((990, 999)));
        assert_eq!(parse_range("bytes=1000-", 1000), None);
        assert_eq!(parse_range("bytes=0-1,5-9", 1000), None);
        assert_eq!(parse_range("items=0-1", 1000), None);
    }

    #[test]
    fn serves_only_the_shared_file_with_ranges() {
        let dir = std::env::temp_dir().join(format!("vidmix-serve-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("clip.mp4");
        std::fs::write(&path, b"0123456789").unwrap();

        let server = MediaServer::start().unwrap();
        let url = server.share(&path).unwrap();
        let target = url.trim_start_matches(&format!("http://127.0.0.1:{}", server.port));
        let get = |target: &str, range: &str| {
            let mut stream = TcpStream::connect(("127.0.0.1", server.port)).unwrap();
            write!(stream, "GET {target} HTTP/1.1\r\nHost: x\r\n{range}\r\n").unwrap();
            let mut response = String::new();
            stream.read_to_string(&mut response).unwrap();
            response
        };

        let partial = get(target, "Range: bytes=2-5\r\n");
        assert!(partial.starts_with("HTTP/1.1 206"));
        assert!(partial.contains("Content-Range: bytes 2-5/10"));
        assert!(partial.ends_with("\r\n\r\n2345"));
        assert!(get(target, "").ends_with("0123456789"));
        assert!(get("/not-the-token", "").starts_with("HTTP/1.1 404"));

        server.share(&dir.join("other.mp4")).unwrap();
        assert!(get(target, "").starts_with("HTTP/1.1 404"));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
