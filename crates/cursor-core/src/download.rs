//! Downloads over HTTPS and checks what arrived.

use std::fs::File;
use std::io::{self, Read, Write};
use std::path::Path;
use std::time::Duration;

use sha2::{Digest, Sha256};
use ureq::Agent;

#[derive(Debug)]
pub enum DownloadError {
    Network(String),
    /// Not the file the list names: its size or SHA-256 differs.
    WrongFile,
    /// The disk.
    Io(io::Error),
}

/// Downloads `url` to `to`. After an error there is no file.
pub fn fetch(url: &str, to: &Path, sha256: &str, size: u64, progress: &dyn Fn(u64)) -> Result<(), DownloadError> {
    let result = open(url).and_then(|body| store(body, to, sha256, size, progress));
    if result.is_err() {
        let _ = std::fs::remove_file(to);
    }
    result
}

/// The bytes at `url`, `max` at most.
pub fn read(url: &str, max: u64) -> Result<Vec<u8>, DownloadError> {
    let mut out = Vec::new();
    open(url)?
        .take(max + 1)
        .read_to_end(&mut out)
        .map_err(|e| DownloadError::Network(e.to_string()))?;
    if out.len() as u64 > max {
        Err(DownloadError::WrongFile)
    } else {
        Ok(out)
    }
}

fn open(url: &str) -> Result<impl Read, DownloadError> {
    // plain HTTP only from this PC, for tests
    let local = url.starts_with("http://127.0.0.1:");
    let mut config = Agent::config_builder()
        .https_only(!local)
        .user_agent("rustycursor")
        .timeout_connect(Some(Duration::from_secs(10)))
        .timeout_recv_response(Some(Duration::from_secs(20)))
        .timeout_per_read(Some(Duration::from_secs(30)));
    if local {
        config = config.max_redirects(0).proxy(None);
    }
    let agent: Agent = config.build().into();
    let response = agent
        .get(url)
        .call()
        .map_err(|e| DownloadError::Network(e.to_string()))?;
    Ok(response.into_body().into_reader())
}

fn store(body: impl Read, to: &Path, sha256: &str, size: u64, progress: &dyn Fn(u64)) -> Result<(), DownloadError> {
    let mut body = body.take(size + 1);
    let mut file = File::create(to).map_err(DownloadError::Io)?;
    let (mut hash, mut done, mut buffer) = (Sha256::new(), 0, vec![0; 64 * 1024]);
    loop {
        let n = body
            .read(&mut buffer)
            .map_err(|e| DownloadError::Network(e.to_string()))?;
        if n == 0 {
            break;
        }
        file.write_all(&buffer[..n]).map_err(DownloadError::Io)?;
        hash.update(&buffer[..n]);
        done += n as u64;
        progress(done);
    }
    let got: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
    if done != size || !got.eq_ignore_ascii_case(sha256) {
        return Err(DownloadError::WrongFile);
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::io::Write;
    use std::net::TcpListener;

    /// A server on this PC that answers one request with `body`.
    pub(crate) fn serve(body: Vec<u8>) -> String {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/file", l.local_addr().unwrap());
        std::thread::spawn(move || {
            let (mut s, _) = l.accept().unwrap();
            let _ = s.read(&mut [0; 4096]);
            let _ = write!(
                s,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = s.write_all(&body);
        });
        url
    }

    const HELLO: &str = "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824";

    #[test]
    fn the_right_file_arrives() {
        let d = tempfile::tempdir().unwrap();
        let to = d.path().join("f");
        let seen = std::cell::Cell::new(0);
        fetch(&serve(b"hello".to_vec()), &to, HELLO, 5, &|n| seen.set(n)).unwrap();
        assert_eq!((std::fs::read(&to).unwrap(), seen.get()), (b"hello".to_vec(), 5));
    }

    #[test]
    fn wrong_hash_leaves_no_file() {
        let d = tempfile::tempdir().unwrap();
        let to = d.path().join("f");
        let r = fetch(&serve(b"HELLO".to_vec()), &to, HELLO, 5, &|_| {});
        assert!(matches!(r, Err(DownloadError::WrongFile)));
        assert!(!to.exists());
    }

    #[test]
    fn more_bytes_than_announced_is_refused() {
        let d = tempfile::tempdir().unwrap();
        let to = d.path().join("f");
        let r = fetch(&serve(vec![0; 100_000]), &to, HELLO, 5, &|n| assert!(n <= 6));
        assert!(matches!(r, Err(DownloadError::WrongFile)));
        assert!(!to.exists());
    }

    #[test]
    fn plain_http_is_refused_elsewhere() {
        let d = tempfile::tempdir().unwrap();
        for url in ["http://example.com/", "http://127.0.0.1.example.com/", "file:///c:/x"] {
            assert!(
                matches!(
                    fetch(url, &d.path().join("f"), HELLO, 5, &|_| {}),
                    Err(DownloadError::Network(_))
                ),
                "{url}"
            );
        }
    }
}
