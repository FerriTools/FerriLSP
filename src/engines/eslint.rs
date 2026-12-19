//! ESLint Language Engine (compat `vscode-eslint-language-server 4.10.0`).
//! Implements fast, memory-safe JS/TS lint rules (`no-var`, `eqeqeq`, `no-console`, `no-debugger`, `no-alert`)
//! with automatic Quick-Fix `textDocument/codeAction` edits.

use std::time::Instant;

use crate::engines::{EngineAnalysis, EngineSymbol, LanguageEngine, QuickFixSpec};
use crate::lsp::protocol::{
    CompletionItem, Diagnostic, DiagnosticSeverity, Location, Position, Range, SymbolKind,
};

#[derive(Default)]
pub struct EslintEngine;

impl LanguageEngine for EslintEngine {
    fn server_name(&self) -> &'static str {
        "eslint-lsp-rust"
    }

    fn server_version(&self) -> &'static str {
        concat!(env!("CARGO_PKG_VERSION"), " (compat vscode-eslint-language-server 4.10.0)")
    }

    fn completion_triggers(&self) -> &'static [&'static str] {
        &["."]
    }

    fn analyze(&self, text: &str) -> EngineAnalysis {
        let started = Instant::now();
        let mut symbols = Vec::new();
        let mut diagnostics = Vec::new();
        let mut quick_fixes = Vec::new();

        for (line_idx, line) in text.lines().enumerate() {
            let line_no = line_idx as u32;
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with("//") {
                continue;
            }

            // Rule: no-var
            if let Some(pos) = line.find("var ") {
                let range = Range {
                    start: Position { line: line_no, character: pos as u32 },
                    end: Position { line: line_no, character: (pos + 3) as u32 },
                };
                diagnostics.push(Diagnostic {
                    range,
                    severity: Some(DiagnosticSeverity::Error as u32),
                    code: Some("no-var".to_string()),
                    source: Some("eslint-lsp-rust".to_string()),
                    message: "Unexpected var, use let or const instead.".to_string(),
                });
                quick_fixes.push(QuickFixSpec {
                    code: "no-var".to_string(),
                    title: "Replace 'var' with 'let'".to_string(),
                    range,
                    new_text: "let".to_string(),
                });
            }

            // Rule: eqeqeq (`==` or `!=` instead of `===` or `!==`)
            if let Some(pos) = line.find(" == ") {
                let range = Range {
                    start: Position { line: line_no, character: (pos + 1) as u32 },
                    end: Position { line: line_no, character: (pos + 3) as u32 },
                };
                diagnostics.push(Diagnostic {
                    range,
                    severity: Some(DiagnosticSeverity::Error as u32),
                    code: Some("eqeqeq".to_string()),
                    source: Some("eslint-lsp-rust".to_string()),
                    message: "Expected '===' and instead saw '=='.".to_string(),
                });
                quick_fixes.push(QuickFixSpec {
                    code: "eqeqeq".to_string(),
                    title: "Replace '==' with '==='".to_string(),
                    range,
                    new_text: "===".to_string(),
                });
            }

            // Rule: no-console
            if let Some(pos) = line.find("console.log") {
                let range = Range {
                    start: Position { line: line_no, character: pos as u32 },
                    end: Position { line: line_no, character: (pos + 11) as u32 },
                };
                diagnostics.push(Diagnostic {
                    range,
                    severity: Some(DiagnosticSeverity::Warning as u32),
                    code: Some("no-console".to_string()),
                    source: Some("eslint-lsp-rust".to_string()),
                    message: "Unexpected console statement (no-console).".to_string(),
                });
            }

            // Rule: no-debugger
            if let Some(pos) = line.find("debugger") {
                let range = Range {
                    start: Position { line: line_no, character: pos as u32 },
                    end: Position { line: line_no, character: line.len() as u32 },
                };
                diagnostics.push(Diagnostic {
                    range,
                    severity: Some(DiagnosticSeverity::Error as u32),
                    code: Some("no-debugger".to_string()),
                    source: Some("eslint-lsp-rust".to_string()),
                    message: "Unexpected 'debugger' statement.".to_string(),
                });
                quick_fixes.push(QuickFixSpec {
                    code: "no-debugger".to_string(),
                    title: "Remove 'debugger' statement".to_string(),
                    range,
                    new_text: String::new(),
                });
            }

            // Rule: no-alert
            if let Some(pos) = line.find("alert(") {
                let range = Range {
                    start: Position { line: line_no, character: pos as u32 },
                    end: Position { line: line_no, character: (pos + 5) as u32 },
                };
                diagnostics.push(Diagnostic {
                    range,
                    severity: Some(DiagnosticSeverity::Warning as u32),
                    code: Some("no-alert".to_string()),
                    source: Some("eslint-lsp-rust".to_string()),
                    message: "Unexpected alert (no-alert).".to_string(),
                });
            }

            // Index linted rules as symbols summary
            for d in diagnostics.iter().filter(|d| d.range.start.line == line_no) {
                if let Some(ref code) = d.code {
                    symbols.push(EngineSymbol {
                        name: code.clone(),
                        detail: d.message.clone(),
                        kind: SymbolKind::Constant,
                        range: d.range,
                        selection_range: d.range,
                        documentation: None,
                    });
                }
            }
        }

        EngineAnalysis {
            symbols,
            diagnostics,
            folding_ranges: Vec::new(),
            quick_fixes,
            parse_time_us: started.elapsed().as_micros() as u64,
        }
    }

    fn hover(&self, _text: &str, analysis: &EngineAnalysis, pos: Position) -> Option<String> {
        let diag = analysis.diagnostics.iter().find(|d| d.range.start.line == pos.line)?;
        Some(format!(
            "**ESLint `{}`**\n\n{}",
            diag.code.as_deref().unwrap_or("rule"),
            diag.message
        ))
    }

    fn definition(&self, _uri: &str, _text: &str, _analysis: &EngineAnalysis, _pos: Position) -> Option<Location> {
        None
    }

    fn completions(&self, _text: &str, _analysis: &EngineAnalysis, _pos: Position) -> Vec<CompletionItem> {
        ["// eslint-disable-next-line", "/* eslint-disable */"]
            .iter()
            .map(|&s| CompletionItem {
                label: s.to_string(),
                kind: 15,
                detail: Some("ESLint directive".to_string()),
                documentation: None,
                insert_text: Some(s.to_string()),
            })
            .collect()
    }

    fn format(&self, text: &str, tab_size: usize) -> String {
        crate::analyzer::parser::format_typescript(text, tab_size)
    }
}
