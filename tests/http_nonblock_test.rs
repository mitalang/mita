use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

fn free_port() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.local_addr().unwrap().port()
}

fn start_server(port: u16) -> Child {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let port_arg = port.to_string();
    let child = Command::new(env!("CARGO_BIN_EXE_mita"))
        .current_dir(&root)
        .args([
            "odomu.mita",
            "odomu/http.mita",
            "odomu/http_nonblock.mita",
            "examples/nonblock_server.mita",
            "--",
            &port_arg,
        ])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    while TcpStream::connect(("127.0.0.1", port)).is_err() {
        assert!(Instant::now() < deadline, "server did not start");
        std::thread::sleep(Duration::from_millis(20));
    }
    child
}

fn request(port: u16, path: &str) -> (String, Duration) {
    let start = Instant::now();
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    write!(
        stream,
        "GET {} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n",
        path
    )
    .unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).unwrap();
    (response, start.elapsed())
}

#[test]
fn idle_client_does_not_block_a_real_request() {
    let port = free_port();
    let mut child = start_server(port);

    let idle = TcpStream::connect(("127.0.0.1", port)).unwrap();
    std::thread::sleep(Duration::from_millis(100));

    let (response, elapsed) = request(port, "/hello");
    assert!(
        response.starts_with("HTTP/1.1 200"),
        "response: {}",
        response
    );
    assert!(response.contains("hello /hello"), "response: {}", response);
    assert!(
        elapsed < Duration::from_secs(5),
        "request took {:?}",
        elapsed
    );

    drop(idle);
    child.kill().ok();
}

#[test]
fn several_sequential_requests_work() {
    let port = free_port();
    let mut child = start_server(port);
    for path in ["/a", "/b", "/c"] {
        let (response, _) = request(port, path);
        assert!(response.starts_with("HTTP/1.1 200"), "{}", response);
        assert!(
            response.contains(&format!("hello {}", path)),
            "{}",
            response
        );
    }
    child.kill().ok();
}
