//! SQL Language Engine (compat `sqls`).

use std::time::Instant;

use crate::engines::{word_at_position, EngineAnalysis, EngineSymbol, LanguageEngine};
use crate::lsp::protocol::{
    CompletionItem, Diagnostic, DiagnosticSeverity, Location, Position, Range, SymbolKind,
};

#[derive(Default)]
pub struct SqlEngine;

const SQL_KEYWORDS: &[(&str, &str)] = &[
    ("SELECT", "Query columns from one or more tables"),
    ("FROM", "Specify source table or view"),
    ("WHERE", "Filter rows matching a condition"),
    ("JOIN", "Combine rows from two tables"),
    ("LEFT JOIN", "Return all rows from left table plus matches"),
    ("GROUP BY", "Aggregate rows sharing column values"),
    ("ORDER BY", "Sort result set"),
    ("LIMIT", "Restrict number of returned rows"),
    ("INSERT INTO", "Insert new rows into a table"),
    ("UPDATE", "Modify existing rows (always pair with WHERE)"),
    ("DELETE FROM", "Delete rows (always pair with WHERE)"),
    ("CREATE TABLE", "Define a new relational table"),
    ("ALTER TABLE", "Modify an existing table schema"),
    ("INDEX", "Create lookup index for faster queries"),
    ("WITH", "Define a Common Table Expression (CTE)"),
];

impl LanguageEngine for SqlEngine {
    fn server_name(&self) -> &'static str {
        "sql-lsp-rust"
    }

    fn server_version(&self) -> &'static str {
        concat!(env!("CARGO_PKG_VERSION"), " (compat sqls)")
    }

    fn completion_triggers(&self) -> &'static [&'static str] {
        &[".", " "]
    }

    fn analyze(&self, text: &str) -> EngineAnalysis {
        let started = Instant::now();
        let mut symbols = Vec::new();
        let mut diagnostics = Vec::new();

        for (line_idx, line) in text.lines().enumerate() {
            let line_no = line_idx as u32;
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with("--") {
                continue;
            }
            let upper = trimmed.to_uppercase();

            // Index CREATE TABLE / CREATE VIEW / WITH <cte>
            for prefix in ["CREATE TABLE ", "CREATE VIEW ", "CREATE INDEX "] {
                if let Some(rest) = upper.strip_prefix(prefix) {
                    let orig_rest = &trimmed[prefix.len()..];
                    let name = orig_rest
                        .split(|c: char| c.is_whitespace() || c == '(' || c == ';')
                        .find(|s| !s.is_empty() && !s.eq_ignore_ascii_case("IF") && !s.eq_ignore_ascii_case("NOT") && !s.eq_ignore_ascii_case("EXISTS"))
                        .unwrap_or_default();
                    if !name.is_empty() && !rest.is_empty() {
                        let range = Range {
                            start: Position { line: line_no, character: 0 },
                            end: Position { line: line_no, character: line.len() as u32 },
                        };
                        symbols.push(EngineSymbol {
                            name: name.to_string(),
                            detail: prefix.trim().to_string(),
                            kind: SymbolKind::Class,
                            range,
                            selection_range: range,
                            documentation: Some(trimmed.to_string()),
                        });
                    }
                }
            }

            if upper.contains("SELECT *") {
                diagnostics.push(Diagnostic {
                    range: Range {
                        start: Position { line: line_no, character: 0 },
                        end: Position { line: line_no, character: line.len() as u32 },
                    },
                    severity: Some(DiagnosticSeverity::Hint as u32),
                    code: Some("SQL002".to_string()),
                    source: Some("sql-lsp-rust".to_string()),
                    message: "Avoid 'SELECT *'; list explicit columns for predictable performance.".to_string(),
                });
            }

            if (upper.starts_with("DELETE ") || upper.starts_with("UPDATE "))
                && !upper.contains("WHERE")
            {
                diagnostics.push(Diagnostic {
                    range: Range {
                        start: Position { line: line_no, character: 0 },
                        end: Position { line: line_no, character: line.len() as u32 },
                    },
                    severity: Some(DiagnosticSeverity::Warning as u32),
                    code: Some("SQL001".to_string()),
                    source: Some("sql-lsp-rust".to_string()),
                    message: "DELETE/UPDATE without WHERE clause will affect all rows in the table.".to_string(),
                });
            }

            // Unclosed single quote check
            if trimmed.chars().filter(|&c| c == '\'').count() % 2 != 0 {
                diagnostics.push(Diagnostic {
                    range: Range {
                        start: Position { line: line_no, character: 0 },
                        end: Position { line: line_no, character: line.len() as u32 },
                    },
                    severity: Some(DiagnosticSeverity::Error as u32),
                    code: Some("SQL003".to_string()),
                    source: Some("sql-lsp-rust".to_string()),
                    message: "Unterminated SQL string literal (').".to_string(),
                });
            }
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
        if let Some(sym) = analysis.symbols.iter().find(|s| s.name.eq_ignore_ascii_case(&word)) {
            return Some(format!("```sql\n{} {}\n```", sym.detail, sym.name));
        }
        let upper = word.to_uppercase();
        for &(kw, desc) in SQL_KEYWORDS {
            if kw == upper {
                return Some(format!("```sql\n{}\n```\n\n{}", kw, desc));
            }
        }
        None
    }

    fn definition(&self, uri: &str, text: &str, analysis: &EngineAnalysis, pos: Position) -> Option<Location> {
        let word = word_at_position(text, pos);
        let sym = analysis.symbols.iter().find(|s| s.name.eq_ignore_ascii_case(&word))?;
        Some(Location {
            uri: uri.to_string(),
            range: sym.selection_range,
        })
    }

    fn completions(&self, text: &str, analysis: &EngineAnalysis, pos: Position) -> Vec<CompletionItem> {
        let prefix = word_at_position(text, pos).to_uppercase();
        let mut items: Vec<CompletionItem> = analysis
            .symbols
            .iter()
            .filter(|s| prefix.is_empty() || s.name.to_uppercase().starts_with(&prefix))
            .map(|s| CompletionItem {
                label: s.name.clone(),
                kind: 7,
                detail: Some(s.detail.clone()),
                documentation: s.documentation.clone(),
                insert_text: Some(s.name.clone()),
            })
            .collect();
        for &(kw, desc) in SQL_KEYWORDS {
            if prefix.is_empty() || kw.starts_with(&prefix) {
                items.push(CompletionItem {
                    label: kw.to_string(),
                    kind: 14,
                    detail: Some(desc.to_string()),
                    documentation: None,
                    insert_text: Some(kw.to_string()),
                });
            }
        }
        items
    }

    fn format(&self, text: &str, _tab_size: usize) -> String {
        text.lines().map(str::trim_end).collect::<Vec<_>>().join("\n") + "\n"
    }
}
