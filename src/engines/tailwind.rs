//! Tailwind CSS Language Engine (compat `@tailwindcss/language-server 0.16.0`).

use std::collections::HashSet;
use std::time::Instant;

use crate::engines::{word_at_position, EngineAnalysis, EngineSymbol, LanguageEngine};
use crate::lsp::protocol::{
    CompletionItem, Diagnostic, DiagnosticSeverity, Location, Position, Range, SymbolKind,
};

#[derive(Default)]
pub struct TailwindEngine;

const TW_UTILITIES: &[(&str, &str)] = &[
    ("flex", "display: flex;"),
    ("inline-flex", "display: inline-flex;"),
    ("grid", "display: grid;"),
    ("block", "display: block;"),
    ("inline-block", "display: inline-block;"),
    ("hidden", "display: none;"),
    ("flex-col", "flex-direction: column;"),
    ("flex-row", "flex-direction: row;"),
    ("items-center", "align-items: center;"),
    ("justify-center", "justify-content: center;"),
    ("justify-between", "justify-content: space-between;"),
    ("p-2", "padding: 0.5rem; /* 8px */"),
    ("p-4", "padding: 1rem; /* 16px */"),
    ("p-6", "padding: 1.5rem; /* 24px */"),
    ("px-4", "padding-left: 1rem; padding-right: 1rem;"),
    ("py-2", "padding-top: 0.5rem; padding-bottom: 0.5rem;"),
    ("m-auto", "margin: auto;"),
    ("mx-auto", "margin-left: auto; margin-right: auto;"),
    ("gap-2", "gap: 0.5rem; /* 8px */"),
    ("gap-4", "gap: 1rem; /* 16px */"),
    ("w-full", "width: 100%;"),
    ("h-full", "height: 100%;"),
    ("h-screen", "height: 100vh;"),
    ("rounded", "border-radius: 0.25rem;"),
    ("rounded-lg", "border-radius: 0.5rem;"),
    ("rounded-full", "border-radius: 9999px;"),
    ("shadow", "box-shadow: 0 1px 3px 0 rgb(0 0 0 / 0.1);"),
    ("shadow-lg", "box-shadow: 0 10px 15px -3px rgb(0 0 0 / 0.1);"),
    ("font-bold", "font-weight: 700;"),
    ("font-semibold", "font-weight: 600;"),
    ("text-sm", "font-size: 0.875rem; line-height: 1.25rem;"),
    ("text-lg", "font-size: 1.125rem; line-height: 1.75rem;"),
    ("text-white", "color: rgb(255 255 255);"),
    ("text-slate-200", "color: rgb(226 232 240);"),
    ("bg-slate-900", "background-color: rgb(15 23 42);"),
    ("bg-sky-500", "background-color: rgb(14 165 233);"),
    ("bg-emerald-500", "background-color: rgb(16 185 129);"),
    ("border", "border-width: 1px;"),
    ("transition", "transition-property: color, background-color, border-color, opacity, transform;"),
];

fn expand_tailwind_class(cls: &str) -> Option<String> {
    let base = cls.rsplit(':').next().unwrap_or(cls);
    for &(name, css) in TW_UTILITIES {
        if base == name {
            return Some(format!(".{} {{\n  {}\n}}", cls, css));
        }
    }
    if let Some(n) = base.strip_prefix("p-").and_then(|s| s.parse::<f32>().ok()) {
        return Some(format!(".{} {{\n  padding: {}rem; /* {}px */\n}}", cls, n * 0.25, n * 4.0));
    }
    if let Some(n) = base.strip_prefix("m-").and_then(|s| s.parse::<f32>().ok()) {
        return Some(format!(".{} {{\n  margin: {}rem; /* {}px */\n}}", cls, n * 0.25, n * 4.0));
    }
    if let Some(n) = base.strip_prefix("gap-").and_then(|s| s.parse::<f32>().ok()) {
        return Some(format!(".{} {{\n  gap: {}rem; /* {}px */\n}}", cls, n * 0.25, n * 4.0));
    }
    None
}

