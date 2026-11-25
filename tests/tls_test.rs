use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

fn free_port() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.local_addr().unwrap().port()
}

fn tools_available() -> bool {
    ["openssl", "curl"].iter().all(|tool| {
        Command::new(tool)
            .arg("--version")
            .output()
            .map(|out| out.status.success())
            .unwrap_or(false)
    })
}

#[test]
fn https_server_accepts_tls_requests() {
    if !tools_available() {
        return;
    }
    let dir = std::env::temp_dir().join(format!(
        "mita-tls-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let cert = dir.join("cert.pem");
    let key = dir.join("key.pem");
    let status = Command::new("openssl")
        .args([
            "req",
            "-x509",
            "-newkey",
            "rsa:2048",
            "-nodes",
            "-keyout",
            key.to_str().unwrap(),
            "-out",
            cert.to_str().unwrap(),
            "-days",
            "1",
            "-subj",
            "/CN=localhost",
        ])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .unwrap();
    assert!(status.success());

    let port = free_port();
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut child = Command::new(env!("CARGO_BIN_EXE_mita"))
        .current_dir(&root)
        .args([
            "odomu.mita",
            "odomu/http.mita",
            "odomu/http_tls.mita",
            "examples/https_server.mita",
            "--",
            &port.to_string(),
            cert.to_str().unwrap(),
            key.to_str().unwrap(),
        ])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();

    let deadline = Instant::now() + Duration::from_secs(5);
    while TcpStream::connect(("127.0.0.1", port)).is_err() {
        assert!(Instant::now() < deadline, "https server did not start");
        std::thread::sleep(Duration::from_millis(20));
    }

    let out = Command::new("curl")
        .args([
            "-k",
            "-sS",
            "-o",
            "-",
            "-w",
            "\n%{http_code}",
            &format!("https://127.0.0.1:{}/hello", port),
        ])
        .output()
        .unwrap();
    assert!(out.status.success(), "curl failed");
    let body = String::from_utf8_lossy(&out.stdout);
    assert!(body.contains("hello https /hello"), "body: {body}");
    assert!(body.trim_end().ends_with("200"), "body: {body}");

    // A plain TCP client should not kill the TLS accept loop.
    let mut plain = TcpStream::connect(("127.0.0.1", port)).unwrap();
    plain
        .write_all(b"GET / HTTP/1.1\r\nHost: localhost\r\n\r\n")
        .unwrap();
    let mut ignored = Vec::new();
    let _ = plain.read_to_end(&mut ignored);
    drop(plain);

    let out = Command::new("curl")
        .args([
            "-k",
            "-sS",
            "-o",
            "-",
            "-w",
            "\n%{http_code}",
            &format!("https://127.0.0.1:{}/again", port),
        ])
        .output()
        .unwrap();
    assert!(String::from_utf8_lossy(&out.stdout).contains("hello https /again"));

    child.kill().ok();
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn https_fileserver_serves_static_files() {
    if !tools_available() {
        return;
    }
    let dir = std::env::temp_dir().join(format!(
        "mita-tls-files-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let cert = dir.join("cert.pem");
    let key = dir.join("key.pem");
    assert!(
        Command::new("openssl")
            .args([
                "req", "-x509", "-newkey", "rsa:2048", "-nodes",
                "-keyout", key.to_str().unwrap(),
                "-out", cert.to_str().unwrap(),
                "-days", "1", "-subj", "/CN=localhost",
            ])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .unwrap()
            .success()
    );
    let port = free_port();
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut child = Command::new(env!("CARGO_BIN_EXE_mita"))
        .current_dir(&root)
        .args([
            "odomu.mita",
            "odomu/http.mita",
            "odomu/http_tls.mita",
            "examples/fileserver.mita",
            "--",
            &port.to_string(),
            "examples/public",
            cert.to_str().unwrap(),
            key.to_str().unwrap(),
        ])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    while TcpStream::connect(("127.0.0.1", port)).is_err() {
        assert!(Instant::now() < deadline, "https fileserver did not start");
        std::thread::sleep(Duration::from_millis(20));
    }
    let out = Command::new("curl")
        .args([
            "-k",
            "-sS",
            &format!("https://127.0.0.1:{}/", port),
        ])
        .output()
        .unwrap();
    assert!(out.status.success());
    let body = String::from_utf8_lossy(&out.stdout);
    assert!(body.contains("MITA File Server"), "body: {body}");
    let _ = child.kill();
    let _ = std::fs::remove_dir_all(&dir);
}
