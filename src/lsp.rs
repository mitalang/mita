//! Minimal Language Server Protocol implementation.
//!
//! Supports initialize/shutdown, document sync with diagnostics, and
//! completion. The server speaks JSON-RPC 2.0 over stdio using the standard
//! `Content-Length` framing.

use std::collections::BTreeSet;
use std::io::{self, BufRead, Write};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::rc::Rc;

use crate::expr::Expr;
use crate::parser::Parser;
use crate::token::TokenType;

pub fn run() -> Result<i32, String> {
    std::panic::set_hook(Box::new(|info| {
        if std::env::var_os("MITA_LSP_DEBUG").is_some() {
            eprintln!("mita lsp: {}", info);
        }
    }));

    let stdin = io::stdin();
    let mut reader = io::BufReader::new(stdin.lock());
    let stdout = io::stdout();
    let mut writer = stdout.lock();
    let mut server = Server::new();

    while let Some(body) = read_message(&mut reader).map_err(|err| err.to_string())? {
        let text = String::from_utf8(body).map_err(|err| format!("invalid UTF-8: {}", err))?;
        let message = Json::parse(&text).map_err(|err| format!("invalid JSON: {}", err))?;
        if server.handle(message, &mut writer)? {
            return Ok(if server.shutdown { 0 } else { 1 });
        }
    }
    Ok(0)
}

#[derive(Debug, Clone, PartialEq)]
enum Json {
    Null,
    Bool(bool),
    Number(f64),
    String(String),
    Array(Vec<Json>),
    Object(Vec<(String, Json)>),
}

impl Json {
    fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Object(items) => items.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    fn as_str(&self) -> Option<&str> {
        match self {
            Json::String(value) => Some(value),
            _ => None,
        }
    }

    fn as_array(&self) -> Option<&[Json]> {
        match self {
            Json::Array(items) => Some(items),
            _ => None,
        }
    }

    fn as_i64(&self) -> Option<i64> {
        match self {
            Json::Number(value) => Some(*value as i64),
            _ => None,
        }
    }

    fn parse(input: &str) -> Result<Json, String> {
        let mut parser = JsonParser {
            chars: input.chars().collect(),
            pos: 0,
        };
        let value = parser.value()?;
        parser.ws();
        if parser.pos != parser.chars.len() {
            return Err("trailing characters".to_string());
        }
        Ok(value)
    }

    fn render(&self) -> String {
        let mut out = String::new();
        self.render_into(&mut out);
        out
    }

    fn render_into(&self, out: &mut String) {
        match self {
            Json::Null => out.push_str("null"),
            Json::Bool(value) => out.push_str(if *value { "true" } else { "false" }),
            Json::Number(value) => {
                if value.fract() == 0.0 && value.is_finite() {
                    out.push_str(&format!("{}", *value as i64));
                } else {
                    out.push_str(&format!("{}", value));
                }
            }
            Json::String(value) => render_string(value, out),
            Json::Array(items) => {
                out.push('[');
                for (index, item) in items.iter().enumerate() {
                    if index > 0 {
                        out.push(',');
                    }
                    item.render_into(out);
                }
                out.push(']');
            }
            Json::Object(items) => {
                out.push('{');
                for (index, (key, value)) in items.iter().enumerate() {
                    if index > 0 {
                        out.push(',');
                    }
                    render_string(key, out);
                    out.push(':');
                    value.render_into(out);
                }
                out.push('}');
            }
        }
    }
}

fn render_string(value: &str, out: &mut String) {
    out.push('"');
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0c}' => out.push_str("\\f"),
            ch if (ch as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", ch as u32)),
            ch => out.push(ch),
        }
    }
    out.push('"');
}

struct JsonParser {
    chars: Vec<char>,
    pos: usize,
}

