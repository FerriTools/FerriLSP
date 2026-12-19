//! XML Language Engine (compat Eclipse `lemminx`).

use std::collections::HashSet;
use std::time::Instant;

use crate::engines::{word_at_position, EngineAnalysis, EngineSymbol, LanguageEngine};
use crate::lsp::protocol::{
    CompletionItem, Diagnostic, DiagnosticSeverity, FoldingRange, Location, Position, Range,
    SymbolKind,
};

#[derive(Default)]
pub struct XmlEngine;

impl LanguageEngine for XmlEngine {
    fn server_name(&self) -> &'static str {
        "xml-lsp-rust"
    }

    fn server_version(&self) -> &'static str {
        concat!(env!("CARGO_PKG_VERSION"), " (compat Eclipse lemminx)")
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
        let mut root_count: usize = 0;

        for (line_idx, line) in text.lines().enumerate() {
            let line_no = line_idx as u32;
            let bytes = line.as_bytes();
            let mut i = 0;
            while i < bytes.len() {
                if bytes[i] == b'<' {
                    if line[i..].starts_with("<!--") {
                        if let Some(end_c) = line[i..].find("-->") {
                            i += end_c + 3;
                            continue;
                        }
                        break;
                    }
                    if line[i..].starts_with("<?") || line[i..].starts_with("<!") {
                        let end = line[i..].find('>').map(|e| i + e + 1).unwrap_or(bytes.len());
                        i = end;
                        continue;
                    }
                    let Some(close_rel) = line[i..].find('>') else {
                        break;
                    };
                    let inner = &line[i + 1..i + close_rel];
                    let is_closing = inner.starts_with('/');
                    let is_self_closing = inner.ends_with('/');
                    let clean = inner.trim_start_matches('/').trim_end_matches('/').trim();
                    let tag_name = clean.split_whitespace().next().unwrap_or_default().to_string();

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
                                        code: Some("XML001".to_string()),
                                        source: Some("xml-lsp-rust".to_string()),
                                        message: format!(
                                            "Mismatched XML closing tag '</{}>'; expected '</{}>'.",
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
                                    code: Some("XML001".to_string()),
                                    source: Some("xml-lsp-rust".to_string()),
                                    message: format!("Unexpected closing XML tag '</{}>'.", tag_name),
                                });
                            }
                        } else {
                            if open_stack.is_empty() {
                                root_count += 1;
                                if root_count > 1 {
                                    diagnostics.push(Diagnostic {
                                        range,
                                        severity: Some(DiagnosticSeverity::Error as u32),
                                        code: Some("XML003".to_string()),
                                        source: Some("xml-lsp-rust".to_string()),
                                        message: "XML document must contain only one root element.".to_string(),
                                    });
                                }
                            }

                            // Check duplicate attributes on same element
                            let mut seen_attrs = HashSet::new();
                            for part in clean.split_whitespace().skip(1) {
                                if let Some((attr_name, _)) = part.split_once('=') {
                                    if !seen_attrs.insert(attr_name) {
                                        diagnostics.push(Diagnostic {
                                            range,
                                            severity: Some(DiagnosticSeverity::Error as u32),
                                            code: Some("XML005".to_string()),
                                            source: Some("xml-lsp-rust".to_string()),
                                            message: format!("Duplicate XML attribute '{}' on <{}>.", attr_name, tag_name),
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

                            if !is_self_closing {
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
                code: Some("XML002".to_string()),
                source: Some("xml-lsp-rust".to_string()),
                message: format!("Unclosed XML element '<{}>'.", unclosed),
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

    fn hover(&self, _text: &str, analysis: &EngineAnalysis, pos: Position) -> Option<String> {
        let sym = analysis.symbols.iter().find(|s| s.selection_range.start.line == pos.line)?;
        Some(format!("```xml\n<{}>\n```", sym.detail))
    }

    fn definition(&self, _uri: &str, _text: &str, _analysis: &EngineAnalysis, _pos: Position) -> Option<Location> {
        None
    }

    fn completions(&self, text: &str, analysis: &EngineAnalysis, pos: Position) -> Vec<CompletionItem> {
        let prefix = word_at_position(text, pos);
        let mut seen = HashSet::new();
        analysis
            .symbols
            .iter()
            .filter_map(|s| {
                let name = s.name.trim_matches(['<', '>']);
                if seen.insert(name) && (prefix.is_empty() || name.starts_with(&prefix)) {
                    Some(CompletionItem {
                        label: name.to_string(),
                        kind: 10,
                        detail: Some("XML element".to_string()),
                        documentation: None,
                        insert_text: Some(format!("<{}></{}>", name, name)),
                    })
                } else {
                    None
                }
            })
            .collect()
    }

    fn format(&self, text: &str, _tab_size: usize) -> String {
        text.lines().map(str::trim_end).collect::<Vec<_>>().join("\n") + "\n"
    }
}
