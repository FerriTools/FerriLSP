//! Syntax highlighters (`egui::text::LayoutJob`) for all 9 supported LSP languages.

use eframe::egui::{self, Color32, FontFamily, FontId, TextFormat};
use lsp_core::analyzer::lexer::{tokenize, TokenKind};

fn fmt(color: Color32) -> TextFormat {
    TextFormat {
        font_id: FontId::new(13.0, FontFamily::Monospace),
        color,
        ..Default::default()
    }
}

const C_DEFAULT: Color32 = Color32::from_rgb(226, 232, 240);
const C_KEYWORD: Color32 = Color32::from_rgb(192, 132, 252);
const C_TYPE: Color32 = Color32::from_rgb(56, 189, 248);
const C_STRING: Color32 = Color32::from_rgb(134, 239, 172);
const C_NUMBER: Color32 = Color32::from_rgb(251, 191, 36);
const C_COMMENT: Color32 = Color32::from_rgb(100, 116, 139);
const C_KEY: Color32 = Color32::from_rgb(125, 211, 252);
const C_TAG: Color32 = Color32::from_rgb(244, 114, 182);
const C_ATTR: Color32 = Color32::from_rgb(167, 139, 250);
const C_ERROR: Color32 = Color32::from_rgb(248, 113, 113);

pub fn highlight_typescript(source: &str) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    let default_fmt = fmt(C_DEFAULT);
    let tokens = tokenize(source);
    let mut cursor = 0usize;

    for tok in tokens {
        if tok.start_byte > cursor && tok.start_byte <= source.len() {
            job.append(&source[cursor..tok.start_byte], 0.0, default_fmt.clone());
        }
        let color = match tok.kind {
            TokenKind::Keyword => C_KEYWORD,
            TokenKind::TypeKeyword => C_TYPE,
            TokenKind::StringLiteral | TokenKind::TemplateLiteral => C_STRING,
            TokenKind::Number => C_NUMBER,
            TokenKind::LineComment | TokenKind::BlockComment => C_COMMENT,
            TokenKind::DocComment => Color32::from_rgb(148, 163, 184),
            TokenKind::UnterminatedString | TokenKind::UnterminatedComment => C_ERROR,
            TokenKind::Arrow | TokenKind::Operator => C_KEY,
            _ => C_DEFAULT,
        };
        if tok.end_byte <= source.len() && tok.start_byte <= tok.end_byte {
            job.append(&source[tok.start_byte..tok.end_byte], 0.0, fmt(color));
            cursor = tok.end_byte;
        }
    }
    if cursor < source.len() {
        job.append(&source[cursor..], 0.0, default_fmt);
    }
    job
}

pub fn highlight_yaml(source: &str) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    for (idx, line) in source.split('\n').enumerate() {
        if idx > 0 {
            job.append("\n", 0.0, fmt(C_DEFAULT));
        }
        let trimmed = line.trim_start();
        if trimmed.starts_with('#') {
            job.append(line, 0.0, fmt(C_COMMENT));
            continue;
        }
        if let Some(colon) = line.find(':') {
            let before = &line[..colon];
            let after = &line[colon + 1..];
            if !line[colon..].starts_with("://") {
                job.append(before, 0.0, fmt(C_KEY));
                job.append(":", 0.0, fmt(C_KEYWORD));
                highlight_yaml_value(&mut job, after);
                continue;
            }
        }
        if let Some(dash_pos) = line.find("- ") {
            job.append(&line[..dash_pos], 0.0, fmt(C_DEFAULT));
            job.append("- ", 0.0, fmt(C_KEYWORD));
            highlight_yaml_value(&mut job, &line[dash_pos + 2..]);
        } else {
            job.append(line, 0.0, fmt(C_DEFAULT));
        }
    }
    job
}

