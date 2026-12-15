//! Single-pass TypeScript / JavaScript lexer with UTF-16 column tracking for LSP.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenKind {
    Keyword,
    TypeKeyword,
    Identifier,
    Number,
    StringLiteral,
    TemplateLiteral,
    LineComment,
    BlockComment,
    DocComment,
    Operator,
    LParen,
    RParen,
    LBrace,
    RBrace,
    LBracket,
    RBracket,
    Colon,
    Semicolon,
    Comma,
    Dot,
    Arrow,
    Question,
    At,
    UnterminatedString,
    UnterminatedComment,
}

#[derive(Debug, Clone)]
pub struct Token {
    pub kind: TokenKind,
    pub text: String,
    pub start_byte: usize,
    pub end_byte: usize,
    pub line: u32,
    pub col_utf16: u32,
    pub end_line: u32,
    pub end_col_utf16: u32,
}

pub const TS_KEYWORDS: &[&str] = &[
    "abstract",
    "as",
    "async",
    "await",
    "break",
    "case",
    "catch",
    "class",
    "const",
    "constructor",
    "continue",
    "debugger",
    "declare",
    "default",
    "delete",
    "do",
    "else",
    "enum",
    "export",
    "extends",
    "false",
    "finally",
    "for",
    "from",
    "function",
    "get",
    "if",
    "implements",
    "import",
    "in",
    "infer",
    "instanceof",
    "interface",
    "is",
    "keyof",
    "let",
    "module",
    "namespace",
    "new",
    "null",
    "of",
    "override",
    "private",
    "protected",
    "public",
    "readonly",
    "return",
    "satisfies",
    "set",
    "static",
    "super",
    "switch",
    "this",
    "throw",
    "true",
    "try",
    "type",
    "typeof",
    "undefined",
    "var",
    "void",
    "while",
    "yield",
];

pub const TS_BUILTIN_TYPES: &[&str] = &[
    "any",
    "bigint",
    "boolean",
    "never",
    "number",
    "object",
    "string",
    "symbol",
    "unknown",
    "void",
    "Array",
    "Promise",
    "Record",
    "Partial",
    "Required",
    "Readonly",
    "Pick",
    "Omit",
    "Map",
    "Set",
    "Date",
    "Error",
    "RegExp",
];

pub fn is_keyword(word: &str) -> bool {
    TS_KEYWORDS.binary_search(&word).is_ok()
}

pub fn is_builtin_type(word: &str) -> bool {
    TS_BUILTIN_TYPES.contains(&word)
}

