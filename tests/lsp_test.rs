use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

struct Server {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
}

impl Server {
    fn spawn() -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_mita"))
            .arg("lsp")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn mita lsp");
        let stdin = child.stdin.take().unwrap();
        let stdout = BufReader::new(child.stdout.take().unwrap());
        Server {
            child,
            stdin,
            stdout,
        }
    }

    fn send(&mut self, body: &str) {
        write!(
            self.stdin,
            "Content-Length: {}\r\n\r\n{}",
            body.len(),
            body
        )
        .unwrap();
        self.stdin.flush().unwrap();
    }

    fn recv(&mut self) -> String {
        let mut len = None;
        loop {
            let mut header = String::new();
            self.stdout.read_line(&mut header).unwrap();
            let header = header.trim_end_matches(['\r', '\n']);
            if header.is_empty() {
                break;
            }
            if let Some((name, value)) = header.split_once(':') {
                if name.eq_ignore_ascii_case("content-length") {
                    len = Some(value.trim().parse::<usize>().unwrap());
                }
            }
        }
        let mut body = vec![0u8; len.expect("content length")];
        self.stdout.read_exact(&mut body).unwrap();
        String::from_utf8(body).unwrap()
    }

    fn finish(mut self) -> i32 {
        drop(self.stdin);
        let status = self.child.wait().unwrap();
        status.code().unwrap_or(-1)
    }
}

