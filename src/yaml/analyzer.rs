//! Fast, 100% Safe Rust YAML 1.2 analyzer:
//! - Key/mapping hierarchy, document symbols, folding ranges, indentation tracking
//! - Anchors (`&name`) & aliases (`*name`) with Go-to-Definition and Rename
//! - Modeline `$schema` & URL document links
//! - Diagnostics: tab indentation, duplicate keys, missing space after `:`, unclosed quotes,
//!   unused anchors, undefined aliases
//! - Deterministic YAML formatter

use std::collections::{HashMap, HashSet};
use std::time::Instant;

use crate::lsp::protocol::{
    Diagnostic, DiagnosticSeverity, FoldingRange, Position, Range, SymbolKind,
};

#[derive(Debug, Clone)]
pub struct YamlSymbol {
    pub name: String,
    pub full_path: String,
    pub kind: SymbolKind,
    pub value_type: String,
    pub value_preview: String,
    pub documentation: Option<String>,
    pub range: Range,
    pub selection_range: Range,
    pub indent: usize,
}

#[derive(Debug, Clone)]
pub struct YamlAnchor {
    pub name: String,
    pub range: Range,
    pub line: u32,
}

#[derive(Debug, Clone)]
pub struct YamlAlias {
    pub name: String,
    pub range: Range,
}

#[derive(Debug, Clone)]
pub struct YamlLink {
    pub range: Range,
    pub target: String,
    pub tooltip: String,
}

#[derive(Debug, Clone)]
pub struct YamlAnalysis {
    pub symbols: Vec<YamlSymbol>,
    pub anchors: Vec<YamlAnchor>,
    pub aliases: Vec<YamlAlias>,
    pub links: Vec<YamlLink>,
    pub diagnostics: Vec<Diagnostic>,
    pub folding_ranges: Vec<FoldingRange>,
    pub schema_url: Option<String>,
    pub parse_time_us: u64,
}

impl YamlAnalysis {
    pub fn symbol_at(&self, pos: Position) -> Option<&YamlSymbol> {
        self.symbols
            .iter()
            .find(|s| pos.line == s.selection_range.start.line)
    }

    pub fn anchor_for_alias_at(&self, pos: Position) -> Option<&YamlAnchor> {
        let alias = self.aliases.iter().find(|a| {
            pos.line == a.range.start.line
                && pos.character >= a.range.start.character
                && pos.character <= a.range.end.character
        })?;
        self.anchors.iter().find(|anc| anc.name == alias.name)
    }

    pub fn anchor_or_alias_name_at(&self, pos: Position) -> Option<(&str, Range)> {
        if let Some(a) = self.aliases.iter().find(|a| {
            pos.line == a.range.start.line
                && pos.character >= a.range.start.character
                && pos.character <= a.range.end.character
        }) {
            return Some((&a.name, a.range));
        }
        if let Some(anc) = self.anchors.iter().find(|anc| {
            pos.line == anc.range.start.line
                && pos.character >= anc.range.start.character
                && pos.character <= anc.range.end.character
        }) {
            return Some((&anc.name, anc.range));
        }
        None
    }
}

