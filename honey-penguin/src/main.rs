use std::collections::VecDeque;
use std::env;
use std::fs::{File, OpenOptions};
use std::io::{self, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const HEADER_LIMIT: usize = 8 * 1024;
const REQUEST_LINE_LIMIT: usize = 1024;
const MAX_LOG_BYTES: u64 = 16 * 1024 * 1024;
const RATE_WINDOW: Duration = Duration::from_secs(10);
const RATE_THRESHOLD: usize = 10;
const LANDING_PAGE: &[u8] = b"<!doctype html><title>Test Portal</title><h1>Test Portal</h1>\n";
const NOT_FOUND: &[u8] = b"Not found\n";
const BAD_REQUEST: &[u8] = b"Bad request\n";
const METHOD_NOT_ALLOWED: &[u8] = b"Method not allowed\n";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MethodClass {
    Read,
    Other,
}

impl MethodClass {
    fn as_str(self) -> &'static str {
        match self {
            Self::Read => "read",
            Self::Other => "other",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PathClass {
    Root,
    Health,
    Other,
}

impl PathClass {
    fn as_str(self) -> &'static str {
        match self {
            Self::Root => "root",
            Self::Health => "health",
            Self::Other => "other",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct RequestMeta {
    method: MethodClass,
    path: PathClass,
    head_only: bool,
    status: u16,
    probe: bool,
    traversal: bool,
}

fn decode_path_once(path: &str) -> Vec<u8> {
    let bytes = path.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hex = |b: u8| (b as char).to_digit(16);
            if let (Some(high), Some(low)) = (hex(bytes[i + 1]), hex(bytes[i + 2])) {
                decoded.push(((high << 4) | low) as u8);
                i += 3;
                continue;
            }
        }
        decoded.push(bytes[i]);
        i += 1;
    }
    decoded.make_ascii_lowercase();
    decoded
}

fn suspicious_path(path: &str) -> (bool, bool) {
    let decoded = decode_path_once(path);
    let traversal = decoded
        .split(|&byte| byte == b'/' || byte == b'\\')
        .any(|segment| segment == b"..");
    let probe = [b"/admin".as_slice(), b"/.env", b"/wp-login.php"]
        .iter()
        .any(|prefix| {
            decoded == *prefix
                || (decoded.starts_with(prefix) && decoded.get(prefix.len()) == Some(&b'/'))
        });
    (probe, traversal)
}

fn classify_request_line(line: &str) -> Option<RequestMeta> {
    let mut parts = line.split_ascii_whitespace();
    let method = parts.next()?;
    let target = parts.next()?;
    let version = parts.next()?;
    if parts.next().is_some()
        || target.len() > REQUEST_LINE_LIMIT
        || !target.starts_with('/')
        || !matches!(version, "HTTP/1.0" | "HTTP/1.1")
    {
        return None;
    }

    let head_only = method == "HEAD";
    let method_class = match method {
        "GET" | "HEAD" => MethodClass::Read,
        _ => MethodClass::Other,
    };
    let path_only = target.split('?').next().unwrap_or_default();
    let (probe, traversal) = suspicious_path(path_only);
    let path = match path_only {
        "/" => PathClass::Root,
        "/healthz" => PathClass::Health,
        _ => PathClass::Other,
    };
    let status = match method {
        "GET" | "HEAD" if path != PathClass::Other => 200,
        "GET" | "HEAD" => 404,
        _ => 405,
    };

    Some(RequestMeta {
        method: method_class,
        path,
        head_only,
        status,
        probe,
        traversal,
    })
}

fn parse_request(buffer: &[u8]) -> Option<RequestMeta> {
    let header_end = buffer.windows(4).position(|window| window == b"\r\n\r\n")?;
    let request_line_end = buffer[..header_end]
        .windows(2)
        .position(|window| window == b"\r\n")
        .unwrap_or(header_end);
    if request_line_end > REQUEST_LINE_LIMIT {
        return None;
    }
    let request_line = std::str::from_utf8(&buffer[..request_line_end]).ok()?;
    classify_request_line(request_line)
}

#[derive(Default)]
struct RateTracker {
    recent: VecDeque<Instant>,
}

impl RateTracker {
    fn observe(&mut self, now: Instant, count_request: bool) -> bool {
        while self
            .recent
            .front()
            .is_some_and(|&time| now.saturating_duration_since(time) >= RATE_WINDOW)
        {
            self.recent.pop_front();
        }
        if !count_request {
            return false;
        }
        if self.recent.len() == RATE_THRESHOLD {
            self.recent.pop_front();
        }
        self.recent.push_back(now);
        self.recent.len() >= RATE_THRESHOLD
    }
}

fn json_event(meta: RequestMeta, timestamp: u64, high_rate: bool) -> String {
    let mut signals = Vec::new();
    if meta.status == 400 {
        signals.push("\"malformed\"");
    }
    if meta.probe {
        signals.push("\"sensitive_path_probe\"");
    }
    if meta.traversal {
        signals.push("\"path_traversal\"");
    }
    if high_rate {
        signals.push("\"high_rate\"");
    }
    format!(
        "{{\"time_unix\":{timestamp},\"method\":\"{}\",\"path\":\"{}\",\"status\":{},\"signals\":[{}]}}\n",
        meta.method.as_str(),
        meta.path.as_str(),
        meta.status,
        signals.join(",")
    )
}

fn response_parts(meta: RequestMeta) -> (u16, &'static str, &'static str, &'static [u8]) {
    match meta.status {
        200 if meta.path == PathClass::Health => (200, "OK", "text/plain; charset=utf-8", b"ok\n"),
        200 => (200, "OK", "text/html; charset=utf-8", LANDING_PAGE),
        404 => (404, "Not Found", "text/plain; charset=utf-8", NOT_FOUND),
        _ => (
            405,
            "Method Not Allowed",
            "text/plain; charset=utf-8",
            METHOD_NOT_ALLOWED,
        ),
    }
}

fn write_response<W: Write>(stream: &mut W, meta: RequestMeta) -> io::Result<()> {
    let (status, reason, content_type, body) = response_parts(meta);
    write!(
        stream,
        "HTTP/1.1 {status} {reason}\r\n\
         Content-Type: {content_type}\r\n\
         Content-Length: {}\r\n\
         Connection: close\r\n\
         X-Content-Type-Options: nosniff\r\n\r\n",
        body.len()
    )?;
    if !meta.head_only {
        stream.write_all(body)?;
    }
    stream.flush()
}

fn append_event(log: &mut File, meta: RequestMeta, tracker: &mut RateTracker) -> io::Result<()> {
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(io::Error::other)?
        .as_secs();
    let high_rate = tracker.observe(Instant::now(), meta.path != PathClass::Health);
    let event = json_event(meta, timestamp, high_rate);
    let current_size = log.metadata()?.len();
    if current_size.saturating_add(event.len() as u64) > MAX_LOG_BYTES {
        return Err(io::Error::other("event log size limit reached"));
    }
    log.write_all(event.as_bytes())?;
    log.sync_data()
}

fn read_headers(stream: &mut TcpStream) -> io::Result<Option<Vec<u8>>> {
    let deadline = Instant::now() + Duration::from_secs(3);
    let mut buffer = Vec::with_capacity(1024);
    let mut byte = [0_u8; 1];
    loop {
        if buffer.len() >= HEADER_LIMIT {
            return Ok(None);
        }
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Ok(None);
        }
        stream.set_read_timeout(Some(remaining))?;
        let count = stream.read(&mut byte)?;
        if count == 0 {
            return Ok(None);
        }
        buffer.push(byte[0]);
        if buffer.ends_with(b"\r\n\r\n") {
            return Ok(Some(buffer));
        }
    }
}

fn handle_connection(
    stream: &mut TcpStream,
    log: &mut File,
    tracker: &mut RateTracker,
) -> io::Result<()> {
    let headers = match read_headers(stream) {
        Ok(Some(headers)) => headers,
        Ok(None) | Err(_) => {
            let malformed = RequestMeta {
                method: MethodClass::Other,
                path: PathClass::Other,
                head_only: false,
                status: 400,
                probe: false,
                traversal: false,
            };
            append_event(log, malformed, tracker)?;
            return Ok(());
        }
    };
    let Some(meta) = parse_request(&headers) else {
        let malformed = RequestMeta {
            method: MethodClass::Other,
            path: PathClass::Other,
            head_only: false,
            status: 400,
            probe: false,
            traversal: false,
        };
        append_event(log, malformed, tracker)?;
        if let Err(error) = write!(
            stream,
            "HTTP/1.1 400 Bad Request\r\n\
             Content-Length: {}\r\n\
             Connection: close\r\n\r\n",
            BAD_REQUEST.len()
        )
        .and_then(|()| stream.write_all(BAD_REQUEST))
        {
            eprintln!("could not send malformed-request response: {error}");
        }
        return Ok(());
    };
    append_event(log, meta, tracker)?;
    if let Err(error) = write_response(stream, meta) {
        eprintln!("could not send HTTP response: {error}");
    }
    Ok(())
}

fn open_log(path: &Path) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.create(true).append(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(path)
}

fn run() -> io::Result<()> {
    let port = env::var("HONEY_PENGUIN_PORT")
        .unwrap_or_else(|_| "8080".to_owned())
        .parse::<u16>()
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidInput, error))?;
    let log_path = env::var_os("HONEY_PENGUIN_LOG")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| "honey-penguin-events.jsonl".into());
    let listener = TcpListener::bind(("127.0.0.1", port))?;
    let mut log = open_log(&log_path)?;
    let mut tracker = RateTracker::default();
    eprintln!(
        "Honey Penguin listening on {}; events: {}",
        listener.local_addr()?,
        log_path.display()
    );

    for incoming in listener.incoming() {
        match incoming {
            Ok(mut stream) => {
                handle_connection(&mut stream, &mut log, &mut tracker)?;
            }
            Err(error) => eprintln!("accept failed: {error}"),
        }
    }
    Ok(())
}