impl JsonParser {
    fn ws(&mut self) {
        while self.pos < self.chars.len() && self.chars[self.pos].is_whitespace() {
            self.pos += 1;
        }
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn value(&mut self) -> Result<Json, String> {
        self.ws();
        match self.peek() {
            None => Err("unexpected end of JSON".to_string()),
            Some('n') => {
                self.expect_word("null")?;
                Ok(Json::Null)
            }
            Some('t') => {
                self.expect_word("true")?;
                Ok(Json::Bool(true))
            }
            Some('f') => {
                self.expect_word("false")?;
                Ok(Json::Bool(false))
            }
            Some('"') => Ok(Json::String(self.string()?)),
            Some('[') => self.array(),
            Some('{') => self.object(),
            Some('-' | '0'..='9') => self.number(),
            Some(ch) => Err(format!("unexpected character '{}'", ch)),
        }
    }

    fn expect_word(&mut self, word: &str) -> Result<(), String> {
        for expected in word.chars() {
            if self.peek() != Some(expected) {
                return Err(format!("expected '{}'", word));
            }
            self.pos += 1;
        }
        Ok(())
    }

    fn string(&mut self) -> Result<String, String> {
        if self.peek() != Some('"') {
            return Err("expected string".to_string());
        }
        self.pos += 1;
        let mut out = String::new();
        while let Some(ch) = self.peek() {
            self.pos += 1;
            match ch {
                '"' => return Ok(out),
                '\\' => {
                    let escape = self.peek().ok_or("bad escape")?;
                    self.pos += 1;
                    match escape {
                        '"' => out.push('"'),
                        '\\' => out.push('\\'),
                        '/' => out.push('/'),
                        'b' => out.push('\u{08}'),
                        'f' => out.push('\u{0c}'),
                        'n' => out.push('\n'),
                        'r' => out.push('\r'),
                        't' => out.push('\t'),
                        'u' => {
                            let mut code = 0u32;
                            for _ in 0..4 {
                                let digit = self.peek().ok_or("short unicode escape")?;
                                self.pos += 1;
                                code = code * 16
                                    + digit.to_digit(16).ok_or("bad unicode escape")?;
                            }
                            out.push(char::from_u32(code).unwrap_or('\u{fffd}'));
                        }
                        _ => return Err("bad escape".to_string()),
                    }
                }
                ch => out.push(ch),
            }
        }
        Err("unterminated string".to_string())
    }

    fn array(&mut self) -> Result<Json, String> {
        self.pos += 1;
        let mut items = Vec::new();
        self.ws();
        if self.peek() == Some(']') {
            self.pos += 1;
            return Ok(Json::Array(items));
        }
        loop {
            items.push(self.value()?);
            self.ws();
            match self.peek() {
                Some(',') => {
                    self.pos += 1;
                }
                Some(']') => {
                    self.pos += 1;
                    return Ok(Json::Array(items));
                }
                _ => return Err("expected ',' or ']'".to_string()),
            }
        }
    }

    fn object(&mut self) -> Result<Json, String> {
        self.pos += 1;
        let mut items = Vec::new();
        self.ws();
        if self.peek() == Some('}') {
            self.pos += 1;
            return Ok(Json::Object(items));
        }
        loop {
            self.ws();
            let key = self.string()?;
            self.ws();
            if self.peek() != Some(':') {
                return Err("expected ':'".to_string());
            }
            self.pos += 1;
            let value = self.value()?;
            items.push((key, value));
            self.ws();
            match self.peek() {
                Some(',') => {
                    self.pos += 1;
                }
                Some('}') => {
                    self.pos += 1;
                    return Ok(Json::Object(items));
                }
                _ => return Err("expected ',' or '}'".to_string()),
            }
        }
    }

    fn number(&mut self) -> Result<Json, String> {
        let start = self.pos;
        if self.peek() == Some('-') {
            self.pos += 1;
        }
        while matches!(self.peek(), Some('0'..='9')) {
            self.pos += 1;
        }
        if self.peek() == Some('.') {
            self.pos += 1;
            while matches!(self.peek(), Some('0'..='9')) {
                self.pos += 1;
            }
        }
        if matches!(self.peek(), Some('e' | 'E')) {
            self.pos += 1;
            if matches!(self.peek(), Some('+' | '-')) {
                self.pos += 1;
            }
            while matches!(self.peek(), Some('0'..='9')) {
                self.pos += 1;
            }
        }
        let text: String = self.chars[start..self.pos].iter().collect();
        text.parse::<f64>()
            .map(Json::Number)
            .map_err(|_| "bad number".to_string())
    }
}

fn read_message<R: BufRead>(reader: &mut R) -> io::Result<Option<Vec<u8>>> {
    let mut content_length = None;
    loop {
        let mut header = String::new();
        let read = reader.read_line(&mut header)?;
        if read == 0 {
            return Ok(None);
        }
        let line = header.trim_end_matches(['\r', '\n']);
        if line.is_empty() {
            break;
        }
        if let Some((name, value)) = line.split_once(':') {
            if name.eq_ignore_ascii_case("content-length") {
                content_length = value.trim().parse::<usize>().ok();
            }
        }
    }
    let len = content_length.ok_or_else(|| {
        io::Error::new(io::ErrorKind::InvalidData, "missing Content-Length")
    })?;
    let mut body = vec![0u8; len];
    reader.read_exact(&mut body)?;
    Ok(Some(body))
}

fn write_message<W: Write>(writer: &mut W, message: &Json) -> Result<(), String> {
    let body = message.render();
    write!(writer, "Content-Length: {}\r\n\r\n{}", body.len(), body)
        .map_err(|err| err.to_string())?;
    writer.flush().map_err(|err| err.to_string())
}

/// Completion labels matching `prefix`, for the REPL `?prefix` command and
/// editor clients.
pub fn completion_labels(prefix: &str) -> Vec<String> {
    let mut items = BTreeSet::new();
    for keyword in KEYWORDS {
        if keyword.starts_with(prefix) {
            items.insert(*keyword);
        }
    }
    for builtin in BUILTINS {
        if builtin.starts_with(prefix) {
            items.insert(*builtin);
        }
    }
    items.into_iter().map(str::to_string).collect()
}

/// Returns the first unmatched-parenthesis or unterminated-literal message as
/// `line:col: message`.
pub fn paren_message(source: &str) -> Option<String> {
    structural_diagnostics(source)
        .into_iter()
        .next()
        .map(|diag| format!("{}:{}: {}", diag.line, diag.col, diag.message))
}

#[derive(Clone)]
struct Occurrence {
    text: String,
    line: usize,
    start: usize,
    end: usize,
}

fn token_occurrence(token: &crate::token::Token) -> Option<Occurrence> {
    if token.typ != TokenType::Tiga {
        return None;
    }
    let start = token.col.saturating_sub(1);
    Some(Occurrence {
        text: token.text.clone(),
        line: token.line.saturating_sub(1),
        start,
        end: start + token.text.chars().count(),
    })
}

fn atom_occurrence(expr: &Rc<Expr>) -> Option<Occurrence> {
    match expr.as_ref() {
        Expr::Atom(token) => token_occurrence(token),
        _ => None,
    }
}

fn parsed_forms(text: &str) -> Vec<Rc<Expr>> {
    let result = catch_unwind(AssertUnwindSafe(|| {
        let mut parser = Parser::new(text);
        let mut forms = Vec::new();
        loop {
            match parser.skip_space() {
                '\n' => continue,
                '\0' => break,
                _ => {}
            }
            forms.push(parser.list());
        }
        forms
    }));
    result.unwrap_or_default()
}

fn collect_atoms(expr: &Rc<Expr>, out: &mut Vec<Occurrence>) {
    match expr.as_ref() {
        Expr::Atom(token) => {
            if let Some(occurrence) = token_occurrence(token) {
                out.push(occurrence);
            }
        }
        Expr::Cons { lawa, kucha } => {
            collect_atoms(lawa, out);
            collect_atoms(kucha, out);
        }
        Expr::Nil => {}
    }
}

fn collect_pattern(expr: &Rc<Expr>, out: &mut Vec<Occurrence>) {
    match expr.as_ref() {
        Expr::Atom(token) if token.typ == TokenType::Tiga => {
            let text = token.text.as_str();
            if text == "_"
                || text.starts_with('&')
                || matches!(
                    text,
                    "da" | "nye" | "nil" | "nya" | "unu" | "du" | "unudu" | "dudu" | "mani"
                )
            {
                return;
            }
            if let Some(occurrence) = token_occurrence(token) {
                out.push(occurrence);
            }
        }
        Expr::Cons { lawa, kucha } => {
            if let Some(head) = lawa.get_atom() {
                if head.text == "plata" {
                    return;
                }
                if head.text == "?" {
                    if let Some(name) = kucha.lawa().get_atom() {
                        if let Some(occurrence) = token_occurrence(&name) {
                            out.push(occurrence);
                        }
                    }
                    let sub = kucha.kucha();
                    if !sub.is_nil() {
                        collect_pattern(&sub.lawa(), out);
                    }
                    return;
                }
            }
            collect_pattern(lawa, out);
            collect_pattern(kucha, out);
        }
        _ => {}
    }
}

fn collect_formals(expr: &Rc<Expr>, out: &mut Vec<Occurrence>) {
    match expr.as_ref() {
        Expr::Atom(token) if token.typ == TokenType::Tiga => {
            if !token.text.starts_with('&') {
                if let Some(occurrence) = token_occurrence(token) {
                    out.push(occurrence);
                }
            }
        }
        Expr::Cons { .. } => {
            let mut current = expr.clone();
            while let Expr::Cons { lawa, kucha } = current.as_ref() {
                match lawa.as_ref() {
                    Expr::Atom(token) if token.typ == TokenType::Tiga => {
                        if !token.text.starts_with('&') {
                            if let Some(occurrence) = token_occurrence(token) {
                                out.push(occurrence);
                            }
                        }
                    }
                    _ => collect_pattern(lawa, out),
                }
                current = kucha.clone();
            }
        }
        _ => {}
    }
}

fn collect_bindings(bindings: &Rc<Expr>, out: &mut Vec<Occurrence>) {
    let mut current = bindings.clone();
    while let Expr::Cons { lawa, kucha } = current.as_ref() {
        let binding = lawa.clone();
        collect_pattern(&binding.lawa(), out);
        let init = binding.kucha();
        if !init.is_nil() {
            collect_definitions(&init.lawa(), out);
        }
        current = kucha.clone();
    }
}

fn collect_body(body: &Rc<Expr>, out: &mut Vec<Occurrence>) {
    let mut current = body.clone();
    while let Expr::Cons { lawa, kucha } = current.as_ref() {
        collect_definitions(lawa, out);
        current = kucha.clone();
    }
}

fn collect_definitions(expr: &Rc<Expr>, out: &mut Vec<Occurrence>) {
    let Expr::Cons { lawa, kucha } = expr.as_ref() else {
        return;
    };
    let Some(head) = lawa.get_atom() else {
        collect_definitions(lawa, out);
        collect_definitions(kucha, out);
        return;
    };
    match head.text.as_str() {
        "sada" => {
            let mut current = kucha.lawa();
            while let Expr::Cons { lawa, kucha } = current.as_ref() {
                let definition = lawa.clone();
                if let Some(occurrence) = atom_occurrence(&definition.lawa()) {
                    out.push(occurrence);
                }
                collect_definitions(&definition.kucha().lawa(), out);
                current = kucha.clone();
            }
        }
        "samasada" => {
            if let Some(occurrence) = atom_occurrence(&kucha.lawa()) {
                out.push(occurrence);
            }
        }
        "muhe" => {
            collect_formals(&kucha.lawa(), out);
            collect_body(&kucha.kucha(), out);
        }
        "zido" => {
            let args = kucha.clone();
            let first = args.lawa();
            if first.get_atom().is_some() {
                if let Some(occurrence) = atom_occurrence(&first) {
                    out.push(occurrence);
                }
                let rest = args.kucha();
                collect_bindings(&rest.lawa(), out);
                collect_body(&rest.kucha(), out);
            } else {
                collect_bindings(&first, out);
                collect_definitions(&args.kucha().lawa(), out);
            }
        }
        "zidokuzi" => {
            collect_bindings(&kucha.lawa(), out);
            collect_definitions(&kucha.kucha().lawa(), out);
        }
        "zidodomu" => {
            let mut current = kucha.lawa();
            while let Expr::Cons { lawa, kucha } = current.as_ref() {
                let binding = lawa.clone();
                collect_pattern(&binding.lawa(), out);
                let rest = binding.kucha();
                if let Expr::Cons { lawa, kucha } = rest.as_ref() {
                    collect_definitions(lawa, out);
                    if let Expr::Cons { lawa, .. } = kucha.as_ref() {
                        collect_definitions(lawa, out);
                    }
                }
                current = kucha.clone();
            }
            let after = kucha.kucha();
            collect_definitions(&after.lawa(), out);
            collect_body(&after.kucha(), out);
        }
        "tigadala" => {
            collect_definitions(&kucha.lawa(), out);
            let mut current = kucha.kucha();
            while let Expr::Cons { lawa, kucha } = current.as_ref() {
                let clause = lawa.clone();
                let is_default = clause
                    .lawa()
                    .get_atom()
                    .map(|token| matches!(token.text.as_str(), "else" | "plata"))
                    .unwrap_or(false);
                if !is_default && !clause.is_atom() {
                    collect_pattern(&clause.lawa(), out);
                }
                collect_body(&clause.kucha(), out);
                current = kucha.clone();
            }
        }
        "movo" => {
            let mut current = kucha.clone();
            while let Expr::Cons { lawa, kucha } = current.as_ref() {
                if let Some(occurrence) = atom_occurrence(lawa) {
                    out.push(occurrence);
                }
                current = kucha.clone();
                if let Expr::Cons { lawa, kucha } = current.as_ref() {
                    collect_definitions(lawa, out);
                    current = kucha.clone();
                }
            }
        }
        "in" => collect_body(kucha, out),
        _ => {
            collect_definitions(lawa, out);
            collect_definitions(kucha, out);
        }
    }
}

fn occurrences(text: &str) -> Vec<Occurrence> {
    let mut out = Vec::new();
    for form in parsed_forms(text) {
        collect_atoms(&form, &mut out);
    }
    out
}

fn definitions(text: &str) -> Vec<Occurrence> {
    let mut out = Vec::new();
    for form in parsed_forms(text) {
        collect_definitions(&form, &mut out);
    }
    out
}

fn occurrence_at(occurrences: &[Occurrence], line: usize, character: usize) -> Option<&Occurrence> {
    occurrences.iter().find(|occurrence| {
        occurrence.line == line
            && occurrence.start <= character
            && character <= occurrence.end
    })
}

fn range_json(occurrence: &Occurrence) -> Json {
    let start = Json::Object(vec![
        ("line".into(), Json::Number(occurrence.line as f64)),
        ("character".into(), Json::Number(occurrence.start as f64)),
    ]);
    let end = Json::Object(vec![
        ("line".into(), Json::Number(occurrence.line as f64)),
        ("character".into(), Json::Number(occurrence.end as f64)),
    ]);
    Json::Object(vec![("start".into(), start), ("end".into(), end)])
}

fn location_json(uri: &str, occurrence: &Occurrence) -> Json {
    Json::Object(vec![
        ("uri".into(), Json::String(uri.to_string())),
        ("range".into(), range_json(occurrence)),
    ])
}

struct Server {
    documents: std::collections::HashMap<String, String>,
    workspace: std::collections::HashMap<String, String>,
    shutdown: bool,
}

fn collect_workspace_files(root: &std::path::Path, files: &mut Vec<std::path::PathBuf>) {
    let Ok(entries) = std::fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if matches!(name.as_str(), ".git" | ".mita" | "target") {
            continue;
        }
        if path.is_dir() {
            collect_workspace_files(&path, files);
        } else if path.extension().and_then(|ext| ext.to_str()) == Some("mita") {
            files.push(path);
        }
        if files.len() > 2000 {
            return;
        }
    }
}