fn initialize(server: &mut Server) {
    server.send(r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#);
    let response = server.recv();
    assert!(response.contains("completionProvider"), "{response}");
    assert!(response.contains("textDocumentSync"), "{response}");
    server.send(r#"{"jsonrpc":"2.0","method":"initialized","params":{}}"#);
}

#[test]
fn initialize_and_shutdown() {
    let mut server = Server::spawn();
    initialize(&mut server);
    server.send(r#"{"jsonrpc":"2.0","id":2,"method":"shutdown","params":{}}"#);
    let response = server.recv();
    assert!(response.contains("\"result\":null"), "{response}");
    server.send(r#"{"jsonrpc":"2.0","method":"exit"}"#);
    assert_eq!(server.finish(), 0);
}

#[test]
fn diagnostics_track_unclosed_parens() {
    let mut server = Server::spawn();
    initialize(&mut server);
    server.send(
        r#"{"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{"uri":"file:///a.mita","languageId":"mita","version":1,"text":"(celi 1 2"}}}"#,
    );
    let response = server.recv();
    assert!(response.contains("publishDiagnostics"), "{response}");
    assert!(response.contains("unclosed"), "{response}");

    server.send(
        r#"{"jsonrpc":"2.0","method":"textDocument/didChange","params":{"textDocument":{"uri":"file:///a.mita","version":2},"contentChanges":[{"text":"(celi 1 2)"}]}}"#,
    );
    let response = server.recv();
    assert!(response.contains("\"diagnostics\":[]"), "{response}");

    server.send(
        r#"{"jsonrpc":"2.0","method":"textDocument/didChange","params":{"textDocument":{"uri":"file:///a.mita","version":3},"contentChanges":[{"text":"(celi 1 2))"}]}}"#,
    );
    let response = server.recv();
    assert!(response.contains("unmatched"), "{response}");
}

#[test]
fn parser_errors_become_diagnostics() {
    let mut server = Server::spawn();
    initialize(&mut server);
    server.send(
        r#"{"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{"uri":"file:///b.mita","languageId":"mita","version":1,"text":"(1 . 2 3)"}}}"#,
    );
    let response = server.recv();
    assert!(response.contains("publishDiagnostics"), "{response}");
    assert!(response.contains("\"message\":"), "{response}");
}

#[test]
fn completion_uses_the_current_prefix() {
    let mut server = Server::spawn();
    initialize(&mut server);
    server.send(
        r#"{"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{"uri":"file:///c.mita","languageId":"mita","version":1,"text":"(ce"}}}"#,
    );
    let _ = server.recv();
    server.send(
        r#"{"jsonrpc":"2.0","id":3,"method":"textDocument/completion","params":{"textDocument":{"uri":"file:///c.mita"},"position":{"line":0,"character":3}}}"#,
    );
    let response = server.recv();
    assert!(response.contains("\"label\":\"celi\""), "{response}");
    assert!(!response.contains("\"label\":\"tigadala\""), "{response}");

    server.send(
        r#"{"jsonrpc":"2.0","id":4,"method":"textDocument/completion","params":{"textDocument":{"uri":"file:///c.mita"},"position":{"line":0,"character":0}}}"#,
    );
    let response = server.recv();
    assert!(response.contains("\"label\":\"tigadala\""), "{response}");
}

#[test]
fn unknown_requests_get_an_error() {
    let mut server = Server::spawn();
    initialize(&mut server);
    server.send(r#"{"jsonrpc":"2.0","id":8,"method":"workspace/unknown","params":{}}"#);
    let response = server.recv();
    assert!(response.contains("\"code\":-32601"), "{response}");
    assert!(response.contains("method not found"), "{response}");
    server.send(r#"{"jsonrpc":"2.0","id":9,"method":"shutdown","params":{}}"#);
    let _ = server.recv();
    server.send(r#"{"jsonrpc":"2.0","method":"exit"}"#);
    assert_eq!(server.finish(), 0);
}

#[test]
fn exit_without_shutdown_returns_one() {
    let mut server = Server::spawn();
    initialize(&mut server);
    server.send(r#"{"jsonrpc":"2.0","method":"exit"}"#);
    assert_eq!(server.finish(), 1);
}

#[test]
fn hover_definition_references_and_rename() {
    let mut server = Server::spawn();
    initialize(&mut server);
    server.send(
        r#"{"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{"uri":"file:///d.mita","languageId":"mita","version":1,"text":"(sada ((f (muhe (x) (celi x 1)))))\n(f 2)"}}}"#,
    );
    let _ = server.recv();

    server.send(
        r#"{"jsonrpc":"2.0","id":3,"method":"textDocument/hover","params":{"textDocument":{"uri":"file:///d.mita"},"position":{"line":1,"character":1}}}"#,
    );
    let response = server.recv();
    assert!(response.contains("defined at 1:9"), "{response}");

    server.send(
        r#"{"jsonrpc":"2.0","id":4,"method":"textDocument/definition","params":{"textDocument":{"uri":"file:///d.mita"},"position":{"line":1,"character":1}}}"#,
    );
    let response = server.recv();
    assert!(response.contains("\"line\":0"), "{response}");
    assert!(response.contains("\"character\":8"), "{response}");

    server.send(
        r#"{"jsonrpc":"2.0","id":5,"method":"textDocument/references","params":{"textDocument":{"uri":"file:///d.mita"},"position":{"line":1,"character":1},"context":{"includeDeclaration":true}}}"#,
    );
    let response = server.recv();
    assert!(response.matches("\"uri\"").count() >= 2, "{response}");

    server.send(
        r#"{"jsonrpc":"2.0","id":6,"method":"textDocument/rename","params":{"textDocument":{"uri":"file:///d.mita"},"position":{"line":1,"character":1},"newName":"g"}}"#,
    );
    let response = server.recv();
    assert!(response.matches("\"newText\":\"g\"").count() >= 2, "{response}");

    server.send(
        r#"{"jsonrpc":"2.0","id":7,"method":"textDocument/hover","params":{"textDocument":{"uri":"file:///d.mita"},"position":{"line":0,"character":22}}}"#,
    );
    let response = server.recv();
    assert!(response.contains("builtin"), "{response}");

    server.send(r#"{"jsonrpc":"2.0","id":8,"method":"shutdown","params":{}}"#);
    let _ = server.recv();
    server.send(r#"{"jsonrpc":"2.0","method":"exit"}"#);
    assert_eq!(server.finish(), 0);
}

#[test]
fn navigation_spans_open_documents() {
    let mut server = Server::spawn();
    initialize(&mut server);
    server.send(
        r#"{"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{"uri":"file:///lib.mita","languageId":"mita","version":1,"text":"(sada ((shared (muhe () 1))))"}}}"#,
    );
    let _ = server.recv();
    server.send(
        r#"{"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{"uri":"file:///use.mita","languageId":"mita","version":1,"text":"(shared)"}}}"#,
    );
    let _ = server.recv();

    server.send(
        r#"{"jsonrpc":"2.0","id":10,"method":"textDocument/definition","params":{"textDocument":{"uri":"file:///use.mita"},"position":{"line":0,"character":1}}}"#,
    );
    let response = server.recv();
    assert!(response.contains("file:///lib.mita"), "{response}");

    server.send(
        r#"{"jsonrpc":"2.0","id":11,"method":"textDocument/references","params":{"textDocument":{"uri":"file:///use.mita"},"position":{"line":0,"character":1}}}"#,
    );
    let response = server.recv();
    assert!(response.contains("file:///lib.mita"), "{response}");
    assert!(response.contains("file:///use.mita"), "{response}");

    server.send(
        r#"{"jsonrpc":"2.0","id":12,"method":"textDocument/rename","params":{"textDocument":{"uri":"file:///use.mita"},"position":{"line":0,"character":1},"newName":"renamed"}}"#,
    );
    let response = server.recv();
    assert!(response.contains("file:///lib.mita"), "{response}");
    assert!(response.contains("file:///use.mita"), "{response}");
    assert!(response.contains("\"newText\":\"renamed\""), "{response}");

    server.send(r#"{"jsonrpc":"2.0","id":13,"method":"shutdown","params":{}}"#);
    let _ = server.recv();
    server.send(r#"{"jsonrpc":"2.0","method":"exit"}"#);
    assert_eq!(server.finish(), 0);
}

#[test]
fn navigation_indexes_closed_workspace_files() {
    let dir = std::env::temp_dir().join(format!(
        "mita-lsp-workspace-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("lib.mita"),
        "(sada ((shared (muhe () 1))))\n",
    )
    .unwrap();
    std::fs::write(dir.join("use.mita"), "(shared)\n").unwrap();

    let mut server = Server::spawn();
    let root = format!("file://{}", dir.display());
    server.send(&format!(
        r#"{{"jsonrpc":"2.0","id":1,"method":"initialize","params":{{"rootUri":"{}"}}}}"#,
        root
    ));
    let response = server.recv();
    assert!(response.contains("hoverProvider"), "{response}");
    server.send(r#"{"jsonrpc":"2.0","method":"initialized","params":{}}"#);
    server.send(
        r#"{"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{"uri":"file:///use.mita","languageId":"mita","version":1,"text":"(shared)"}}}"#,
    );
    let _ = server.recv();

    server.send(
        r#"{"jsonrpc":"2.0","id":2,"method":"textDocument/definition","params":{"textDocument":{"uri":"file:///use.mita"},"position":{"line":0,"character":1}}}"#,
    );
    let response = server.recv();
    let lib_uri = format!("file://{}", dir.join("lib.mita").display());
    assert!(response.contains(&lib_uri), "{response}");

    server.send(r#"{"jsonrpc":"2.0","id":3,"method":"shutdown","params":{}}"#);
    let _ = server.recv();
    server.send(r#"{"jsonrpc":"2.0","method":"exit"}"#);
    assert_eq!(server.finish(), 0);
    let _ = std::fs::remove_dir_all(&dir);
}
