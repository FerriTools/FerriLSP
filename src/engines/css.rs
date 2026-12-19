//! CSS Language Engine (compat `vscode-css-language-server 4.10.0`).

use std::collections::HashMap;
use std::time::Instant;

use crate::engines::{word_at_position, EngineAnalysis, EngineSymbol, LanguageEngine};
use crate::lsp::protocol::{
    CompletionItem, Diagnostic, DiagnosticSeverity, FoldingRange, Location, Position, Range,
    SymbolKind,
};

#[derive(Default)]
pub struct CssEngine;

const CSS_PROPERTIES: &[(&str, &str)] = &[
    ("display", "Sets outer and inner display type (flex, grid, block, none)"),
    ("flex-direction", "Sets main axis direction of flex container"),
    ("align-items", "Aligns flex/grid items along cross axis"),
    ("justify-content", "Aligns items along main axis"),
    ("gap", "Sets gutters between rows and columns"),
    ("padding", "Sets inner spacing around content"),
    ("margin", "Sets outer spacing around element"),
    ("color", "Sets foreground text color"),
    ("background-color", "Sets background color"),
    ("border-radius", "Rounds corners of an element's outer border"),
    ("font-size", "Sets the size of the font"),
    ("font-weight", "Sets weight/boldness of the font"),
    ("transition", "Animates property changes smoothly"),
];