fn highlight_yaml_value(job: &mut egui::text::LayoutJob, val: &str) {
    let (main_part, comment_part) = if let Some(h) = val.find(" #") {
        (&val[..h], Some(&val[h..]))
    } else {
        (val, None)
    };
    let t = main_part.trim();
    let color = if t.starts_with('&') || t.starts_with('*') {
        C_TAG
    } else if t.starts_with('"') || t.starts_with('\'') {
        C_STRING
    } else if matches!(t, "true" | "false" | "null" | "~") {
        C_KEYWORD
    } else if !t.is_empty() && t.parse::<f64>().is_ok() {
        C_NUMBER
    } else {
        C_DEFAULT
    };
    job.append(main_part, 0.0, fmt(color));
    if let Some(c) = comment_part {
        job.append(c, 0.0, fmt(C_COMMENT));
    }
}

pub fn highlight_html(source: &str) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    let bytes = source.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if source[i..].starts_with("<!--") {
            let end = source[i..].find("-->").map(|e| i + e + 3).unwrap_or(bytes.len());
            job.append(&source[i..end], 0.0, fmt(C_COMMENT));
            i = end;
            continue;
        }
        if bytes[i] == b'<' {
            let end = source[i..].find('>').map(|e| i + e + 1).unwrap_or(bytes.len());
            let tag = &source[i..end];
            highlight_tag(&mut job, tag);
            i = end;
            continue;
        }
        let next_lt = source[i..].find('<').map(|e| i + e).unwrap_or(bytes.len());
        job.append(&source[i..next_lt], 0.0, fmt(C_DEFAULT));
        i = next_lt;
    }
    job
}

fn highlight_tag(job: &mut egui::text::LayoutJob, tag: &str) {
    let mut i = 0;
    let bytes = tag.as_bytes();
    while i < bytes.len() {
        let ch = tag[i..].chars().next().unwrap_or(' ');
        if ch == '<' || ch == '>' || ch == '/' {
            job.append(&tag[i..i + 1], 0.0, fmt(C_COMMENT));
            i += 1;
            continue;
        }
        if ch == '"' || ch == '\'' {
            let q = ch;
            let start = i;
            i += 1;
            while i < bytes.len() && tag.as_bytes()[i] != q as u8 {
                i += 1;
            }
            if i < bytes.len() {
                i += 1;
            }
            job.append(&tag[start..i], 0.0, fmt(C_STRING));
            continue;
        }
        if ch.is_whitespace() || ch == '=' {
            job.append(&tag[i..i + ch.len_utf8()], 0.0, fmt(C_DEFAULT));
            i += ch.len_utf8();
            continue;
        }
        let start = i;
        while i < bytes.len() {
            let b = bytes[i];
            if b.is_ascii_whitespace() || matches!(b, b'=' | b'>' | b'/' | b'"' | b'\'') {
                break;
            }
            i += 1;
        }
        let is_tag_name = start <= 2;
        job.append(&tag[start..i], 0.0, fmt(if is_tag_name { C_TAG } else { C_ATTR }));
    }
}

pub fn highlight_css(source: &str) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    for (idx, line) in source.split('\n').enumerate() {
        if idx > 0 {
            job.append("\n", 0.0, fmt(C_DEFAULT));
        }
        let trimmed = line.trim();
        if trimmed.starts_with("/*") || trimmed.starts_with('*') {
            job.append(line, 0.0, fmt(C_COMMENT));
            continue;
        }
        if line.contains('{') || line.contains('}') {
            job.append(line, 0.0, fmt(C_TAG));
            continue;
        }
        if let Some(colon) = line.find(':') {
            let prop = &line[..colon];
            let val = &line[colon + 1..];
            let prop_color = if prop.trim().starts_with("--") { C_TYPE } else { C_KEY };
            job.append(prop, 0.0, fmt(prop_color));
            job.append(":", 0.0, fmt(C_DEFAULT));
            if let Some(imp) = val.find("!important") {
                job.append(&val[..imp], 0.0, fmt(C_STRING));
                job.append("!important", 0.0, fmt(C_ERROR));
                job.append(&val[imp + 10..], 0.0, fmt(C_DEFAULT));
            } else {
                job.append(val, 0.0, fmt(C_STRING));
            }
        } else {
            job.append(line, 0.0, fmt(C_DEFAULT));
        }
    }
    job
}

