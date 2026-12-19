//! HTML Language Engine (compat `vscode-html-language-server 4.10.0`).

use std::collections::HashSet;
use std::time::Instant;

use crate::engines::{word_at_position, EngineAnalysis, EngineSymbol, LanguageEngine};
use crate::lsp::protocol::{
    CompletionItem, Diagnostic, DiagnosticSeverity, FoldingRange, Location, Position, Range,
    SymbolKind,
};

#[derive(Default)]
pub struct HtmlEngine;

const VOID_TAGS: &[&str] = &[
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "param", "source",
    "track", "wbr",
];

const HTML_TAGS: &[(&str, &str)] = &[
    ("html", "Root HTML document element"),
    ("head", "Document metadata container"),
    ("body", "Visible page content"),
    ("main", "Dominant content of the document"),
    ("header", "Introductory or navigational header"),
    ("nav", "Navigation links section"),
    ("section", "Thematic grouping of content"),
    ("article", "Self-contained composition"),
    ("div", "Generic flow container"),
    ("span", "Generic inline container"),
    ("button", "Interactive clickable button"),
    ("a", "Hyperlink anchor"),
    ("img", "Embedded image (always include alt attribute)"),
    ("input", "Interactive form control"),
    ("form", "Document section with interactive controls"),
];

impl LanguageEngine for HtmlEngine {
    fn server_name(&self) -> &'static str {
        "html-lsp-rust"
    }

    fn server_version(&self) -> &'static str {
        concat!(env!("CARGO_PKG_VERSION"), " (compat vscode-html-language-server 4.10.0)")
    }

    fn completion_triggers(&self) -> &'static [&'static str] {
        &["<", "/", " ", "="]
    }

    fn analyze(&self, text: &str) -> EngineAnalysis {
        let started = Instant::now();
        let mut symbols = Vec::new();
        let mut diagnostics = Vec::new();
        let mut folding_ranges = Vec::new();
        let mut open_stack: Vec<(String, u32, Range)> = Vec::new();
        let mut seen_ids: HashSet<String> = HashSet::new();

        for (line_idx, line) in text.lines().enumerate() {
            let line_no = line_idx as u32;
            let bytes = line.as_bytes();
            let mut i = 0;
            while i < bytes.len() {
                if bytes[i] == b'<' {
                    if line[i..].starts_with("<!--") || line[i..].starts_with("<!") {
                        break;
                    }
                    let Some(close_rel) = line[i..].find('>') else {
                        break;
                    };
                    let tag_content = &line[i + 1..i + close_rel];
                    let is_closing = tag_content.starts_with('/');
                    let is_self_closing = tag_content.ends_with('/');
                    let clean = tag_content.trim_start_matches('/').trim_end_matches('/').trim();
                    let tag_name = clean
                        .split_whitespace()
                        .next()
                        .unwrap_or_default()
                        .to_lowercase();

                    let range = Range {
                        start: Position { line: line_no, character: i as u32 },
                        end: Position { line: line_no, character: (i + close_rel + 1) as u32 },
                    };

                    if !tag_name.is_empty() {
                        if is_closing {
                            if let Some((open_name, open_line, _)) = open_stack.pop() {
                                if open_name != tag_name {
                                    diagnostics.push(Diagnostic {
                                        range,
                                        severity: Some(DiagnosticSeverity::Error as u32),
                                        code: Some("HTML001".to_string()),
                                        source: Some("html-lsp-rust".to_string()),
                                        message: format!(
                                            "Mismatched closing tag '</{}>'; expected '</{}>'.",
                                            tag_name, open_name
                                        ),
                                    });
                                } else if line_no > open_line {
                                    folding_ranges.push(FoldingRange {
                                        start_line: open_line,
                                        end_line: line_no,
                                        kind: Some("region".to_string()),
                                    });
                                }
                            } else {
                                diagnostics.push(Diagnostic {
                                    range,
                                    severity: Some(DiagnosticSeverity::Error as u32),
                                    code: Some("HTML001".to_string()),
                                    source: Some("html-lsp-rust".to_string()),
                                    message: format!("Unexpected closing tag '</{}>'.", tag_name),
                                });
                            }
                        } else {
                            // Check missing alt on <img>
                            if tag_name == "img" && !clean.contains("alt=") {
                                diagnostics.push(Diagnostic {
                                    range,
                                    severity: Some(DiagnosticSeverity::Warning as u32),
                                    code: Some("HTML003".to_string()),
                                    source: Some("html-lsp-rust".to_string()),
                                    message: "<img> element is missing an 'alt' attribute for accessibility.".to_string(),
                                });
                            }
                            // Check duplicate id="..."
                            if let Some(id_pos) = clean.find("id=\"") {
                                let after = &clean[id_pos + 4..];
                                if let Some(end_q) = after.find('"') {
                                    let id_val = &after[..end_q];
                                    if !id_val.is_empty() && !seen_ids.insert(id_val.to_string()) {
                                        diagnostics.push(Diagnostic {
                                            range,
                                            severity: Some(DiagnosticSeverity::Error as u32),
                                            code: Some("HTML004".to_string()),
                                            source: Some("html-lsp-rust".to_string()),
                                            message: format!("Duplicate HTML id '{}'.", id_val),
                                        });
                                    }
                                }
                            }

                            symbols.push(EngineSymbol {
                                name: format!("<{}>", tag_name),
                                detail: clean.to_string(),
                                kind: SymbolKind::Property,
                                range,
                                selection_range: range,
                                documentation: None,
                            });

                            if !is_self_closing && !VOID_TAGS.contains(&tag_name.as_str()) {
                                open_stack.push((tag_name, line_no, range));
                            }
                        }
                    }
                    i += close_rel + 1;
                    continue;
                }
                i += 1;
            }
        }

        for (unclosed, _, range) in open_stack {
            diagnostics.push(Diagnostic {
                range,
                severity: Some(DiagnosticSeverity::Error as u32),
                code: Some("HTML002".to_string()),
                source: Some("html-lsp-rust".to_string()),
                message: format!("Unclosed HTML tag '<{}>'.", unclosed),
            });
        }

        EngineAnalysis {
            symbols,
            diagnostics,
            folding_ranges,
            quick_fixes: Vec::new(),
            parse_time_us: started.elapsed().as_micros() as u64,
        }
    }

    fn hover(&self, text: &str, _analysis: &EngineAnalysis, pos: Position) -> Option<String> {
        let word = word_at_position(text, pos).to_lowercase();
        for &(tag, desc) in HTML_TAGS {
            if tag == word {
                return Some(format!("```html\n<{}>\n```\n\n{}", tag, desc));
            }
        }
        None
    }

    fn definition(&self, _uri: &str, _text: &str, _analysis: &EngineAnalysis, _pos: Position) -> Option<Location> {
        None
    }

    fn completions(&self, text: &str, _analysis: &EngineAnalysis, pos: Position) -> Vec<CompletionItem> {
        let prefix = word_at_position(text, pos).to_lowercase();
        HTML_TAGS
            .iter()
            .filter(|(t, _)| prefix.is_empty() || t.starts_with(&prefix))
            .map(|&(t, desc)| CompletionItem {
                label: t.to_string(),
                kind: 10,
                detail: Some(desc.to_string()),
                documentation: None,
                insert_text: Some(format!("<{}></{}>", t, t)),
            })
            .collect()
    }

    fn format(&self, text: &str, _tab_size: usize) -> String {
        text.lines().map(str::trim_end).collect::<Vec<_>>().join("\n") + "\n"
    }
}