impl LanguageEngine for CssEngine {
    fn server_name(&self) -> &'static str {
        "css-lsp-rust"
    }

    fn server_version(&self) -> &'static str {
        concat!(env!("CARGO_PKG_VERSION"), " (compat vscode-css-language-server 4.10.0)")
    }

    fn completion_triggers(&self) -> &'static [&'static str] {
        &[":", "-", "."]
    }

    fn analyze(&self, text: &str) -> EngineAnalysis {
        let started = Instant::now();
        let mut symbols = Vec::new();
        let mut diagnostics = Vec::new();
        let mut folding_ranges = Vec::new();
        let mut defined_vars: HashMap<String, Range> = HashMap::new();
        let mut used_vars: Vec<(String, Range)> = Vec::new();
        let mut brace_stack: Vec<u32> = Vec::new();

        for (line_idx, line) in text.lines().enumerate() {
            let line_no = line_idx as u32;
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with("/*") || trimmed.starts_with('*') {
                continue;
            }

            if trimmed.contains('{') {
                brace_stack.push(line_no);
                let sel = trimmed.split('{').next().unwrap_or_default().trim();
                if !sel.is_empty() {
                    let range = Range {
                        start: Position { line: line_no, character: 0 },
                        end: Position { line: line_no, character: line.len() as u32 },
                    };
                    symbols.push(EngineSymbol {
                        name: sel.to_string(),
                        detail: "CSS rule".to_string(),
                        kind: SymbolKind::Class,
                        range,
                        selection_range: range,
                        documentation: None,
                    });
                }
            }
            if trimmed.contains('}') {
                if let Some(open_line) = brace_stack.pop() {
                    if line_no > open_line {
                        folding_ranges.push(FoldingRange {
                            start_line: open_line,
                            end_line: line_no,
                            kind: Some("region".to_string()),
                        });
                    }
                } else {
                    diagnostics.push(Diagnostic {
                        range: Range {
                            start: Position { line: line_no, character: 0 },
                            end: Position { line: line_no, character: line.len() as u32 },
                        },
                        severity: Some(DiagnosticSeverity::Error as u32),
                        code: Some("CSS001".to_string()),
                        source: Some("css-lsp-rust".to_string()),
                        message: "Unexpected closing '}'.".to_string(),
                    });
                }
            }

            // Custom property declaration `--foo: ...;`
            if trimmed.starts_with("--") {
                if let Some(colon) = trimmed.find(':') {
                    let var_name = trimmed[..colon].trim().to_string();
                    let range = Range {
                        start: Position { line: line_no, character: 0 },
                        end: Position { line: line_no, character: line.len() as u32 },
                    };
                    defined_vars.insert(var_name.clone(), range);
                    symbols.push(EngineSymbol {
                        name: var_name,
                        detail: trimmed[colon + 1..].trim().trim_end_matches(';').to_string(),
                        kind: SymbolKind::Variable,
                        range,
                        selection_range: range,
                        documentation: None,
                    });
                }
            }

            // Track `var(--foo)` usages
            if let Some(vpos) = line.find("var(--") {
                let rest = &line[vpos + 4..];
                let end = rest.find([')', ',']).unwrap_or(rest.len());
                let var_name = rest[..end].trim().to_string();
                let range = Range {
                    start: Position { line: line_no, character: (vpos + 4) as u32 },
                    end: Position { line: line_no, character: (vpos + 4 + end) as u32 },
                };
                used_vars.push((var_name, range));
            }

            if trimmed.contains("!important") {
                diagnostics.push(Diagnostic {
                    range: Range {
                        start: Position { line: line_no, character: 0 },
                        end: Position { line: line_no, character: line.len() as u32 },
                    },
                    severity: Some(DiagnosticSeverity::Hint as u32),
                    code: Some("CSS003".to_string()),
                    source: Some("css-lsp-rust".to_string()),
                    message: "Avoid '!important'; prefer higher selector specificity or cascade layers.".to_string(),
                });
            }
        }

        for open_line in brace_stack {
            diagnostics.push(Diagnostic {
                range: Range {
                    start: Position { line: open_line, character: 0 },
                    end: Position { line: open_line, character: 1 },
                },
                severity: Some(DiagnosticSeverity::Error as u32),
                code: Some("CSS001".to_string()),
                source: Some("css-lsp-rust".to_string()),
                message: "Unclosed CSS block '{'.".to_string(),
            });
        }

        for (var_name, range) in used_vars {
            if !defined_vars.contains_key(&var_name) {
                diagnostics.push(Diagnostic {
                    range,
                    severity: Some(DiagnosticSeverity::Warning as u32),
                    code: Some("CSS002".to_string()),
                    source: Some("css-lsp-rust".to_string()),
                    message: format!("Custom property '{}' is not defined in this stylesheet.", var_name),
                });
            }
        }

        EngineAnalysis {
            symbols,
            diagnostics,
            folding_ranges,
            quick_fixes: Vec::new(),
            parse_time_us: started.elapsed().as_micros() as u64,
        }
    }

    fn hover(&self, text: &str, analysis: &EngineAnalysis, pos: Position) -> Option<String> {
        let word = word_at_position(text, pos);
        if let Some(sym) = analysis.symbols.iter().find(|s| s.name == word) {
            return Some(format!("```css\n{}: {};\n```", sym.name, sym.detail));
        }
        for &(prop, desc) in CSS_PROPERTIES {
            if prop == word {
                return Some(format!("```css\n{}\n```\n\n{}", prop, desc));
            }
        }
        None
    }

    fn definition(&self, uri: &str, text: &str, analysis: &EngineAnalysis, pos: Position) -> Option<Location> {
        let word = word_at_position(text, pos);
        let sym = analysis.symbols.iter().find(|s| s.name == word)?;
        Some(Location {
            uri: uri.to_string(),
            range: sym.selection_range,
        })
    }

    fn completions(&self, text: &str, analysis: &EngineAnalysis, pos: Position) -> Vec<CompletionItem> {
        let prefix = word_at_position(text, pos).to_lowercase();
        let mut items: Vec<CompletionItem> = CSS_PROPERTIES
            .iter()
            .filter(|(p, _)| prefix.is_empty() || p.starts_with(&prefix))
            .map(|&(p, desc)| CompletionItem {
                label: p.to_string(),
                kind: 10,
                detail: Some(desc.to_string()),
                documentation: None,
                insert_text: Some(format!("{}: ", p)),
            })
            .collect();
        for sym in &analysis.symbols {
            if sym.name.starts_with("--") && (prefix.is_empty() || sym.name.starts_with(&prefix)) {
                items.push(CompletionItem {
                    label: sym.name.clone(),
                    kind: 6,
                    detail: Some(sym.detail.clone()),
                    documentation: None,
                    insert_text: Some(format!("var({})", sym.name)),
                });
            }
        }
        items
    }

    fn format(&self, text: &str, tab_size: usize) -> String {
        crate::analyzer::parser::format_typescript(text, tab_size)
    }
}
