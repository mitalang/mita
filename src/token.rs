use std::fmt;

pub const EOFRUNE: char = '\0';

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum TokenType {
    Error,
    EOF,
    Tiga,
    Const,
    Number,
    Float,
    Lpar,
    Rpar,
    Dot,
    Char,
    Quote,
    Quasiquote,
    Unquote,
    UnquoteSplicing,
    Newline,
    String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Token {
    pub typ: TokenType,
    pub text: String,
    pub num: i64,
    pub float: f64,
    pub ch: char,
    pub line: usize,
    pub col: usize,
}

impl fmt::Display for Token {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self.typ {
            TokenType::Number => write!(f, "{}", self.num),
            TokenType::Float => write!(f, "{:?}", self.float),
            _ => write!(f, "{}", self.text),
        }
    }
}

impl Token {
    pub fn build_string(&self, s: &mut String) {
        match self.typ {
            TokenType::Number => s.push_str(&self.num.to_string()),
            TokenType::Float => s.push_str(&format!("{:?}", self.float)),
            _ => s.push_str(&self.text),
        }
    }
}

pub fn make_token(typ: TokenType, text: &str) -> Token {
    if typ == TokenType::Number {
        let num = text.parse::<i64>().expect("invalid number syntax");
        return Token {
            typ: TokenType::Number,
            text: "".to_string(),
            num,
            float: 0.0,
            ch: '\0',
            line: 0,
            col: 0,
        };
    }
    Token {
        typ,
        text: text.to_string(),
        num: 0,
        float: 0.0,
        ch: '\0',
        line: 0,
        col: 0,
    }
}

pub fn make_tiga(text: &str) -> Token {
    make_token(TokenType::Tiga, text)
}

fn make_token_at(typ: TokenType, text: &str, line: usize, col: usize) -> Token {
    let mut tok = make_token(typ, text);
    tok.line = line;
    tok.col = col;
    tok
}

fn make_float_at(text: &str, line: usize, col: usize) -> Token {
    Token {
        typ: TokenType::Float,
        text: text.to_string(),
        num: 0,
        float: text.parse::<f64>().expect("invalid float syntax"),
        ch: '\0',
        line,
        col,
    }
}

pub fn char_display(ch: char) -> String {
    match ch {
        ' ' => "#\\space".to_string(),
        '\n' => "#\\newline".to_string(),
        '\t' => "#\\tab".to_string(),
        '\r' => "#\\return".to_string(),
        '\0' => "#\\nul".to_string(),
        '\\' => "#\\\\".to_string(),
        other => format!("#\\{}", other),
    }
}

fn make_char_at(ch: char, line: usize, col: usize) -> Token {
    Token {
        typ: TokenType::Char,
        text: char_display(ch),
        num: 0,
        float: 0.0,
        ch,
        line,
        col,
    }
}

pub struct Lexer<'a> {
    chars: std::str::Chars<'a>,
    backed: Option<(char, usize, usize, usize, usize)>,
    pub last: char,
    line: usize,
    col: usize,
    last_line: usize,
    last_col: usize,
    buf: String,
}

impl<'a> Lexer<'a> {
    pub fn new(input: &'a str) -> Self {
        Lexer {
            chars: input.chars(),
            backed: None,
            last: '\0',
            line: 1,
            col: 1,
            last_line: 0,
            last_col: 0,
            buf: String::new(),
        }
    }

    pub fn read(&mut self) -> char {
        if let Some((c, before_line, before_col, after_line, after_col)) = self.backed.take() {
            self.last = c;
            self.last_line = before_line;
            self.last_col = before_col;
            self.line = after_line;
            self.col = after_col;
            return c;
        }
        self.next_rune()
    }

    fn next_rune(&mut self) -> char {
        let before_line = self.line;
        let before_col = self.col;
        let c = self.chars.next().unwrap_or(EOFRUNE);
        self.last = c;
        self.last_line = before_line;
        self.last_col = before_col;
        if c == '\n' {
            self.line += 1;
            self.col = 1;
        } else if c != EOFRUNE {
            self.col += 1;
        }
        c
    }

