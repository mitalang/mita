use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

fn free_port() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.local_addr().unwrap().port()
}

fn request(port: u16, path: &str) -> String {
    request_method("GET", port, path)
}

fn request_method(method: &str, port: u16, path: &str) -> String {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    write!(
        stream,
        "{} {} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n",
        method, path
    )
    .unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).unwrap();
    response
}

#[test]
fn fileserver_serves_index_css_and_404() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let port = free_port();
    let port_arg = port.to_string();
    let mut child = Command::new(env!("CARGO_BIN_EXE_mita"))
        .current_dir(&root)
        .args([
            "odomu.mita",
            "odomu/http.mita",
            "examples/fileserver.mita",
            "--",
            &port_arg,
            "examples/public",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();

    let deadline = Instant::now() + Duration::from_secs(5);
    while TcpStream::connect(("127.0.0.1", port)).is_err() {
        assert!(Instant::now() < deadline, "fileserver did not start");
        std::thread::sleep(Duration::from_millis(20));
    }

    let index = request(port, "/");
    assert!(index.starts_with("HTTP/1.1 200"), "index: {}", index);
    assert!(index.contains("MITA File Server"), "index body");

    let css = request(port, "/style.css");
    assert!(css.starts_with("HTTP/1.1 200"), "css: {}", css);
    assert!(
        css.to_ascii_lowercase()
            .contains("content-type: text/css"),
        "css type: {}",
        css
    );

    let missing = request(port, "/missing");
    assert!(
        missing.starts_with("HTTP/1.1 404"),
        "missing: {}",
        missing
    );

    let traversal = request(port, "/../Cargo.toml");
    assert!(
        traversal.starts_with("HTTP/1.1 403"),
        "traversal: {}",
        traversal
    );
    assert!(
        !traversal.contains("name = \"mita\""),
        "traversal leaked Cargo.toml: {}",
        traversal
    );

    let post = request_method("POST", port, "/");
    assert!(post.starts_with("HTTP/1.1 405"), "post: {}", post);

    child.kill().ok();
    let mut log = String::new();
    if let Some(mut out) = child.stdout.take() {
        out.read_to_string(&mut log).unwrap();
    }
    child.wait().ok();

    assert!(
        log.contains("Server listening on 0.0.0.0:"),
        "missing startup log: {}",
        log
    );
    let index_len = std::fs::metadata(root.join("examples/public/index.html"))
        .unwrap()
        .len();
    let css_len = std::fs::metadata(root.join("examples/public/style.css"))
        .unwrap()
        .len();

    let index_line = log
        .lines()
        .find(|line| line.contains("\"GET / HTTP/1.1\" 200 "))
        .unwrap_or_else(|| panic!("missing index access log: {}", log));
    assert!(
        index_line.starts_with("127.0.0.1 - - ["),
        "index log is not CLF: {}",
        index_line
    );
    assert!(
        index_line.contains(&format!("\"GET / HTTP/1.1\" 200 {}", index_len)),
        "index log has wrong byte count: {}",
        index_line
    );

    assert!(
        log.contains(&format!("\"GET /style.css HTTP/1.1\" 200 {}", css_len)),
        "missing css access log: {}",
        log
    );
    assert!(
        log.contains("\"GET /missing HTTP/1.1\" 404 "),
        "missing 404 access log: {}",
        log
    );
    assert!(
        log.contains("\"GET /../Cargo.toml HTTP/1.1\" 403 "),
        "missing 403 access log: {}",
        log
    );
    assert!(
        log.contains("\"POST / HTTP/1.1\" 405 "),
        "missing 405 access log: {}",
        log
    );
}