impl Server {
    fn new() -> Self {
        Server {
            documents: std::collections::HashMap::new(),
            workspace: std::collections::HashMap::new(),
            shutdown: false,
        }
    }

    fn handle<W: Write>(&mut self, message: Json, writer: &mut W) -> Result<bool, String> {
        let method = message.get("method").and_then(Json::as_str).unwrap_or("");
        let id = message.get("id").cloned();
        let params = message.get("params").cloned().unwrap_or(Json::Null);

        if method == "exit" {
            return Ok(true);
        }
        if method.is_empty() {
            return Ok(false);
        }

        if let Some(id) = id {
            let response = match method {
                "initialize" => {
                    self.load_workspace(&params);
                    ok_response(id, initialize_result())
                }
                "shutdown" => {
                    self.shutdown = true;
                    ok_response(id, Json::Null)
                }
                "textDocument/completion" => {
                    ok_response(id, self.completion(&params))
                }
                "textDocument/hover" => ok_response(id, self.hover(&params)),
                "textDocument/definition" => ok_response(id, self.definition(&params)),
                "textDocument/references" => ok_response(id, self.references(&params)),
                "textDocument/rename" => ok_response(id, self.rename(&params)),
                _ => error_response(id, -32601, "method not found"),
            };
            write_message(writer, &response)?;
            return Ok(false);
        }

        match method {
            "initialized" => {}
            "textDocument/didOpen" => {
                if let Some((uri, text)) = text_document(&params, "text") {
                    self.documents.insert(uri.clone(), text.clone());
                    self.publish_diagnostics(writer, &uri, &text)?;
                }
            }
            "textDocument/didChange" => {
                if let Some(uri) = params
                    .get("textDocument")
                    .and_then(|doc| doc.get("uri"))
                    .and_then(Json::as_str)
                {
                    if let Some(text) = params
                        .get("contentChanges")
                        .and_then(Json::as_array)
                        .and_then(|changes| changes.first())
                        .and_then(|change| change.get("text"))
                        .and_then(Json::as_str)
                    {
                        self.documents.insert(uri.to_string(), text.to_string());
                        self.publish_diagnostics(writer, uri, text)?;
                    }
                }
            }
            "textDocument/didClose" => {
                if let Some(uri) = params
                    .get("textDocument")
                    .and_then(|doc| doc.get("uri"))
                    .and_then(Json::as_str)
                {
                    self.documents.remove(uri);
                    let notification = diagnostics_notification(uri, Vec::new());
                    write_message(writer, &notification)?;
                }
            }
            _ => {}
        }
        Ok(false)
    }