    pub fn peek(&mut self) -> char {
        if let Some((c, ..)) = self.backed {
            return c;
        }
        let c = self.read();
        self.back(c);
        c
    }

    pub fn back(&mut self, r: char) {
        self.backed = Some((
            r,
            self.last_line,
            self.last_col,
            self.line,
            self.col,
        ));
        self.line = self.last_line;
        self.col = self.last_col;
    }

    pub fn skip_space(&mut self) -> char {
        let mut comment = false;
        loop {
            let r = self.read();
            match r {
                '\n' | '\0' => return r,
                ';' => {
                    comment = true;
                    continue;
                }
                _ => {}
            }
            if !comment && !is_space(r) {
                self.back(r);
                return r;
            }
        }
    }

    pub fn skip_to_newline(&mut self) {
        while self.last != '\n' && self.last != EOFRUNE {
            self.next_rune();
        }
        self.backed = None;
    }

    pub fn next_token(&mut self) -> Token {
        loop {
            let r = self.read();
            let line = self.last_line;
            let col = self.last_col;
            match r {
                ' ' | '\t' | '\r' | '\n' => {}
                ';' => self.skip_to_newline(),
                '#' => {
                    if self.peek() == '|' {
                        self.read();
                        self.skip_block_comment();
                        continue;
                    }
                    if self.peek() == '\\' {
                        self.read();
                        return self.char_literal(line, col);
                    }
                    return make_char_at('#', line, col);
                }
                '\0' => return make_token_at(TokenType::EOF, "EOF", line, col),
                '(' => return make_token_at(TokenType::Lpar, "(", line, col),
                ')' => return make_token_at(TokenType::Rpar, ")", line, col),
                '.' => return make_token_at(TokenType::Dot, ".", line, col),
                '-' | '+' => {
                    if self.peek().is_ascii_digit() {
                        return self.number(r, line, col);
                    }
                    return self.alphanum(TokenType::Tiga, r, line, col);
                }
                '0'..='9' => return self.number(r, line, col),
                '\'' => return make_token_at(TokenType::Quote, "'", line, col),
                '`' => return make_token_at(TokenType::Quasiquote, "`", line, col),
                ',' => {
                    if self.peek() == '@' {
                        self.read();
                        return make_token_at(TokenType::UnquoteSplicing, ",@", line, col);
                    }
                    return make_token_at(TokenType::Unquote, ",", line, col);
                }
                '_' | '&' | 'a'..='z' | 'A'..='Z' | '?' | '!' | '*' | '/' | '<' | '>' | '=' => {
                    return self.alphanum(TokenType::Tiga, r, line, col)
                }
                '"' => return self.string_token(r, line, col),
                _ => return make_token_at(TokenType::Char, &r.to_string(), line, col),
            }
        }
    }

    fn number(&mut self, r: char, line: usize, col: usize) -> Token {
        self.buf.clear();
        self.buf.push(r);
        let mut is_float = false;
        loop {
            let c = self.read();
            if c == EOFRUNE {
                break;
            }
            if c.is_ascii_digit() {
                self.buf.push(c);
                continue;
            }
            if c == '.' && !is_float && self.peek().is_ascii_digit() {
                is_float = true;
                self.buf.push(c);
                continue;
            }
            self.back(c);
            break;
        }
        self.end_token();
        if is_float {
            make_float_at(&self.buf, line, col)
        } else {
            make_token_at(TokenType::Number, &self.buf, line, col)
        }
    }

