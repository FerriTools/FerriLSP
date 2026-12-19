//! Bash / Shell Language Engine (compat `bash-language-server 5.8.1`).

use std::time::Instant;

use crate::engines::{word_at_position, EngineAnalysis, EngineSymbol, LanguageEngine};
use crate::lsp::protocol::{
    CompletionItem, Diagnostic, DiagnosticSeverity, Location, Position, Range, SymbolKind,
};

#[derive(Default)]
pub struct BashEngine;

const BASH_BUILTINS: &[(&str, &str)] = &[
    ("echo", "Print arguments to standard output"),
    ("export", "Export variable to child processes"),
    ("local", "Declare function-scoped variable"),
    ("set", "Set shell options (e.g. set -euo pipefail)"),
    ("printf", "Format and print data safely"),
    ("read", "Read a line from standard input"),
    ("source", "Execute commands from a file in current shell"),
    ("trap", "Catch signals and run cleanup handlers"),
    ("exit", "Exit shell with a status code"),
    ("return", "Return from a shell function"),
];

impl LanguageEngine for BashEngine {
    fn server_name(&self) -> &'static str {
        "bash-lsp-rust"
    }

    fn server_version(&self) -> &'static str {
        concat!(env!("CARGO_PKG_VERSION"), " (compat bash-language-server 5.8.1)")
    }

    fn completion_triggers(&self) -> &'static [&'static str] {
        &["$", "/", "-"]
    }

    fn analyze(&self, text: &str) -> EngineAnalysis {
        let started = Instant::now();
        let mut symbols = Vec::new();
        let mut diagnostics = Vec::new();
        let mut if_depth: i32 = 0;

        let lines: Vec<&str> = text.lines().collect();
        if let Some(first) = lines.first() {
            if !first.starts_with("#!") {
                diagnostics.push(Diagnostic {
                    range: Range {
                        start: Position { line: 0, character: 0 },
                        end: Position { line: 0, character: first.len() as u32 },
                    },
                    severity: Some(DiagnosticSeverity::Hint as u32),
                    code: Some("SC2148".to_string()),
                    source: Some("bash-lsp-rust".to_string()),
                    message: "Add a shebang (e.g. #!/usr/bin/env bash) so the target shell is explicit.".to_string(),
                });
            }
        }

        for (line_idx, line) in lines.iter().enumerate() {
            let line_no = line_idx as u32;
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }

            if trimmed.starts_with("if ") || trimmed == "if" {
                if_depth += 1;
            } else if trimmed == "fi" || trimmed.starts_with("fi ") || trimmed.starts_with("fi;") {
                if_depth -= 1;
            }

            // Function declaration: `name() {` or `function name`
            if let Some(paren) = trimmed.find("()") {
                let name = trimmed[..paren].trim().trim_start_matches("function ").trim();
                if !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '_') {
                    let range = Range {
                        start: Position { line: line_no, character: 0 },
                        end: Position { line: line_no, character: line.len() as u32 },
                    };
                    symbols.push(EngineSymbol {
                        name: name.to_string(),
                        detail: format!("function {}()", name),
                        kind: SymbolKind::Function,
                        range,
                        selection_range: range,
                        documentation: None,
                    });
                }
            } else if let Some(eq) = trimmed.find('=') {
                let lhs = trimmed[..eq].trim().trim_start_matches("export ").trim_start_matches("local ").trim();
                if !lhs.is_empty() && lhs.chars().all(|c| c.is_alphanumeric() || c == '_') {
                    let range = Range {
                        start: Position { line: line_no, character: 0 },
                        end: Position { line: line_no, character: line.len() as u32 },
                    };
                    symbols.push(EngineSymbol {
                        name: lhs.to_string(),
                        detail: format!("{}={}", lhs, &trimmed[eq + 1..]),
                        kind: SymbolKind::Variable,
                        range,
                        selection_range: range,
                        documentation: None,
                    });
                }
            }

            // SC2086: unquoted $var in `[ ... ]`
            if trimmed.contains("[ ") && trimmed.contains('$') && !trimmed.contains("\"$") {
                diagnostics.push(Diagnostic {
                    range: Range {
                        start: Position { line: line_no, character: 0 },
                        end: Position { line: line_no, character: line.len() as u32 },
                    },
                    severity: Some(DiagnosticSeverity::Warning as u32),
                    code: Some("SC2086".to_string()),
                    source: Some("bash-lsp-rust".to_string()),
                    message: "Double-quote variable expansions (\"$var\") to prevent word splitting and globbing.".to_string(),
                });
            }

            // SC2164: cd without || exit
            if trimmed.starts_with("cd ") && !trimmed.contains("||") {
                diagnostics.push(Diagnostic {
                    range: Range {
                        start: Position { line: line_no, character: 0 },
                        end: Position { line: line_no, character: line.len() as u32 },
                    },
                    severity: Some(DiagnosticSeverity::Warning as u32),
                    code: Some("SC2164".to_string()),
                    source: Some("bash-lsp-rust".to_string()),
                    message: "Use 'cd ... || exit' in case cd fails.".to_string(),
                });
            }
        }

        if if_depth > 0 {
            let last = lines.len().saturating_sub(1) as u32;
            diagnostics.push(Diagnostic {
                range: Range {
                    start: Position { line: last, character: 0 },
                    end: Position { line: last, character: 1 },
                },
                severity: Some(DiagnosticSeverity::Error as u32),
                code: Some("SC1046".to_string()),
                source: Some("bash-lsp-rust".to_string()),
                message: "Couldn't find 'fi' for open 'if' statement.".to_string(),
            });
        }

        EngineAnalysis {
            symbols,
            diagnostics,
            folding_ranges: Vec::new(),
            quick_fixes: Vec::new(),
            parse_time_us: started.elapsed().as_micros() as u64,
        }
    }

    fn hover(&self, text: &str, analysis: &EngineAnalysis, pos: Position) -> Option<String> {
        let word = word_at_position(text, pos);
        let clean = word.trim_start_matches('$');
        if let Some(sym) = analysis.symbols.iter().find(|s| s.name == clean) {
            return Some(format!("```bash\n{}\n```", sym.detail));
        }
        for &(b, desc) in BASH_BUILTINS {
            if b == clean {
                return Some(format!("```bash\n{}\n```\n\n{}", b, desc));
            }
        }
        None
    }

    fn definition(&self, uri: &str, text: &str, analysis: &EngineAnalysis, pos: Position) -> Option<Location> {
        let word = word_at_position(text, pos);
        let clean = word.trim_start_matches('$');
        let sym = analysis.symbols.iter().find(|s| s.name == clean)?;
        Some(Location {
            uri: uri.to_string(),
            range: sym.selection_range,
        })
    }

    fn completions(&self, text: &str, analysis: &EngineAnalysis, pos: Position) -> Vec<CompletionItem> {
        let prefix = word_at_position(text, pos).trim_start_matches('$').to_string();
        let mut items: Vec<CompletionItem> = analysis
            .symbols
            .iter()
            .filter(|s| prefix.is_empty() || s.name.starts_with(&prefix))
            .map(|s| CompletionItem {
                label: s.name.clone(),
                kind: s.kind.completion_kind(),
                detail: Some(s.detail.clone()),
                documentation: None,
                insert_text: Some(s.name.clone()),
            })
            .collect();
        for &(b, desc) in BASH_BUILTINS {
            if prefix.is_empty() || b.starts_with(&prefix) {
                items.push(CompletionItem {
                    label: b.to_string(),
                    kind: 3,
                    detail: Some(desc.to_string()),
                    documentation: None,
                    insert_text: Some(b.to_string()),
                });
            }
        }
        items
    }

    fn format(&self, text: &str, _tab_size: usize) -> String {
        text.lines().map(str::trim_end).collect::<Vec<_>>().join("\n") + "\n"
    }
}