pub fn tokenize(source: &str) -> Vec<Token> {
    let mut tokens = Vec::with_capacity(source.len() / 4);
    let bytes = source.as_bytes();
    let len = bytes.len();
    let mut i = 0;
    let mut line: u32 = 0;
    let mut col: u32 = 0;

    while i < len {
        let ch = match source[i..].chars().next() {
            Some(c) => c,
            None => break,
        };

        if ch == ' ' || ch == '\t' || ch == '\r' {
            i += ch.len_utf8();
            col += ch.len_utf16() as u32;
            continue;
        }
        if ch == '\n' {
            i += 1;
            line += 1;
            col = 0;
            continue;
        }

        let start_byte = i;
        let start_line = line;
        let start_col = col;

        // Comments
        if ch == '/' && i + 1 < len {
            let next = bytes[i + 1];
            if next == b'/' {
                i += 2;
                col += 2;
                while i < len && bytes[i] != b'\n' {
                    if let Some(c) = source[i..].chars().next() {
                        i += c.len_utf8();
                        col += c.len_utf16() as u32;
                    } else {
                        break;
                    }
                }
                tokens.push(Token {
                    kind: TokenKind::LineComment,
                    text: source[start_byte..i].to_string(),
                    start_byte,
                    end_byte: i,
                    line: start_line,
                    col_utf16: start_col,
                    end_line: line,
                    end_col_utf16: col,
                });
                continue;
            } else if next == b'*' {
                let is_doc = i + 2 < len && bytes[i + 2] == b'*' && !(i + 3 < len && bytes[i + 3] == b'/');
                i += 2;
                col += 2;
                let mut closed = false;
                while i < len {
                    if bytes[i] == b'*' && i + 1 < len && bytes[i + 1] == b'/' {
                        i += 2;
                        col += 2;
                        closed = true;
                        break;
                    }
                    if let Some(c) = source[i..].chars().next() {
                        i += c.len_utf8();
                        if c == '\n' {
                            line += 1;
                            col = 0;
                        } else {
                            col += c.len_utf16() as u32;
                        }
                    } else {
                        break;
                    }
                }
                let kind = if !closed {
                    TokenKind::UnterminatedComment
                } else if is_doc {
                    TokenKind::DocComment
                } else {
                    TokenKind::BlockComment
                };
                tokens.push(Token {
                    kind,
                    text: source[start_byte..i].to_string(),
                    start_byte,
                    end_byte: i,
                    line: start_line,
                    col_utf16: start_col,
                    end_line: line,
                    end_col_utf16: col,
                });
                continue;
            }
        }

        // Strings and template literals
        if ch == '"' || ch == '\'' || ch == '`' {
            let quote = ch;
            i += 1;
            col += 1;
            let mut closed = false;
            let mut escaped = false;
            while i < len {
                let Some(c) = source[i..].chars().next() else {
                    break;
                };
                if c == '\n' && quote != '`' {
                    break;
                }
                i += c.len_utf8();
                if c == '\n' {
                    line += 1;
                    col = 0;
                } else {
                    col += c.len_utf16() as u32;
                }
                if escaped {
                    escaped = false;
                    continue;
                }
                if c == '\\' {
                    escaped = true;
                    continue;
                }
                if c == quote {
                    closed = true;
                    break;
                }
            }
            let kind = if !closed {
                TokenKind::UnterminatedString
            } else if quote == '`' {
                TokenKind::TemplateLiteral
            } else {
                TokenKind::StringLiteral
            };
            tokens.push(Token {
                kind,
                text: source[start_byte..i].to_string(),
                start_byte,
                end_byte: i,
                line: start_line,
                col_utf16: start_col,
                end_line: line,
                end_col_utf16: col,
            });
            continue;
        }

        // Numbers
        if ch.is_ascii_digit() {
            while i < len {
                let b = bytes[i];
                if b.is_ascii_alphanumeric() || b == b'_' || b == b'.' {
                    i += 1;
                    col += 1;
                } else {
                    break;
                }
            }
            tokens.push(Token {
                kind: TokenKind::Number,
                text: source[start_byte..i].to_string(),
                start_byte,
                end_byte: i,
                line: start_line,
                col_utf16: start_col,
                end_line: line,
                end_col_utf16: col,
            });
            continue;
        }

        // Identifiers & keywords
        if ch.is_alphabetic() || ch == '_' || ch == '$' {
            while i < len {
                if let Some(c) = source[i..].chars().next() {
                    if c.is_alphanumeric() || c == '_' || c == '$' {
                        i += c.len_utf8();
                        col += c.len_utf16() as u32;
                    } else {
                        break;
                    }
                } else {
                    break;
                }
            }
            let word = &source[start_byte..i];
            let kind = if is_keyword(word) {
                TokenKind::Keyword
            } else if is_builtin_type(word) {
                TokenKind::TypeKeyword
            } else {
                TokenKind::Identifier
            };
            tokens.push(Token {
                kind,
                text: word.to_string(),
                start_byte,
                end_byte: i,
                line: start_line,
                col_utf16: start_col,
                end_line: line,
                end_col_utf16: col,
            });
            continue;
        }

        // Arrow =>
        if ch == '=' && i + 1 < len && bytes[i + 1] == b'>' {
            i += 2;
            col += 2;
            tokens.push(Token {
                kind: TokenKind::Arrow,
                text: "=>".to_string(),
                start_byte,
                end_byte: i,
                line: start_line,
                col_utf16: start_col,
                end_line: line,
                end_col_utf16: col,
            });
            continue;
        }

        // Single-char punctuation & operators
        i += ch.len_utf8();
        col += ch.len_utf16() as u32;
        let kind = match ch {
            '(' => TokenKind::LParen,
            ')' => TokenKind::RParen,
            '{' => TokenKind::LBrace,
            '}' => TokenKind::RBrace,
            '[' => TokenKind::LBracket,
            ']' => TokenKind::RBracket,
            ':' => TokenKind::Colon,
            ';' => TokenKind::Semicolon,
            ',' => TokenKind::Comma,
            '.' => TokenKind::Dot,
            '?' => TokenKind::Question,
            '@' => TokenKind::At,
            _ => TokenKind::Operator,
        };
        tokens.push(Token {
            kind,
            text: source[start_byte..i].to_string(),
            start_byte,
            end_byte: i,
            line: start_line,
            col_utf16: start_col,
            end_line: line,
            end_col_utf16: col,
        });
    }

    tokens
}
