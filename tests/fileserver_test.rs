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
            "http.mita",
            "examples/fileserver.mita",
            "--",
            &port_arg,
            "examples/public",
        ])
        .stdout(Stdio::null())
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
    child.wait().ok();
}