pub fn highlight_sql(source: &str) -> egui::text::LayoutJob {
    const SQL_KWS: &[&str] = &[
        "SELECT", "FROM", "WHERE", "CREATE", "TABLE", "VIEW", "INDEX", "PRIMARY", "KEY", "NOT",
        "NULL", "INSERT", "INTO", "VALUES", "UPDATE", "SET", "DELETE", "JOIN", "LEFT", "INNER",
        "ON", "GROUP", "ORDER", "BY", "LIMIT", "AS", "WITH", "AND", "OR", "INTEGER", "TEXT",
        "VARCHAR", "BOOLEAN",
    ];
    let mut job = egui::text::LayoutJob::default();
    for (idx, line) in source.split('\n').enumerate() {
        if idx > 0 {
            job.append("\n", 0.0, fmt(C_DEFAULT));
        }
        if line.trim_start().starts_with("--") {
            job.append(line, 0.0, fmt(C_COMMENT));
            continue;
        }
        let bytes = line.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] == b'\'' {
                let start = i;
                i += 1;
                while i < bytes.len() && bytes[i] != b'\'' {
                    i += 1;
                }
                if i < bytes.len() {
                    i += 1;
                }
                job.append(&line[start..i], 0.0, fmt(C_STRING));
                continue;
            }
            if bytes[i].is_ascii_digit() {
                let start = i;
                while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'.') {
                    i += 1;
                }
                job.append(&line[start..i], 0.0, fmt(C_NUMBER));
                continue;
            }
            if bytes[i].is_ascii_alphabetic() || bytes[i] == b'_' {
                let start = i;
                while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                    i += 1;
                }
                let word = &line[start..i];
                let is_kw = SQL_KWS.contains(&word.to_uppercase().as_str());
                job.append(word, 0.0, fmt(if is_kw { C_KEYWORD } else { C_DEFAULT }));
                continue;
            }
            let ch = line[i..].chars().next().unwrap_or(' ');
            job.append(&line[i..i + ch.len_utf8()], 0.0, fmt(C_KEY));
            i += ch.len_utf8();
        }
    }
    job
}

pub fn highlight_bash(source: &str) -> egui::text::LayoutJob {
    const BASH_KWS: &[&str] = &[
        "if", "then", "else", "elif", "fi", "for", "while", "do", "done", "case", "esac",
        "function", "return", "exit", "export", "local", "echo", "cd", "set",
    ];
    let mut job = egui::text::LayoutJob::default();
    for (idx, line) in source.split('\n').enumerate() {
        if idx > 0 {
            job.append("\n", 0.0, fmt(C_DEFAULT));
        }
        let trimmed = line.trim_start();
        if trimmed.starts_with("#!") {
            job.append(line, 0.0, fmt(C_ATTR));
            continue;
        }
        if trimmed.starts_with('#') {
            job.append(line, 0.0, fmt(C_COMMENT));
            continue;
        }
        let bytes = line.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] == b'"' || bytes[i] == b'\'' {
                let q = bytes[i];
                let start = i;
                i += 1;
                while i < bytes.len() && bytes[i] != q {
                    i += 1;
                }
                if i < bytes.len() {
                    i += 1;
                }
                job.append(&line[start..i], 0.0, fmt(C_STRING));
                continue;
            }
            if bytes[i] == b'$' {
                let start = i;
                i += 1;
                while i < bytes.len()
                    && (bytes[i].is_ascii_alphanumeric() || matches!(bytes[i], b'_' | b'{' | b'}'))
                {
                    i += 1;
                }
                job.append(&line[start..i], 0.0, fmt(C_TYPE));
                continue;
            }
            if bytes[i].is_ascii_alphabetic() || bytes[i] == b'_' {
                let start = i;
                while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                    i += 1;
                }
                let word = &line[start..i];
                let is_kw = BASH_KWS.contains(&word);
                job.append(word, 0.0, fmt(if is_kw { C_KEYWORD } else { C_DEFAULT }));
                continue;
            }
            let ch = line[i..].chars().next().unwrap_or(' ');
            job.append(&line[i..i + ch.len_utf8()], 0.0, fmt(C_DEFAULT));
            i += ch.len_utf8();
        }
    }
    job
}