pub fn analyze_yaml(source: &str) -> YamlAnalysis {
    let started = Instant::now();

    let mut symbols: Vec<YamlSymbol> = Vec::new();
    let mut anchors: Vec<YamlAnchor> = Vec::new();
    let mut aliases: Vec<YamlAlias> = Vec::new();
    let mut links: Vec<YamlLink> = Vec::new();
    let mut diagnostics: Vec<Diagnostic> = Vec::new();
    let mut folding_ranges: Vec<FoldingRange> = Vec::new();
    let mut schema_url: Option<String> = None;

    // Stack of (indent, key_name, line_start) for hierarchy & folding
    let mut path_stack: Vec<(usize, String, u32)> = Vec::new();
    // Duplicate key detection: (doc_index, parent_path, key) -> line
    let mut seen_keys: HashMap<(usize, String, String), u32> = HashMap::new();
    let mut doc_index: usize = 0;
    let mut pending_comment: Vec<String> = Vec::new();

    let lines: Vec<&str> = source.lines().collect();

    for (line_idx, raw_line) in lines.iter().enumerate() {
        let line_no = line_idx as u32;

        // Detect tabs in indentation (forbidden by YAML 1.2)
        if let Some(tab_pos) = raw_line.find('\t') {
            let leading = &raw_line[..tab_pos];
            if leading.chars().all(|c| c == ' ') {
                diagnostics.push(Diagnostic {
                    range: Range {
                        start: Position {
                            line: line_no,
                            character: tab_pos as u32,
                        },
                        end: Position {
                            line: line_no,
                            character: (tab_pos + 1) as u32,
                        },
                    },
                    severity: Some(DiagnosticSeverity::Error as u32),
                    code: Some("YAML001".to_string()),
                    source: Some("yaml-lsp-rust".to_string()),
                    message: "Tabs are not allowed for indentation in YAML; use spaces."
                        .to_string(),
                });
            }
        }

        let trimmed = raw_line.trim();
        if trimmed.is_empty() {
            pending_comment.clear();
            continue;
        }

        // Extract any http(s):// links (including modeline `$schema=...`)
        if let Some(url_start) = raw_line.find("http://").or_else(|| raw_line.find("https://")) {
            let url_slice = &raw_line[url_start..];
            let url_len = url_slice
                .find(|c: char| c.is_whitespace() || c == '"' || c == '\'' || c == ')')
                .unwrap_or(url_slice.len());
            let url = &url_slice[..url_len];
            let is_schema = raw_line.contains("$schema=");
            if is_schema && schema_url.is_none() {
                schema_url = Some(url.to_string());
            }
            links.push(YamlLink {
                range: Range {
                    start: Position {
                        line: line_no,
                        character: url_start as u32,
                    },
                    end: Position {
                        line: line_no,
                        character: (url_start + url_len) as u32,
                    },
                },
                target: url.to_string(),
                tooltip: if is_schema {
                    "Abrir JSON Schema de YAML".to_string()
                } else {
                    "Abrir enlace".to_string()
                },
            });
        }

        // Comments
        if let Some(comment_body) = trimmed.strip_prefix('#') {
            pending_comment.push(comment_body.trim().to_string());
            continue;
        }

        // Multi-document separator `---`
        if trimmed == "---" || trimmed == "..." {
            close_folding_ranges(&mut path_stack, 0, line_no.saturating_sub(1), &mut folding_ranges);
            doc_index += 1;
            pending_comment.clear();
            continue;
        }

        let indent = raw_line.bytes().take_while(|&b| b == b' ').count();

        // Check unclosed quotes on this line
        check_unclosed_quotes(raw_line, line_no, &mut diagnostics);

        // Scan anchors (&name) and aliases (*name) on this line
        scan_anchors_and_aliases(raw_line, line_no, &mut anchors, &mut aliases);

        // Pop scopes with indent >= current indent and emit folding ranges
        close_folding_ranges(&mut path_stack, indent, line_no.saturating_sub(1), &mut folding_ranges);

        // Strip leading sequence dash `- ` if present
        let (effective_slice, key_offset_in_line) = if let Some(rest) = trimmed.strip_prefix("- ") {
            (rest, indent + 2)
        } else if trimmed == "-" {
            pending_comment.clear();
            continue;
        } else {
            (trimmed, indent)
        };

        // Parse `key: value` mapping entry
        if let Some((key_raw, val_raw, missing_space)) = split_yaml_mapping(effective_slice) {
            let key = key_raw.trim().trim_matches('"').trim_matches('\'');
            if key.is_empty() {
                pending_comment.clear();
                continue;
            }

            if missing_space {
                let colon_col = (key_offset_in_line + key_raw.len()) as u32;
                diagnostics.push(Diagnostic {
                    range: Range {
                        start: Position {
                            line: line_no,
                            character: colon_col,
                        },
                        end: Position {
                            line: line_no,
                            character: colon_col + 2,
                        },
                    },
                    severity: Some(DiagnosticSeverity::Error as u32),
                    code: Some("YAML003".to_string()),
                    source: Some("yaml-lsp-rust".to_string()),
                    message: format!(
                        "Missing space after ':' in mapping key '{}'.",
                        key
                    ),
                });
            }

            let parent_path = path_stack
                .iter()
                .map(|(_, k, _)| k.as_str())
                .collect::<Vec<_>>()
                .join(".");
            let full_path = if parent_path.is_empty() {
                key.to_string()
            } else {
                format!("{}.{}", parent_path, key)
            };

            let dup_key = (doc_index, parent_path, key.to_string());
            if let Some(&first_line) = seen_keys.get(&dup_key) {
                diagnostics.push(Diagnostic {
                    range: Range {
                        start: Position {
                            line: line_no,
                            character: key_offset_in_line as u32,
                        },
                        end: Position {
                            line: line_no,
                            character: (key_offset_in_line + key_raw.len()) as u32,
                        },
                    },
                    severity: Some(DiagnosticSeverity::Error as u32),
                    code: Some("YAML002".to_string()),
                    source: Some("yaml-lsp-rust".to_string()),
                    message: format!(
                        "Duplicate mapping key '{}' (already defined on line {}).",
                        key,
                        first_line + 1
                    ),
                });
            } else {
                seen_keys.insert(dup_key, line_no);
            }

            let val_clean = strip_inline_comment(val_raw).trim();
            let (val_type, sym_kind) = classify_yaml_value(val_clean);

            let sel_range = Range {
                start: Position {
                    line: line_no,
                    character: key_offset_in_line as u32,
                },
                end: Position {
                    line: line_no,
                    character: (key_offset_in_line + key_raw.len()) as u32,
                },
            };
            let full_range = Range {
                start: sel_range.start,
                end: Position {
                    line: line_no,
                    character: raw_line.len() as u32,
                },
            };

            let doc = if pending_comment.is_empty() {
                None
            } else {
                Some(pending_comment.join("\n"))
            };
            pending_comment.clear();

            symbols.push(YamlSymbol {
                name: key.to_string(),
                full_path,
                kind: sym_kind,
                value_type: val_type.to_string(),
                value_preview: if val_clean.is_empty() {
                    "{...}".to_string()
                } else {
                    val_clean.to_string()
                },
                documentation: doc,
                range: full_range,
                selection_range: sel_range,
                indent,
            });

            if val_clean.is_empty() || val_clean.starts_with('&') {
                path_stack.push((indent, key.to_string(), line_no));
            }
        } else {
            pending_comment.clear();
        }
    }

    let last_line = lines.len().saturating_sub(1) as u32;
    close_folding_ranges(&mut path_stack, 0, last_line, &mut folding_ranges);

    // Anchor & alias cross-validation (mirrors unused-anchors.ts)
    let anchor_names: HashSet<&str> = anchors.iter().map(|a| a.name.as_str()).collect();
    let alias_names: HashSet<&str> = aliases.iter().map(|a| a.name.as_str()).collect();

    for alias in &aliases {
        if !anchor_names.contains(alias.name.as_str()) {
            diagnostics.push(Diagnostic {
                range: alias.range,
                severity: Some(DiagnosticSeverity::Error as u32),
                code: Some("YAML006".to_string()),
                source: Some("yaml-lsp-rust".to_string()),
                message: format!("Undefined YAML alias '*{}': no matching '&{}' anchor found.", alias.name, alias.name),
            });
        }
    }
    for anchor in &anchors {
        if !alias_names.contains(anchor.name.as_str()) {
            diagnostics.push(Diagnostic {
                range: anchor.range,
                severity: Some(DiagnosticSeverity::Hint as u32),
                code: Some("YAML005".to_string()),
                source: Some("yaml-lsp-rust".to_string()),
                message: format!("Unused anchor '&{}': never referenced by an alias.", anchor.name),
            });
        }
    }

    let parse_time_us = started.elapsed().as_micros() as u64;

    YamlAnalysis {
        symbols,
        anchors,
        aliases,
        links,
        diagnostics,
        folding_ranges,
        schema_url,
        parse_time_us,
    }
}

