//! Conservative source formatter.
//!
//! The formatter re-indents and normalizes whitespace without changing token
//! order or source contents. Comments, strings, character literals, and block
//! comments are preserved verbatim. Original line breaks are kept (collapsed
//! to at most one blank line); top-level forms are separated onto their own
//! lines.

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Open,
    Close,
    Dot,
    Atom(String),
    Str(String),
    Prefix(&'static str),
    Comment(String),
    Newline,
}

impl Tok {
    fn is_complete_expr(&self) -> bool {
        matches!(self, Tok::Atom(_) | Tok::Str(_) | Tok::Close)
    }
}

pub fn format_source(input: &str) -> Result<String, String> {
    let tokens = scan(input)?;
    Ok(emit(&tokens))
}

fn scan(input: &str) -> Result<Vec<Tok>, String> {
    let chars: Vec<char> = input.chars().collect();
    let mut tokens = Vec::new();
    let mut i = 0;
    let mut line = 1usize;
    let mut col = 1usize;

    while i < chars.len() {
        let c = chars[i];
        match c {
            '\n' => {
                tokens.push(Tok::Newline);
                i += 1;
                line += 1;
                col = 1;
            }
            '\r' => {
                i += 1;
                col += 1;
            }
            ' ' | '\t' => {
                i += 1;
                col += 1;
            }
            ';' => {
                let start = i;
                while i < chars.len() && chars[i] != '\n' {
                    i += 1;
                    col += 1;
                }
                tokens.push(Tok::Comment(chars[start..i].iter().collect()));
            }
            '#' if chars.get(i + 1) == Some(&'|') => {
                let start = i;
                let mut depth = 0usize;
                loop {
                    if i >= chars.len() {
                        return Err(format!(
                            "unterminated block comment starting at {}:{}",
                            line, col
                        ));
                    }
                    if chars[i] == '#' && chars.get(i + 1) == Some(&'|') {
                        depth += 1;
                        i += 2;
                        col += 2;
                        continue;
                    }
                    if chars[i] == '|' && chars.get(i + 1) == Some(&'#') {
                        depth -= 1;
                        i += 2;
                        col += 2;
                        if depth == 0 {
                            break;
                        }
                        continue;
                    }
                    if chars[i] == '\n' {
                        line += 1;
                        col = 1;
                    } else {
                        col += 1;
                    }
                    i += 1;
                }
                tokens.push(Tok::Comment(chars[start..i].iter().collect()));
            }
            '#' if chars.get(i + 1) == Some(&'\\') => {
                let start = i;
                i += 2;
                col += 2;
                if i < chars.len() {
                    if chars[i] == 'x' || chars[i] == 'X' {
                        i += 1;
                        col += 1;
                        while i < chars.len() && chars[i].is_ascii_hexdigit() {
                            i += 1;
                            col += 1;
                        }
                    } else if chars[i].is_alphabetic() {
                        while i < chars.len()
                            && (chars[i].is_alphanumeric()
                                || matches!(chars[i], '-' | '_' | '?')
                            )
                        {
                            i += 1;
                            col += 1;
                        }
                    } else {
                        i += 1;
                        col += 1;
                    }
                }
                tokens.push(Tok::Atom(chars[start..i].iter().collect()));
            }
            '"' => {
                let start = i;
                i += 1;
                col += 1;
                let mut closed = false;
                while i < chars.len() {
                    match chars[i] {
                        '\\' => {
                            i += 1;
                            col += 1;
                            if i < chars.len() {
                                if chars[i] == '\n' {
                                    line += 1;
                                    col = 1;
                                } else {
                                    col += 1;
                                }
                                i += 1;
                            }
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
                    return Err(format!("unterminated string starting at {}:{}", line, col));
                }
                tokens.push(Tok::Str(chars[start..i].iter().collect()));
            }
            '\'' => {
                tokens.push(Tok::Prefix("'"));
                i += 1;
                col += 1;
            }
            '`' => {
                tokens.push(Tok::Prefix("`"));
                i += 1;
                col += 1;
            }
            ',' => {
                if chars.get(i + 1) == Some(&'@') {
                    tokens.push(Tok::Prefix(",@"));
                    i += 2;
                    col += 2;
                } else {
                    tokens.push(Tok::Prefix(","));
                    i += 1;
                    col += 1;
                }
            }
            '(' => {
                tokens.push(Tok::Open);
                i += 1;
                col += 1;
            }
            ')' => {
                tokens.push(Tok::Close);
                i += 1;
                col += 1;
            }
            '.' if is_delimiter(chars.get(i + 1).copied()) => {
                tokens.push(Tok::Dot);
                i += 1;
                col += 1;
            }
            _ => {
                let start = i;
                while i < chars.len() && !is_delimiter(Some(chars[i])) {
                    if chars[i] == '#' && chars.get(i + 1) == Some(&'|') {
                        break;
                    }
                    i += 1;
                    col += 1;
                }
                if start == i {
                    return Err(format!("unexpected character '{}' at {}:{}", c, line, col));
                }
                tokens.push(Tok::Atom(chars[start..i].iter().collect()));
            }
        }
    }
    Ok(tokens)
}

fn is_delimiter(c: Option<char>) -> bool {
    match c {
        None => true,
        Some(c) => {
            c.is_whitespace()
                || matches!(c, '(' | ')' | '"' | ';' | '\'' | '`' | ',')
        }
    }
}

struct Printer {
    out: String,
    depth: usize,
    at_line_start: bool,
    prev: Option<Tok>,
}

impl Printer {
    fn new() -> Self {
        Printer {
            out: String::new(),
            depth: 0,
            at_line_start: true,
            prev: None,
        }
    }

    fn token_start(&mut self) {
        if self.at_line_start {
            self.out.push_str(&"  ".repeat(self.depth));
            self.at_line_start = false;
        }
    }

    fn space(&mut self) {
        if !self.at_line_start
            && !self.out.ends_with(' ')
            && !self.out.ends_with('\n')
            && !self.out.ends_with('(')
        {
            self.out.push(' ');
        }
    }

    fn newline(&mut self) {
        if self.out.is_empty() {
            return;
        }
        if self.out.ends_with('\n') {
            if !self.out.ends_with("\n\n") {
                self.out.push('\n');
            }
        } else {
            self.out.push('\n');
        }
        self.at_line_start = true;
        self.prev = Some(Tok::Newline);
    }

    fn top_level_break(&mut self, starts_form: bool) {
        if self.depth == 0
            && starts_form
            && self
                .prev
                .as_ref()
                .map(Tok::is_complete_expr)
                .unwrap_or(false)
        {
            self.newline();
        }
    }

    fn write(&mut self, tok: Tok) {
        match tok {
            Tok::Newline => self.newline(),
            Tok::Open => {
                self.top_level_break(true);
                if matches!(
                    self.prev,
                    Some(Tok::Atom(_)) | Some(Tok::Str(_)) | Some(Tok::Close) | Some(Tok::Comment(_))
                ) {
                    self.space();
                }
                self.token_start();
                self.out.push('(');
                self.depth += 1;
                self.prev = Some(Tok::Open);
            }
            Tok::Close => {
                self.depth = self.depth.saturating_sub(1);
                self.token_start();
                self.out.push(')');
                self.prev = Some(Tok::Close);
            }
            Tok::Dot => {
                if !self.at_line_start && !matches!(self.prev, Some(Tok::Open)) {
                    self.space();
                }
                self.token_start();
                self.out.push('.');
                self.out.push(' ');
                self.at_line_start = false;
                self.prev = Some(Tok::Dot);
            }
            Tok::Atom(text) | Tok::Str(text) => {
                self.top_level_break(true);
                if matches!(
                    self.prev,
                    Some(Tok::Atom(_))
                        | Some(Tok::Str(_))
                        | Some(Tok::Close)
                        | Some(Tok::Dot)
                        | Some(Tok::Comment(_))
                ) {
                    self.space();
                }
                self.token_start();
                self.out.push_str(&text);
                self.prev = Some(if text.starts_with('"') {
                    Tok::Str(text)
                } else {
                    Tok::Atom(text)
                });
            }
            Tok::Prefix(prefix) => {
                self.top_level_break(true);
                if matches!(
                    self.prev,
                    Some(Tok::Atom(_))
                        | Some(Tok::Str(_))
                        | Some(Tok::Close)
                        | Some(Tok::Dot)
                        | Some(Tok::Comment(_))
                ) {
                    self.space();
                }
                self.token_start();
                self.out.push_str(prefix);
                self.prev = Some(Tok::Prefix(prefix));
            }
            Tok::Comment(text) => {
                if self.at_line_start {
                    self.token_start();
                } else if !matches!(self.prev, Some(Tok::Open)) {
                    self.space();
                }
                self.out.push_str(&text);
                let has_newline = text.contains('\n');
                self.at_line_start = has_newline && text.ends_with('\n');
                self.prev = Some(Tok::Comment(text));
            }
        }
    }
}

fn emit(tokens: &[Tok]) -> String {
    let mut printer = Printer::new();
    for tok in tokens {
        printer.write(tok.clone());
    }
    while printer.out.ends_with(' ') || printer.out.ends_with('\n') {
        printer.out.pop();
    }
    if !printer.out.is_empty() {
        printer.out.push('\n');
    }
    printer.out
}

#[cfg(test)]
mod tests {
    use super::format_source;

    #[test]
    fn indents_nested_forms() {
        assert_eq!(
            format_source("(in\n(celi 1 2)\n  (celi 3 4))").unwrap(),
            "(in\n  (celi 1 2)\n  (celi 3 4))\n"
        );
    }

    #[test]
    fn separates_top_level_forms() {
        assert_eq!(
            format_source("(celi 1 2)(celi 3 4)").unwrap(),
            "(celi 1 2)\n(celi 3 4)\n"
        );
    }

    #[test]
    fn keeps_block_comments_separate_from_neighbours() {
        assert_eq!(
            format_source("(celi 1 #| note |#2)").unwrap(),
            "(celi 1 #| note |# 2)\n"
        );
    }

    #[test]
    fn preserves_strings_comments_and_chars() {
        let source = "; lead\n(celi  1 \"a  b\")\n#| block\n comment |#\n#\\a";
        let formatted = format_source(source).unwrap();
        assert!(formatted.contains("; lead"));
        assert!(formatted.contains("\"a  b\""));
        assert!(formatted.contains("#| block\n comment |#"));
        assert!(formatted.contains("#\\a"));
        assert_eq!(format_source(&formatted).unwrap(), formatted);
    }
}