    fn publish_diagnostics<W: Write>(
        &self,
        writer: &mut W,
        uri: &str,
        text: &str,
    ) -> Result<(), String> {
        let notification = diagnostics_notification(uri, diagnostics(text));
        write_message(writer, &notification)
    }

    fn load_workspace(&mut self, params: &Json) {
        let root = params
            .get("rootUri")
            .and_then(Json::as_str)
            .or_else(|| params.get("rootPath").and_then(Json::as_str));
        let Some(root) = root else {
            return;
        };
        let root = root.strip_prefix("file://").unwrap_or(root);
        let mut files = Vec::new();
        collect_workspace_files(std::path::Path::new(root), &mut files);
        for path in files {
            if let Ok(text) = std::fs::read_to_string(&path) {
                let uri = format!("file://{}", path.display());
                self.workspace.insert(uri, text);
            }
        }
    }

    fn all_documents(&self) -> Vec<(String, String)> {
        let mut documents: std::collections::HashMap<String, String> = self.workspace.clone();
        for (uri, text) in &self.documents {
            documents.insert(uri.clone(), text.clone());
        }
        let mut documents: Vec<(String, String)> = documents.into_iter().collect();
        documents.sort_by(|left, right| left.0.cmp(&right.0));
        documents
    }

    fn document_position(&self, params: &Json) -> Option<(String, String, usize, usize)> {
        let uri = params
            .get("textDocument")
            .and_then(|doc| doc.get("uri"))
            .and_then(Json::as_str)?;
        let text = self.documents.get(uri)?.clone();
        let position = params.get("position")?;
        let line = position.get("line").and_then(Json::as_i64)? as usize;
        let character = position.get("character").and_then(Json::as_i64)? as usize;
        Some((uri.to_string(), text, line, character))
    }