pub fn highlight_json(source: &str) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    let bytes = source.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'"' {
            let start = i;
            i += 1;
            while i < bytes.len() {
                if bytes[i] == b'\\' && i + 1 < bytes.len() {
                    i += 2;
                    continue;
                }
                if bytes[i] == b'"' {
                    i += 1;
                    break;
                }
                i += 1;
            }
            let is_key = source[i..].trim_start().starts_with(':');
            job.append(&source[start..i], 0.0, fmt(if is_key { C_KEY } else { C_STRING }));
            continue;
        }
        if bytes[i].is_ascii_digit() || (bytes[i] == b'-' && i + 1 < bytes.len() && bytes[i + 1].is_ascii_digit()) {
            let start = i;
            i += 1;
            while i < bytes.len() && (bytes[i].is_ascii_digit() || matches!(bytes[i], b'.' | b'e' | b'E' | b'+' | b'-')) {
                i += 1;
            }
            job.append(&source[start..i], 0.0, fmt(C_NUMBER));
            continue;
        }
        if bytes[i].is_ascii_alphabetic() {
            let start = i;
            while i < bytes.len() && bytes[i].is_ascii_alphabetic() {
                i += 1;
            }
            let word = &source[start..i];
            let color = if matches!(word, "true" | "false" | "null") {
                C_KEYWORD
            } else {
                C_ERROR
            };
            job.append(word, 0.0, fmt(color));
            continue;
        }
        let ch = source[i..].chars().next().unwrap_or(' ');
        let color = if matches!(ch, '{' | '}' | '[' | ']') {
            C_ATTR
        } else {
            C_DEFAULT
        };
        job.append(&source[i..i + ch.len_utf8()], 0.0, fmt(color));
        i += ch.len_utf8();
    }
    job
}

pub fn highlight_dockerfile(source: &str) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    for (idx, line) in source.split('\n').enumerate() {
        if idx > 0 {
            job.append("\n", 0.0, fmt(C_DEFAULT));
        }
        let trimmed = line.trim_start();
        if trimmed.starts_with('#') {
            job.append(line, 0.0, fmt(C_COMMENT));
            continue;
        }
        if let Some(sp) = trimmed.find(char::is_whitespace) {
            let lead = line.len() - trimmed.len();
            job.append(&line[..lead], 0.0, fmt(C_DEFAULT));
            job.append(&trimmed[..sp], 0.0, fmt(C_KEYWORD));
            job.append(&trimmed[sp..], 0.0, fmt(C_STRING));
        } else {
            job.append(line, 0.0, fmt(C_KEYWORD));
        }
    }
    job
}

pub fn highlight_markdown(source: &str) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    let mut in_fence = false;
    for (idx, line) in source.split('\n').enumerate() {
        if idx > 0 {
            job.append("\n", 0.0, fmt(C_DEFAULT));
        }
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") {
            in_fence = !in_fence;
            job.append(line, 0.0, fmt(C_ATTR));
            continue;
        }
        if in_fence {
            job.append(line, 0.0, fmt(C_STRING));
        } else if trimmed.starts_with('#') {
            job.append(line, 0.0, fmt(C_KEY));
        } else if trimmed.starts_with('-') || trimmed.starts_with('*') {
            job.append(line, 0.0, fmt(C_NUMBER));
        } else if line.contains("](") {
            job.append(line, 0.0, fmt(C_TYPE));
        } else {
            job.append(line, 0.0, fmt(C_DEFAULT));
        }
    }
    job
}

pub fn highlight_laravel(source: &str) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    for (idx, line) in source.split('\n').enumerate() {
        if idx > 0 {
            job.append("\n", 0.0, fmt(C_DEFAULT));
        }
        let trimmed = line.trim_start();
        if trimmed.starts_with("{{--") || trimmed.starts_with("//") {
            job.append(line, 0.0, fmt(C_COMMENT));
        } else if trimmed.starts_with('@') {
            job.append(line, 0.0, fmt(C_KEYWORD));
        } else if line.contains("{!!") {
            job.append(line, 0.0, fmt(C_ERROR));
        } else if line.contains("{{") {
            job.append(line, 0.0, fmt(C_TYPE));
        } else if line.contains("Route::") {
            job.append(line, 0.0, fmt(C_STRING));
        } else {
            job.append(line, 0.0, fmt(C_DEFAULT));
        }
    }
    job
}