    fn char_literal(&mut self, line: usize, col: usize) -> Token {
        let first = self.read();
        if first == EOFRUNE {
            self.error_at("unterminated character literal", "");
        }
        if !first.is_alphabetic() {
            return make_char_at(first, line, col);
        }
        self.accum(first, is_symbol_char);
        let name = self.buf.clone();
        let ch = match name.as_str() {
            "space" => ' ',
            "newline" => '\n',
            "tab" => '\t',
            "return" => '\r',
            "nul" => '\0',
            "backslash" => '\\',
            _ => {
                if let Some(hex) = name.strip_prefix('x') {
                    if !hex.is_empty() && hex.chars().all(|c| c.is_ascii_hexdigit()) {
                        match u32::from_str_radix(hex, 16).ok().and_then(char::from_u32) {
                            Some(ch) => ch,
                            None => self.error_at("invalid hex character literal", &name),
                        }
                    } else if name.chars().count() == 1 {
                        'x'
                    } else {
                        self.error_at("unknown character name", &name)
                    }
                } else if name.chars().count() == 1 {
                    name.chars().next().unwrap()
                } else {
                    self.error_at("unknown character name", &name)
                }
            }
        };
        make_char_at(ch, line, col)
    }

    fn alphanum(&mut self, typ: TokenType, r: char, line: usize, col: usize) -> Token {
        self.accum(r, is_symbol_char);
        self.end_token();
        make_token_at(typ, &self.buf, line, col)
    }

    fn skip_block_comment(&mut self) {
        let mut depth = 1usize;
        loop {
            let c = self.read();
            if c == EOFRUNE {
                self.error_at("unterminated block comment", "");
            }
            if c == '#' && self.peek() == '|' {
                self.read();
                depth += 1;
            } else if c == '|' && self.peek() == '#' {
                self.read();
                depth -= 1;
                if depth == 0 {
                    return;
                }
            }
        }
    }

    fn accum(&mut self, r: char, valid: impl Fn(char) -> bool) {
        self.buf.clear();
        let mut r = r;
        loop {
            self.buf.push(r);
            r = self.read();
            if r == EOFRUNE {
                return;
            }
            if !valid(r) {
                self.back(r);
                return;
            }
        }
    }

    fn error_at(&self, msg: &str, arg: &str) -> ! {
        lex_error(
            &format!("{}:{}: {}", self.last_line, self.last_col, msg),
            arg,
        )
    }

    fn string_token(&mut self, _r: char, line: usize, col: usize) -> Token {
        self.buf.clear();

        let mut r = self.read();
        while r != EOFRUNE {
            match r {
                '\\' => {
                    r = self.read();
                    match r {
                        EOFRUNE => break,
                        'n' => self.buf.push('\n'),
                        't' => self.buf.push('\t'),
                        'r' => self.buf.push('\r'),
                        '0' => self.buf.push('\0'),
                        '\\' => self.buf.push('\\'),
                        '"' => self.buf.push('"'),
                        other => self.buf.push(other),
                    }
                }
                '"' => {
                    return make_token_at(TokenType::String, &self.buf, line, col);
                }
                _ => {
                    self.buf.push(r);
                }
            }
            r = self.read();
        }
        self.error_at("unexpected end of string for", &self.buf);
    }

    fn end_token(&mut self) {
        let r = self.peek();
        if is_alpha_number(r) || (!is_space(r) && r != '(' && r != ')' && r != '.' && r != EOFRUNE) {
            self.error_at("invalid token after", &self.buf);
        }
    }
}

fn is_space(r: char) -> bool {
    matches!(r, ' ' | '\t' | '\n' | '\r')
}

fn is_alpha_number(r: char) -> bool {
    r == '_' || r.is_ascii_alphanumeric()
}

fn is_symbol_char(r: char) -> bool {
    r == '_'
        || r == '&'
        || r == '-'
        || r == '?'
        || r == '!'
        || r == '*'
        || r == '/'
        || r == '<'
        || r == '>'
        || r == '='
        || r.is_ascii_alphanumeric()
}

fn lex_error(msg: &str, arg: &str) -> ! {
    panic!("{} {}", msg, arg);
}
