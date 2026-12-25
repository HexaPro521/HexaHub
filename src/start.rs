//! Starts programs. HexaAI is a small web server, so it is started once and shown in the browser.

use crate::find::Program;
use std::net::{SocketAddr, TcpStream};
use std::path::Path;
use std::process::{Child, Command};
use std::time::{Duration, Instant};

pub fn run(p: &Program, file: Option<&Path>) -> Result<Child, String> {
    let mut c = Command::new(&p.path);
    if let Some(f) = file {
        c.arg(f);
    }
    if let Some(d) = p.folder.as_deref().or(p.path.parent()) {
        c.current_dir(d);
    }
    c.spawn().map_err(|e| format!("{} cannot be started: {e}", p.path.display()))
}

/// Opens a web address, a folder or a file with what the system uses for it.
pub fn open(what: &str) -> Result<(), String> {
    let mut c = if cfg!(windows) {
        let mut c = Command::new("rundll32");
        c.args(["url.dll,FileProtocolHandler", what]);
        c
    } else {
        let mut c = Command::new(if cfg!(target_os = "macos") { "open" } else { "xdg-open" });
        c.arg(what);
        c
    };
    c.spawn().map(drop).map_err(|e| format!("This cannot be opened: {e}"))
}
/// Shows a file in its folder.
pub fn reveal(p: &Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // Explorer reads its line in its own way: the quotes must be only around the name.
        Command::new("explorer").raw_arg(format!("/select,\"{}\"", p.display())).spawn().map(drop).map_err(|e| e.to_string())
    }
    #[cfg(not(windows))]
    open(&p.parent().unwrap_or(p).to_string_lossy())
}

/// Where HexaAI listens, from its settings.
pub fn ai_address(settings: &str) -> SocketAddr {
    let get = |key: &str| {
        // Only the first part of the file; the players further down have ports of their own.
        let top = settings.lines().take_while(|l| !l.trim_start().starts_with('['));
        top.filter_map(|l| l.split_once('=')).find(|(k, _)| k.trim() == key).map(|(_, v)| v.split('#').next().unwrap_or("").trim().trim_matches('"').to_string())
    };
    let port = get("port").and_then(|p| p.parse().ok()).unwrap_or(8080);
    let host = get("host").and_then(|h| h.parse().ok()).filter(|h: &std::net::IpAddr| !h.is_unspecified());
    SocketAddr::new(host.unwrap_or([127, 0, 0, 1].into()), port)
}
/// Whether HexaAI answers there, and not some other program.
pub fn ai_answers(at: SocketAddr) -> bool {
    use std::io::{Read, Write};
    let ask = || -> std::io::Result<bool> {
        let mut s = TcpStream::connect_timeout(&at, Duration::from_millis(300))?;
        s.set_read_timeout(Some(Duration::from_millis(1500)))?;
        s.write_all(format!("GET / HTTP/1.1\r\nHost: {at}\r\nConnection: close\r\n\r\n").as_bytes())?;
        let mut b = vec![];
        let _ = s.take(20_000).read_to_end(&mut b);
        Ok(String::from_utf8_lossy(&b).contains("HexaAI"))
    };
    ask().unwrap_or(false)
}
pub fn ai_run(p: &Program) -> Result<Child, String> {
    let mut c = Command::new(&p.path);
    c.current_dir(p.folder.as_deref().or(p.path.parent()).unwrap_or(Path::new(".")));
    // The page is opened from here, once it is ready.
    c.env("HEXA_NO_BROWSER", "1");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        c.creation_flags(CREATE_NO_WINDOW);
    }
    c.spawn().map_err(|e| format!("HexaAI cannot be started: {e}"))
}
pub fn ai_wait(at: SocketAddr) -> bool {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(30) {
        if ai_answers(at) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    false
}
/// Ends HexaAI and the programs it has started for its models.
pub fn ai_stop(mut c: Child) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let _ = Command::new("taskkill").args(["/T", "/F", "/PID", &c.id().to_string()]).creation_flags(0x0800_0000).output();
    }
    let _ = c.kill();
    let _ = c.wait();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_address_of_the_ai() {
        let at = |t| ai_address(t).to_string();
        assert_eq!(at("host = \"127.0.0.1\"\nport = 9000 # mine\n[players.llama]\nport = 8081"), "127.0.0.1:9000");
        assert_eq!(at("[players.llama]\nport = 8081"), "127.0.0.1:8080");
        assert_eq!(at("host = \"0.0.0.0\""), "127.0.0.1:8080");
    }

    #[test]
    fn tells_the_ai_from_other_servers() {
        use std::io::{Read, Write};
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let at = l.local_addr().unwrap();
        let t = std::thread::spawn(move || {
            for page in ["<title>HexaAI</title>", "<title>Other</title>"] {
                let (mut s, _) = l.accept().unwrap();
                let _ = s.read(&mut [0; 1000]);
                let _ = write!(s, "HTTP/1.1 200 OK\r\n\r\n{page}");
            }
        });
        assert!(ai_answers(at));
        assert!(!ai_answers(at));
        t.join().unwrap();
        assert!(!ai_answers(at));
    }
}
