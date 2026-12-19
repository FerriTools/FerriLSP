//! JSON Language Engine (compat `vscode-json-language-server 4.10.0`).

use std::collections::HashSet;
use std::time::Instant;

use serde_json::Value;

use crate::engines::{EngineAnalysis, EngineSymbol, LanguageEngine, QuickFixSpec};
use crate::lsp::protocol::{
    CompletionItem, Diagnostic, DiagnosticSeverity, FoldingRange, Location, Position, Range,
    SymbolKind,
};

#[derive(Default)]
pub struct JsonEngine;

impl LanguageEngine for JsonEngine {
    fn server_name(&self) -> &'static str {
        "json-lsp-rust"
    }

    fn server_version(&self) -> &'static str {
        concat!(env!("CARGO_PKG_VERSION"), " (compat vscode-json-language-server 4.10.0)")
    }

    fn completion_triggers(&self) -> &'static [&'static str] {
        &["\"", ":", ","]
    }

    fn analyze(&self, text: &str) -> EngineAnalysis {
        let started = Instant::now();
        let mut symbols = Vec::new();
        let mut diagnostics = Vec::new();
        let mut folding_ranges = Vec::new();
        let mut quick_fixes = Vec::new();
        let mut brace_stack: Vec<(u32, HashSet<String>)> = Vec::new();

        let lines: Vec<&str> = text.lines().collect();
        for (line_idx, line) in lines.iter().enumerate() {
            let line_no = line_idx as u32;
            let trimmed = line.trim();

            if trimmed.contains('{') {
                brace_stack.push((line_no, HashSet::new()));
            }

            // Detect trailing comma before `}` or `]` on next non-empty line
            if trimmed.ends_with(',') {
                if let Some(next_non_empty) = lines[line_idx + 1..]
                    .iter()
                    .map(|l| l.trim())
                    .find(|l| !l.is_empty())
                {
                    if next_non_empty.starts_with('}') || next_non_empty.starts_with(']') {
                        if let Some(comma_col) = line.rfind(',') {
                            let range = Range {
                                start: Position { line: line_no, character: comma_col as u32 },
                                end: Position { line: line_no, character: (comma_col + 1) as u32 },
                            };
                            diagnostics.push(Diagnostic {
                                range,
                                severity: Some(DiagnosticSeverity::Error as u32),
                                code: Some("JSON001".to_string()),
                                source: Some("json-lsp-rust".to_string()),
                                message: "Trailing comma is not allowed in standard JSON.".to_string(),
                            });
                            quick_fixes.push(QuickFixSpec {
                                code: "JSON001".to_string(),
                                title: "Remove trailing comma".to_string(),
                                range,
                                new_text: String::new(),
                            });
                        }
                    }
                }
            }

            // Extract `"key": value` entries and check duplicate keys in current object
            if let Some(rest) = trimmed.strip_prefix('"') {
                if let Some(end_quote) = rest.find('"') {
                    let key = &rest[..end_quote];
                    let after_key = rest[end_quote + 1..].trim_start();
                    if let Some(val_part) = after_key.strip_prefix(':') {
                        let range = Range {
                            start: Position { line: line_no, character: 0 },
                            end: Position { line: line_no, character: line.len() as u32 },
                        };
                        if let Some((_, seen)) = brace_stack.last_mut() {
                            if !seen.insert(key.to_string()) {
                                diagnostics.push(Diagnostic {
                                    range,
                                    severity: Some(DiagnosticSeverity::Warning as u32),
                                    code: Some("JSON003".to_string()),
                                    source: Some("json-lsp-rust".to_string()),
                                    message: format!("Duplicate JSON key '{}'.", key),
                                });
                            }
                        }
                        symbols.push(EngineSymbol {
                            name: key.to_string(),
                            detail: val_part.trim().trim_end_matches(',').to_string(),
                            kind: SymbolKind::Property,
                            range,
                            selection_range: range,
                            documentation: None,
                        });
                    }
                }
            }

            if trimmed.contains('}') {
                if let Some((open_line, _)) = brace_stack.pop() {
                    if line_no > open_line {
                        folding_ranges.push(FoldingRange {
                            start_line: open_line,
                            end_line: line_no,
                            kind: Some("region".to_string()),
                        });
                    }
                }
            }
        }

        // Strict JSON syntax validation via serde_json
        if let Err(err) = serde_json::from_str::<Value>(text) {
            let err_line = err.line().saturating_sub(1) as u32;
            let err_col = err.column().saturating_sub(1) as u32;
            // Avoid duplicating if we already flagged JSON001 on same line
            if !diagnostics.iter().any(|d| d.range.start.line == err_line) {
                diagnostics.push(Diagnostic {
                    range: Range {
                        start: Position { line: err_line, character: err_col },
                        end: Position { line: err_line, character: err_col + 1 },
                    },
                    severity: Some(DiagnosticSeverity::Error as u32),
                    code: Some("JSON004".to_string()),
                    source: Some("json-lsp-rust".to_string()),
                    message: format!("JSON syntax error: {}", err),
                });
            }
        }

        EngineAnalysis {
            symbols,
            diagnostics,
            folding_ranges,
            quick_fixes,
            parse_time_us: started.elapsed().as_micros() as u64,
        }
    }

    fn hover(&self, _text: &str, analysis: &EngineAnalysis, pos: Position) -> Option<String> {
        let sym = analysis.symbols.iter().find(|s| s.selection_range.start.line == pos.line)?;
        Some(format!("```json\n\"{}\": {}\n```", sym.name, sym.detail))
    }

    fn definition(&self, _uri: &str, _text: &str, _analysis: &EngineAnalysis, _pos: Position) -> Option<Location> {
        None
    }

    fn completions(&self, _text: &str, _analysis: &EngineAnalysis, _pos: Position) -> Vec<CompletionItem> {
        ["true", "false", "null"]
            .iter()
            .map(|&v| CompletionItem {
                label: v.to_string(),
                kind: 14,
                detail: Some("JSON literal".to_string()),
                documentation: None,
                insert_text: Some(v.to_string()),
            })
            .collect()
    }

    fn format(&self, text: &str, _tab_size: usize) -> String {
        if let Ok(val) = serde_json::from_str::<Value>(text) {
            if let Ok(pretty) = serde_json::to_string_pretty(&val) {
                return pretty + "\n";
            }
        }
        text.to_string()
    }
}