    fn hover(&self, params: &Json) -> Json {
        let Some((_, text, line, character)) = self.document_position(params) else {
            return Json::Null;
        };
        let occurrences = occurrences(&text);
        let Some(occurrence) = occurrence_at(&occurrences, line, character) else {
            return Json::Null;
        };
        let detail = if KEYWORDS.contains(&occurrence.text.as_str()) {
            "special form"
        } else if BUILTINS.contains(&occurrence.text.as_str()) {
            "builtin"
        } else if let Some(definition) = definitions(&text)
            .into_iter()
            .find(|definition| definition.text == occurrence.text)
        {
            return Json::Object(vec![
                (
                    "contents".into(),
                    Json::Object(vec![
                        ("kind".into(), Json::String("markdown".into())),
                        (
                            "value".into(),
                            Json::String(format!(
                                "`{}` - defined at {}:{}",
                                occurrence.text,
                                definition.line + 1,
                                definition.start + 1
                            )),
                        ),
                    ]),
                ),
                ("range".into(), range_json(occurrence)),
            ]);
        } else {
            "symbol"
        };
        Json::Object(vec![
            (
                "contents".into(),
                Json::Object(vec![
                    ("kind".into(), Json::String("markdown".into())),
                    (
                        "value".into(),
                        Json::String(format!("`{}` - {}", occurrence.text, detail)),
                    ),
                ]),
            ),
            ("range".into(), range_json(occurrence)),
        ])
    }

