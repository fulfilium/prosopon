//! A file host on this machine's loopback, and a reader of it: what a page's host does for the program's `Get`.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::thread;

/// Serves the files under `dir` on a free loopback port for as long as the test runs, and answers the
/// address.
pub fn serve(dir: &Path) -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a free port");
    let at = listener.local_addr().expect("an address");
    let dir: PathBuf = dir.to_owned();
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let dir = dir.clone();
            thread::spawn(move || answer(stream, &dir));
        }
    });
    at
}

fn answer(mut stream: TcpStream, dir: &Path) {
    // The whole head is read before the reply, or closing the stream resets the reader.
    let mut head = Vec::new();
    let mut chunk = [0_u8; 1024];
    while !head.windows(4).any(|w| w == b"\r\n\r\n") {
        match stream.read(&mut chunk) {
            Ok(0) | Err(_) => return,
            Ok(read) => head.extend_from_slice(&chunk[..read]),
        }
    }
    let head = String::from_utf8_lossy(&head);
    let path = head
        .split_whitespace()
        .nth(1)
        .unwrap_or("/")
        .trim_start_matches('/');
    // The fixture holds plain names, so a path with a `..` names nothing of it.
    let file = (!path.split('/').any(|part| part == "..")).then(|| std::fs::read(dir.join(path)));
    let reply = match file {
        Some(Ok(body)) => [
            format!(
                "HTTP/1.1 200 OK\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
                body.len()
            )
            .into_bytes(),
            body,
        ]
        .concat(),
        Some(Err(_)) | None => {
            b"HTTP/1.1 404 Not Found\r\ncontent-length: 0\r\nconnection: close\r\n\r\n".to_vec()
        }
    };
    let _ = stream.write_all(&reply);
}

/// What the host answers: a body, a refusal with its status, or nothing.
pub enum Got {
    Body(Vec<u8>),
    Refused(u16),
    Unreached,
}

/// A GET of `http://<at><path>`.
pub fn get(at: SocketAddr, path: &str) -> Got {
    let mut stream = TcpStream::connect(at).expect("the host");
    write!(
        stream,
        "GET {path} HTTP/1.1\r\nhost: {at}\r\nconnection: close\r\n\r\n"
    )
    .expect("a request");
    let mut reply = Vec::new();
    stream.read_to_end(&mut reply).expect("a reply");
    let split = reply
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .expect("a header");
    let status: u16 = String::from_utf8_lossy(&reply[..split])
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .expect("a status");
    if status == 200 {
        Got::Body(reply[split + 4..].to_vec())
    } else {
        Got::Refused(status)
    }
}