fn close_folding_ranges(
    stack: &mut Vec<(usize, String, u32)>,
    current_indent: usize,
    end_line: u32,
    folding_ranges: &mut Vec<FoldingRange>,
) {
    while let Some(&(top_indent, _, start_line)) = stack.last() {
        if top_indent >= current_indent {
            stack.pop();
            if end_line > start_line {
                folding_ranges.push(FoldingRange {
                    start_line,
                    end_line,
                    kind: Some("region".to_string()),
                });
            }
        } else {
            break;
        }
    }
}

fn split_yaml_mapping(slice: &str) -> Option<(&str, &str, bool)> {
    let bytes = slice.as_bytes();
    let mut in_single = false;
    let mut in_double = false;
    for (i, &b) in bytes.iter().enumerate() {
        match b {
            b'\'' if !in_double => in_single = !in_single,
            b'"' if !in_single => in_double = !in_double,
            b':' if !in_single && !in_double => {
                // Ignore `://` URLs
                if slice[i..].starts_with("://") {
                    continue;
                }
                let key = &slice[..i];
                let rest = &slice[i + 1..];
                if rest.is_empty() || rest.starts_with(' ') || rest.starts_with('\t') {
                    return Some((key, rest, false));
                }
                // Missing space after colon (e.g. `port:8080`)
                if key.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '-' || c == '.') {
                    return Some((key, rest, true));
                }
            }
            _ => {}
        }
    }
    None
}