    fn definition(&self, params: &Json) -> Json {
        let Some((_, text, line, character)) = self.document_position(params) else {
            return Json::Null;
        };
        let document_occurrences = occurrences(&text);
        let Some(occurrence) = occurrence_at(&document_occurrences, line, character) else {
            return Json::Null;
        };
        let mut locations = Vec::new();
        for (uri, source) in self.all_documents() {
            for definition in definitions(&source) {
                if definition.text == occurrence.text {
                    locations.push(location_json(&uri, &definition));
                }
            }
        }
        if locations.is_empty() {
            Json::Null
        } else {
            Json::Array(locations)
        }
    }

    fn references(&self, params: &Json) -> Json {
        let Some((_, text, line, character)) = self.document_position(params) else {
            return Json::Null;
        };
        let document_occurrences = occurrences(&text);
        let Some(occurrence) = occurrence_at(&document_occurrences, line, character) else {
            return Json::Null;
        };
        let mut locations = Vec::new();
        for (uri, source) in self.all_documents() {
            for candidate in occurrences(&source) {
                if candidate.text == occurrence.text {
                    locations.push(location_json(&uri, &candidate));
                }
            }
        }
        Json::Array(locations)
    }

    fn rename(&self, params: &Json) -> Json {
        let Some((_, text, line, character)) = self.document_position(params) else {
            return Json::Null;
        };
        let Some(new_name) = params.get("newName").and_then(Json::as_str) else {
            return Json::Null;
        };
        let document_occurrences = occurrences(&text);
        let Some(occurrence) = occurrence_at(&document_occurrences, line, character) else {
            return Json::Null;
        };
        let mut changes = Vec::new();
        for (uri, source) in self.all_documents() {
            let edits: Vec<Json> = occurrences(&source)
                .iter()
                .filter(|candidate| candidate.text == occurrence.text)
                .map(|candidate| {
                    Json::Object(vec![
                        ("range".into(), range_json(candidate)),
                        ("newText".into(), Json::String(new_name.to_string())),
                    ])
                })
                .collect();
            if !edits.is_empty() {
                changes.push((uri, Json::Array(edits)));
            }
        }
        Json::Object(vec![("changes".into(), Json::Object(changes))])
    }

    fn completion(&self, params: &Json) -> Json {
        let uri = params
            .get("textDocument")
            .and_then(|doc| doc.get("uri"))
            .and_then(Json::as_str)
            .unwrap_or("");
        let position = params.get("position");
        let line = position
            .and_then(|p| p.get("line"))
            .and_then(Json::as_i64)
            .unwrap_or(0) as usize;
        let character = position
            .and_then(|p| p.get("character"))
            .and_then(Json::as_i64)
            .unwrap_or(0) as usize;
        let text = self.documents.get(uri).map(String::as_str).unwrap_or("");
        let prefix = completion_prefix(text, line, character);

        let keywords: BTreeSet<&str> = KEYWORDS.iter().copied().collect();
        let values = completion_labels(&prefix)
            .into_iter()
            .map(|label| {
                let (kind, detail) = if keywords.contains(label.as_str()) {
                    (14, "special form")
                } else {
                    (3, "builtin")
                };
                Json::Object(vec![
                    ("label".into(), Json::String(label)),
                    ("kind".into(), Json::Number(kind as f64)),
                    ("detail".into(), Json::String(detail.into())),
                ])
            })
            .collect();
        Json::Object(vec![
            ("isIncomplete".into(), Json::Bool(false)),
            ("items".into(), Json::Array(values)),
        ])
    }
}

fn text_document(params: &Json, field: &str) -> Option<(String, String)> {
    let doc = params.get("textDocument")?;
    let uri = doc.get("uri")?.as_str()?.to_string();
    let text = doc.get(field)?.as_str()?.to_string();
    Some((uri, text))
}

fn ok_response(id: Json, result: Json) -> Json {
    Json::Object(vec![
        ("jsonrpc".into(), Json::String("2.0".into())),
        ("id".into(), id),
        ("result".into(), result),
    ])
}