fn main() {
    if let Err(error) = run() {
        eprintln!("Honey Penguin stopped: {error}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_requests_without_retaining_user_supplied_path() {
        let headers = b"GET /?user=private HTTP/1.1\r\nAuthorization: secret\r\n\r\n";
        let meta = parse_request(headers).unwrap();
        assert_eq!(meta.path, PathClass::Root);
        let event = json_event(meta, 123, false);
        assert!(!event.contains("private"));
        assert!(!event.contains("secret"));
        assert_eq!(
            event,
            "{\"time_unix\":123,\"method\":\"read\",\"path\":\"root\",\"status\":200,\"signals\":[]}\n"
        );
    }

    #[test]
    fn returns_safe_classes_for_unknown_paths_and_methods() {
        let meta = parse_request(b"POST /admin HTTP/1.1\r\n\r\n").unwrap();
        assert_eq!(meta.method, MethodClass::Other);
        assert_eq!(meta.path, PathClass::Other);
        assert_eq!(meta.status, 405);
    }

    #[test]
    fn rejects_incomplete_malformed_and_oversized_request_lines() {
        assert!(parse_request(b"GET / HTTP/1.1\r\n").is_none());
        assert!(parse_request(b"G\xffT / HTTP/1.1\r\n\r\n").is_none());
        let oversized = format!("GET /{} HTTP/1.1\r\n\r\n", "a".repeat(1100));
        assert!(parse_request(oversized.as_bytes()).is_none());
    }

    #[test]
    fn categorizes_exact_health_endpoint_only() {
        let health = parse_request(b"GET /healthz HTTP/1.1\r\n\r\n").unwrap();
        let similar = parse_request(b"GET /healthz/extra HTTP/1.1\r\n\r\n").unwrap();
        assert_eq!(health.path, PathClass::Health);
        assert_eq!(similar.path, PathClass::Other);
    }

    #[test]
    fn response_body_is_not_sent_for_head() {
        let meta = RequestMeta {
            method: MethodClass::Read,
            path: PathClass::Root,
            head_only: true,
            status: 200,
            probe: false,
            traversal: false,
        };
        let mut response = Vec::new();
        write_response(&mut response, meta).unwrap();
        assert!(response.starts_with(b"HTTP/1.1 200 OK\r\n"));
        assert!(response.ends_with(b"\r\n\r\n"));
    }

    #[test]
    fn flags_probe_and_traversal_without_logging_target_or_query() {
        let meta =
            parse_request(b"GET /%61dmin/%2e%2E/secret?token=private HTTP/1.1\r\n\r\n").unwrap();
        assert!(meta.probe);
        assert!(meta.traversal);
        let event = json_event(meta, 42, false);
        assert!(event.contains("\"sensitive_path_probe\""));
        assert!(event.contains("\"path_traversal\""));
        assert!(!event.contains("secret"));
        assert!(!event.contains("private"));
        assert!(
            !classify_request_line("GET /administrator HTTP/1.1")
                .unwrap()
                .probe
        );
        assert!(
            !classify_request_line("GET /?path=/admin HTTP/1.1")
                .unwrap()
                .probe
        );
    }

    #[test]
    fn rate_tracking_is_bounded_and_expires_at_window_boundary() {
        let mut tracker = RateTracker::default();
        let start = Instant::now();
        for _ in 0..RATE_THRESHOLD - 1 {
            assert!(!tracker.observe(start, true));
        }
        assert!(!tracker.observe(start, false));
        assert!(tracker.observe(start, true));
        for _ in 0..100 {
            assert!(tracker.observe(start, true));
        }
        assert_eq!(tracker.recent.len(), RATE_THRESHOLD);
        assert!(!tracker.observe(start + RATE_WINDOW, true));
    }
}
