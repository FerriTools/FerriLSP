//! Markdown Language Engine (compat `marksman`).

use std::collections::HashMap;
use std::time::Instant;

use crate::engines::{word_at_position, EngineAnalysis, EngineSymbol, LanguageEngine};
use crate::lsp::protocol::{
    CompletionItem, Diagnostic, DiagnosticSeverity, FoldingRange, Location, Position, Range,
    SymbolKind,
};

#[derive(Default)]
pub struct MarkdownEngine;

fn slugify(heading: &str) -> String {
    heading
        .trim()
        .to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else if c == ' ' || c == '-' { '-' } else { '\0' })
        .filter(|&c| c != '\0')
        .collect::<String>()
        .trim_matches('-')
        .to_string()
}

impl LanguageEngine for MarkdownEngine {
    fn server_name(&self) -> &'static str {
        "markdown-lsp-rust"
    }

    fn server_version(&self) -> &'static str {
        concat!(env!("CARGO_PKG_VERSION"), " (compat marksman)")
    }

    fn completion_triggers(&self) -> &'static [&'static str] {
        &["[", "#", "("]
    }

    fn analyze(&self, text: &str) -> EngineAnalysis {
        let started = Instant::now();
        let mut symbols = Vec::new();
        let mut diagnostics = Vec::new();
        let mut folding_ranges = Vec::new();
        let mut slugs: HashMap<String, Range> = HashMap::new();
        let mut heading_stack: Vec<(usize, u32)> = Vec::new();
        let mut in_fence = false;
        let mut fence_start: u32 = 0;
        let mut anchor_links: Vec<(String, Range)> = Vec::new();

        let lines: Vec<&str> = text.lines().collect();
        for (line_idx, line) in lines.iter().enumerate() {
            let line_no = line_idx as u32;
            let trimmed = line.trim();

            if trimmed.starts_with("```") {
                if in_fence {
                    if line_no > fence_start {
                        folding_ranges.push(FoldingRange {
                            start_line: fence_start,
                            end_line: line_no,
                            kind: Some("region".to_string()),
                        });
                    }
                    in_fence = false;
                } else {
                    in_fence = true;
                    fence_start = line_no;
                }
                continue;
            }
            if in_fence {
                continue;
            }

            // Headings `# Title`
            if trimmed.starts_with('#') {
                let level = trimmed.bytes().take_while(|&b| b == b'#').count();
                let title = trimmed[level..].trim();
                if level <= 6 && !title.is_empty() {
                    while let Some(&(prev_lvl, start_line)) = heading_stack.last() {
                        if prev_lvl >= level {
                            heading_stack.pop();
                            if line_no > start_line + 1 {
                                folding_ranges.push(FoldingRange {
                                    start_line,
                                    end_line: line_no - 1,
                                    kind: Some("region".to_string()),
                                });
                            }
                        } else {
                            break;
                        }
                    }
                    heading_stack.push((level, line_no));

                    let range = Range {
                        start: Position { line: line_no, character: 0 },
                        end: Position { line: line_no, character: line.len() as u32 },
                    };
                    let slug = slugify(title);
                    if slugs.contains_key(&slug) {
                        diagnostics.push(Diagnostic {
                            range,
                            severity: Some(DiagnosticSeverity::Warning as u32),
                            code: Some("MD002".to_string()),
                            source: Some("markdown-lsp-rust".to_string()),
                            message: format!("Duplicate heading anchor '#{}'.", slug),
                        });
                    } else {
                        slugs.insert(slug.clone(), range);
                    }
                    symbols.push(EngineSymbol {
                        name: title.to_string(),
                        detail: format!("H{} (#{})", level, slug),
                        kind: SymbolKind::Class,
                        range,
                        selection_range: range,
                        documentation: Some(format!("Heading level {}", level)),
                    });
                }
            }

            // Markdown links `[text](target)`
            let mut search: &str = line;
            let mut offset = 0usize;
            while let Some(mid) = search.find("](") {
                let after = &search[mid + 2..];
                if let Some(close) = after.find(')') {
                    let target = after[..close].trim();
                    let col = (offset + mid + 2) as u32;
                    let range = Range {
                        start: Position { line: line_no, character: col },
                        end: Position { line: line_no, character: col + close as u32 },
                    };
                    if target.is_empty() {
                        diagnostics.push(Diagnostic {
                            range,
                            severity: Some(DiagnosticSeverity::Warning as u32),
                            code: Some("MD003".to_string()),
                            source: Some("markdown-lsp-rust".to_string()),
                            message: "Markdown link has an empty target '()'.".to_string(),
                        });
                    } else if let Some(anchor) = target.strip_prefix('#') {
                        anchor_links.push((anchor.to_string(), range));
                    }
                    offset += mid + 2 + close + 1;
                    search = &search[mid + 2 + close + 1..];
                } else {
                    break;
                }
            }
        }

        let last_line = lines.len().saturating_sub(1) as u32;
        while let Some((_, start_line)) = heading_stack.pop() {
            if last_line > start_line {
                folding_ranges.push(FoldingRange {
                    start_line,
                    end_line: last_line,
                    kind: Some("region".to_string()),
                });
            }
        }

        if in_fence {
            diagnostics.push(Diagnostic {
                range: Range {
                    start: Position { line: fence_start, character: 0 },
                    end: Position { line: fence_start, character: 3 },
                },
                severity: Some(DiagnosticSeverity::Error as u32),
                code: Some("MD004".to_string()),
                source: Some("markdown-lsp-rust".to_string()),
                message: "Unclosed fenced code block '```'.".to_string(),
            });
        }

        for (anchor, range) in anchor_links {
            if !slugs.contains_key(&anchor) {
                diagnostics.push(Diagnostic {
                    range,
                    severity: Some(DiagnosticSeverity::Error as u32),
                    code: Some("MD001".to_string()),
                    source: Some("markdown-lsp-rust".to_string()),
                    message: format!("Broken heading link '#{}': no matching heading found.", anchor),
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
        let slug = word.trim_start_matches('#');
        let sym = analysis
            .symbols
            .iter()
            .find(|s| slugify(&s.name) == slug || s.selection_range.start.line == pos.line)?;
        Some(format!("**{}**\n\n`{}`", sym.name, sym.detail))
    }

    fn definition(&self, uri: &str, text: &str, analysis: &EngineAnalysis, pos: Position) -> Option<Location> {
        let word = word_at_position(text, pos);
        let slug = word.trim_start_matches('#');
        let sym = analysis.symbols.iter().find(|s| slugify(&s.name) == slug)?;
        Some(Location {
            uri: uri.to_string(),
            range: sym.selection_range,
        })
    }

    fn completions(&self, _text: &str, analysis: &EngineAnalysis, _pos: Position) -> Vec<CompletionItem> {
        analysis
            .symbols
            .iter()
            .map(|s| {
                let slug = slugify(&s.name);
                CompletionItem {
                    label: format!("#{}", slug),
                    kind: 18,
                    detail: Some(format!("Link to heading '{}'", s.name)),
                    documentation: None,
                    insert_text: Some(format!("#{}", slug)),
                }
            })
            .collect()
    }

    fn format(&self, text: &str, _tab_size: usize) -> String {
        text.lines().map(str::trim_end).collect::<Vec<_>>().join("\n") + "\n"
    }
}