fn error_response(id: Json, code: i64, message: &str) -> Json {
    Json::Object(vec![
        ("jsonrpc".into(), Json::String("2.0".into())),
        ("id".into(), id),
        (
            "error".into(),
            Json::Object(vec![
                ("code".into(), Json::Number(code as f64)),
                ("message".into(), Json::String(message.into())),
            ]),
        ),
    ])
}

fn initialize_result() -> Json {
    Json::Object(vec![
        (
            "capabilities".into(),
            Json::Object(vec![
                ("textDocumentSync".into(), Json::Number(1.0)),
                ("hoverProvider".into(), Json::Bool(true)),
                ("definitionProvider".into(), Json::Bool(true)),
                ("referencesProvider".into(), Json::Bool(true)),
                ("renameProvider".into(), Json::Bool(true)),
                (
                    "completionProvider".into(),
                    Json::Object(vec![
                        (
                            "triggerCharacters".into(),
                            Json::Array(vec![
                                Json::String("(".into()),
                                Json::String(" ".into()),
                            ]),
                        ),
                    ]),
                ),
            ]),
        ),
        (
            "serverInfo".into(),
            Json::Object(vec![
                ("name".into(), Json::String("mita-lsp".into())),
                (
                    "version".into(),
                    Json::String(env!("CARGO_PKG_VERSION").into()),
                ),
            ]),
        ),
    ])
}

fn diagnostics_notification(uri: &str, diagnostics: Vec<Json>) -> Json {
    Json::Object(vec![
        ("jsonrpc".into(), Json::String("2.0".into())),
        (
            "method".into(),
            Json::String("textDocument/publishDiagnostics".into()),
        ),
        (
            "params".into(),
            Json::Object(vec![
                ("uri".into(), Json::String(uri.to_string())),
                ("diagnostics".into(), Json::Array(diagnostics)),
            ]),
        ),
    ])
}

struct Diagnostic {
    line: usize,
    col: usize,
    message: String,
}

impl Diagnostic {
    fn to_json(&self) -> Json {
        let line = self.line.saturating_sub(1);
        let col = self.col.saturating_sub(1);
        Json::Object(vec![
            (
                "range".into(),
                Json::Object(vec![
                    (
                        "start".into(),
                        Json::Object(vec![
                            ("line".into(), Json::Number(line as f64)),
                            ("character".into(), Json::Number(col as f64)),
                        ]),
                    ),
                    (
                        "end".into(),
                        Json::Object(vec![
                            ("line".into(), Json::Number(line as f64)),
                            ("character".into(), Json::Number((col + 1) as f64)),
                        ]),
                    ),
                ]),
            ),
            ("severity".into(), Json::Number(1.0)),
            ("source".into(), Json::String("mita".into())),
            ("message".into(), Json::String(self.message.clone())),
        ])
    }
}

fn diagnostics(text: &str) -> Vec<Json> {
    let mut diagnostics = structural_diagnostics(text);
    if diagnostics.is_empty() {
        if let Some(diag) = parser_diagnostic(text) {
            diagnostics.push(diag);
        }
    }
    diagnostics.into_iter().map(|diag| diag.to_json()).collect()
}

fn structural_diagnostics(text: &str) -> Vec<Diagnostic> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut stack = Vec::new();
    let mut i = 0;
    let mut line = 1usize;
    let mut col = 1usize;
    while i < chars.len() {
        match chars[i] {
            '\n' => {
                line += 1;
                col = 1;
                i += 1;
            }
            ';' => {
                while i < chars.len() && chars[i] != '\n' {
                    i += 1;
                    col += 1;
                }
            }
            '#' if chars.get(i + 1) == Some(&'|') => {
                let start = (line, col);
                let mut depth = 0usize;
                loop {
                    if i >= chars.len() {
                        out.push(Diagnostic {
                            line: start.0,
                            col: start.1,
                            message: "unterminated block comment".into(),
                        });
                        return out;
                    }
                    if chars[i] == '#' && chars.get(i + 1) == Some(&'|') {
                        depth += 1;
                        i += 2;
                        col += 2;
                    } else if chars[i] == '|' && chars.get(i + 1) == Some(&'#') {
                        depth -= 1;
                        i += 2;
                        col += 2;
                        if depth == 0 {
                            break;
                        }
                    } else {
                        if chars[i] == '\n' {
                            line += 1;
                            col = 1;
                        } else {
                            col += 1;
                        }
                        i += 1;
                    }
                }
            }
            '#' if chars.get(i + 1) == Some(&'\\') => {
                i += 2;
                col += 2;
                if i < chars.len() {
                    if chars[i].is_alphabetic() {
                        while i < chars.len()
                            && (chars[i].is_alphanumeric() || matches!(chars[i], '-' | '_'))
                        {
                            i += 1;
                            col += 1;
                        }
                    } else {
                        i += 1;
                        col += 1;
                    }
                }
            }
            '"' => {
                let start = (line, col);
                i += 1;
                col += 1;
                let mut closed = false;
                while i < chars.len() {
                    match chars[i] {
                        '\\' => {
                            i += 2;
                            col += 2;
                        }
                        '"' => {
                            i += 1;
                            col += 1;
                            closed = true;
                            break;
                        }
                        '\n' => {
                            i += 1;
                            line += 1;
                            col = 1;
                        }
                        _ => {
                            i += 1;
                            col += 1;
                        }
                    }
                }
                if !closed {
                    out.push(Diagnostic {
                        line: start.0,
                        col: start.1,
                        message: "unterminated string".into(),
                    });
                    return out;
                }
            }
            '(' => {
                stack.push((line, col));
                i += 1;
                col += 1;
            }
            ')' => {
                if stack.pop().is_none() {
                    out.push(Diagnostic {
                        line,
                        col,
                        message: "unmatched ')'".into(),
                    });
                }
                i += 1;
                col += 1;
            }
            _ => {
                i += 1;
                col += 1;
            }
        }
    }
    for (line, col) in stack.into_iter().rev() {
        out.push(Diagnostic {
            line,
            col,
            message: "unclosed '('".into(),
        });
    }
    out
}