fn strip_inline_comment(val: &str) -> &str {
    let mut in_single = false;
    let mut in_double = false;
    for (i, ch) in val.char_indices() {
        match ch {
            '\'' if !in_double => in_single = !in_single,
            '"' if !in_single => in_double = !in_double,
            '#' if !in_single && !in_double => {
                if i == 0 || val.as_bytes()[i - 1] == b' ' {
                    return &val[..i];
                }
            }
            _ => {}
        }
    }
    val
}

fn classify_yaml_value(val: &str) -> (&'static str, SymbolKind) {
    if val.is_empty() {
        return ("mapping", SymbolKind::Class);
    }
    if val.starts_with('[') {
        return ("sequence", SymbolKind::Property);
    }
    if val.starts_with('{') {
        return ("mapping", SymbolKind::Class);
    }
    if val.starts_with('&') {
        return ("anchor", SymbolKind::Interface);
    }
    if val.starts_with('*') {
        return ("alias", SymbolKind::Variable);
    }
    if matches!(val, "true" | "false" | "True" | "False" | "TRUE" | "FALSE") {
        return ("boolean", SymbolKind::Constant);
    }
    if matches!(val, "null" | "~" | "Null" | "NULL") {
        return ("null", SymbolKind::Constant);
    }
    if val.parse::<i64>().is_ok() {
        return ("integer", SymbolKind::Constant);
    }
    if val.parse::<f64>().is_ok() {
        return ("float", SymbolKind::Constant);
    }
    ("string", SymbolKind::Property)
}

fn check_unclosed_quotes(line: &str, line_no: u32, diagnostics: &mut Vec<Diagnostic>) {
    let mut in_single = false;
    let mut in_double = false;
    let mut quote_col: u32 = 0;
    let mut escaped = false;
    for (i, ch) in line.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if ch == '\\' && in_double {
            escaped = true;
            continue;
        }
        if ch == '#' && !in_single && !in_double && (i == 0 || line.as_bytes()[i - 1] == b' ') {
            break;
        }
        if ch == '"' && !in_single {
            if !in_double {
                quote_col = i as u32;
            }
            in_double = !in_double;
        } else if ch == '\'' && !in_double {
            if !in_single {
                quote_col = i as u32;
            }
            in_single = !in_single;
        }
    }
    if in_single || in_double {
        diagnostics.push(Diagnostic {
            range: Range {
                start: Position {
                    line: line_no,
                    character: quote_col,
                },
                end: Position {
                    line: line_no,
                    character: line.len() as u32,
                },
            },
            severity: Some(DiagnosticSeverity::Error as u32),
            code: Some("YAML004".to_string()),
            source: Some("yaml-lsp-rust".to_string()),
            message: "Unterminated quoted string in YAML.".to_string(),
        });
    }
}

fn scan_anchors_and_aliases(
    line: &str,
    line_no: u32,
    anchors: &mut Vec<YamlAnchor>,
    aliases: &mut Vec<YamlAlias>,
) {
    let code_part = strip_inline_comment(line);
    let bytes = code_part.as_bytes();
    let mut i = 0;
    let mut in_quote = false;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'"' || b == b'\'' {
            in_quote = !in_quote;
            i += 1;
            continue;
        }
        if !in_quote && (b == b'&' || b == b'*') {
            let start = i;
            i += 1;
            let name_start = i;
            while i < bytes.len()
                && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_' || bytes[i] == b'-')
            {
                i += 1;
            }
            if i > name_start {
                let name = code_part[name_start..i].to_string();
                let range = Range {
                    start: Position {
                        line: line_no,
                        character: start as u32,
                    },
                    end: Position {
                        line: line_no,
                        character: i as u32,
                    },
                };
                if b == b'&' {
                    anchors.push(YamlAnchor {
                        name,
                        range,
                        line: line_no,
                    });
                } else {
                    aliases.push(YamlAlias { name, range });
                }
            }
            continue;
        }
        i += 1;
    }
}

/// Deterministic YAML formatter: converts tabs to spaces and strips trailing whitespace.
pub fn format_yaml(source: &str, tab_size: usize) -> String {
    let spaces = " ".repeat(tab_size.max(2));
    let mut out = String::with_capacity(source.len());
    for line in source.lines() {
        let replaced = line.replace('\t', &spaces);
        out.push_str(replaced.trim_end());
        out.push('\n');
    }
    out
}