impl LanguageEngine for TailwindEngine {
    fn server_name(&self) -> &'static str {
        "tailwind-lsp-rust"
    }

    fn server_version(&self) -> &'static str {
        concat!(env!("CARGO_PKG_VERSION"), " (compat @tailwindcss/language-server 0.16.0)")
    }

    fn completion_triggers(&self) -> &'static [&'static str] {
        &["\"", "'", "`", " ", ":", "-"]
    }

    fn analyze(&self, text: &str) -> EngineAnalysis {
        let started = Instant::now();
        let mut symbols = Vec::new();
        let mut diagnostics = Vec::new();

        for (line_idx, line) in text.lines().enumerate() {
            let line_no = line_idx as u32;
            for marker in ["className=\"", "class=\"", "@apply "] {
                if let Some(pos) = line.find(marker) {
                    let start = pos + marker.len();
                    let rest = &line[start..];
                    let end_rel = if marker.starts_with('@') {
                        rest.find(';').unwrap_or(rest.len())
                    } else {
                        rest.find('"').unwrap_or(rest.len())
                    };
                    let class_list = &rest[..end_rel];
                    let range = Range {
                        start: Position {
                            line: line_no,
                            character: start as u32,
                        },
                        end: Position {
                            line: line_no,
                            character: (start + end_rel) as u32,
                        },
                    };

                    if class_list.trim().is_empty() {
                        diagnostics.push(Diagnostic {
                            range,
                            severity: Some(DiagnosticSeverity::Hint as u32),
                            code: Some("TW003".to_string()),
                            source: Some("tailwind-lsp-rust".to_string()),
                            message: "Empty Tailwind class attribute.".to_string(),
                        });
                        continue;
                    }

                    symbols.push(EngineSymbol {
                        name: class_list.trim().to_string(),
                        detail: format!("{} utilities", class_list.split_whitespace().count()),
                        kind: SymbolKind::Property,
                        range,
                        selection_range: range,
                        documentation: None,
                    });

                    let mut seen = HashSet::new();
                    let mut display_classes = Vec::new();
                    for cls in class_list.split_whitespace() {
                        if !seen.insert(cls) {
                            diagnostics.push(Diagnostic {
                                range,
                                severity: Some(DiagnosticSeverity::Warning as u32),
                                code: Some("TW001".to_string()),
                                source: Some("tailwind-lsp-rust".to_string()),
                                message: format!("Duplicate Tailwind utility class '{}'.", cls),
                            });
                        }
                        if matches!(cls, "flex" | "grid" | "block" | "inline" | "hidden") {
                            display_classes.push(cls);
                        }
                    }
                    if display_classes.len() > 1 {
                        diagnostics.push(Diagnostic {
                            range,
                            severity: Some(DiagnosticSeverity::Warning as u32),
                            code: Some("TW002".to_string()),
                            source: Some("tailwind-lsp-rust".to_string()),
                            message: format!(
                                "Conflicting display utilities: '{}'. Both set CSS 'display'.",
                                display_classes.join("' and '")
                            ),
                        });
                    }
                }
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

    fn hover(&self, text: &str, _analysis: &EngineAnalysis, pos: Position) -> Option<String> {
        let word = word_at_position(text, pos);
        let css = expand_tailwind_class(&word)?;
        Some(format!("```css\n{}\n```", css))
    }

    fn definition(&self, _uri: &str, _text: &str, _analysis: &EngineAnalysis, _pos: Position) -> Option<Location> {
        None
    }

    fn completions(&self, text: &str, _analysis: &EngineAnalysis, pos: Position) -> Vec<CompletionItem> {
        let prefix = word_at_position(text, pos).to_lowercase();
        TW_UTILITIES
            .iter()
            .filter(|(name, _)| prefix.is_empty() || name.starts_with(&prefix))
            .map(|&(name, css)| CompletionItem {
                label: name.to_string(),
                kind: 21,
                detail: Some(css.to_string()),
                documentation: Some(format!("Tailwind utility: `{}`", css)),
                insert_text: Some(name.to_string()),
            })
            .collect()
    }

    fn format(&self, text: &str, _tab_size: usize) -> String {
        text.lines().map(str::trim_end).collect::<Vec<_>>().join("\n") + "\n"
    }
}