fn parser_diagnostic(text: &str) -> Option<Diagnostic> {
    let result = catch_unwind(AssertUnwindSafe(|| {
        let mut parser = Parser::new(text);
        loop {
            match parser.skip_space() {
                '\0' => break,
                _ => {
                    parser.list();
                }
            }
        }
    }));
    let payload = result.err()?;
    let message = if let Some(err) = payload.downcast_ref::<crate::elementary::Error>() {
        err.0.clone()
    } else if let Some(err) = payload.downcast_ref::<&str>() {
        (*err).to_string()
    } else if let Some(err) = payload.downcast_ref::<String>() {
        err.clone()
    } else {
        "parse error".to_string()
    };
    let (line, col) = parse_line_col(&message).unwrap_or((1, 1));
    Some(Diagnostic { line, col, message })
}

fn parse_line_col(message: &str) -> Option<(usize, usize)> {
    let (prefix, _) = message.split_once(": ")?;
    let (line, col) = prefix.split_once(':')?;
    Some((line.parse().ok()?, col.parse().ok()?))
}

fn completion_prefix(text: &str, line: usize, character: usize) -> String {
    let mut current_line = 0usize;
    let mut offset = 0usize;
    for (index, ch) in text.char_indices() {
        if current_line == line {
            break;
        }
        if ch == '\n' {
            current_line += 1;
            offset = index + 1;
        }
    }
    let line_text: String = text[offset..]
        .chars()
        .take_while(|ch| *ch != '\n')
        .collect();
    let mut chars: Vec<char> = line_text.chars().collect();
    if character < chars.len() {
        chars.truncate(character);
    }
    let mut start = chars.len();
    while start > 0 && is_symbol_char(chars[start - 1]) {
        start -= 1;
    }
    chars[start..].iter().collect()
}

fn is_symbol_char(ch: char) -> bool {
    ch.is_alphanumeric()
        || matches!(
            ch,
            '_' | '-' | '?' | '!' | '*' | '/' | '<' | '>' | '=' | '&' | '.'
        )
}

const KEYWORDS: &[&str] = &[
    "plata",
    "platashato",
    "nyeplata",
    "nyeplatatomo",
    "ka",
    "dala",
    "in",
    "zido",
    "zidokuzi",
    "domusi",
    "zidodomu",
    "dalasi",
    "tigadala",
    "movo",
    "muhe",
    "muhemovo",
    "sada",
    "sama",
    "samasada",
    "platasi",
    "plataunta",
    "upano",
    "tigasada",
    "movoin",
    "valomovo",
];

const BUILTINS: &[&str] = &[
    "celi",
    "lata",
    "kuzi",
    "gusha",
    "shato",
    "nyeshato",
    "aba",
    "unta",
    "abashato",
    "untashato",
    "lawa",
    "kucha",
    "upa",
    "beru",
    "upasi",
    "unusi",
    "nyasi",
    "tigamani",
    "tiga",
    "si",
    "valo",
    "mosi",
    "tomo",
    "domu",
    "mito",
    "odomu",
    "untasi",
    "eleka",
    "kuzitomo",
    "todo",
    "biat",
    "ika",
    "tigakundala",
    "string_length",
    "string_ref",
    "substring",
    "string=?",
    "string->symbol",
    "symbol->string",
    "number->string",
    "display",
    "write",
    "format",
    "vector",
    "make-vector",
    "vector?",
    "vector-length",
    "vector-ref",
    "vector-set!",
    "vector->list",
    "list->vector",
    "mitotiga",
    "mitotigasi",
    "mitotigamovo",
    "mitotigamito",
    "mitotigamitosi",
    "mitotigaika",
    "mitotigamani",
    "mitotigalawa",
    "mitotigakucha",
    "sys_read_file",
    "sys_write_file",
    "sys_file_exists",
    "sys_string_length",
    "sys_string_concat",
    "sys_string_split",
    "sys_string_replace",
    "sys_string_trim",
    "sys_getenv",
    "sys_system",
    "sys_unix_time",
    "sys_sleep_ms",
];
