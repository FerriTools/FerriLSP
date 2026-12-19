//! Laravel & Blade Language Engine (compat `laravel/lsp`).

use std::time::Instant;

use crate::engines::{word_at_position, EngineAnalysis, EngineSymbol, LanguageEngine};
use crate::lsp::protocol::{
    CompletionItem, Diagnostic, DiagnosticSeverity, Location, Position, Range, SymbolKind,
};

#[derive(Default)]
pub struct LaravelEngine;

const LARAVEL_HELPERS: &[(&str, &str)] = &[
    ("route", "Generate the URL to a named Laravel route"),
    ("view", "Return an evaluated Blade view instance"),
    ("config", "Get or set a Laravel configuration value"),
    ("auth", "Return the available authenticator instance"),
    ("redirect", "Return a redirector HTTP response"),
    ("abort", "Throw an HttpException with the given status code"),
    ("collect", "Create a new Laravel Collection from a value"),
    ("@extends", "Blade directive: inherit a parent layout template"),
    ("@section", "Blade directive: define a section of content"),
    ("@yield", "Blade directive: display contents of a given section"),
    ("@if", "Blade conditional block (close with @endif)"),
    ("@foreach", "Blade loop block (close with @endforeach)"),
    ("@auth", "Blade directive: render only when user is authenticated"),
    ("@csrf", "Blade directive: generate hidden CSRF token input"),
];

impl LanguageEngine for LaravelEngine {
    fn server_name(&self) -> &'static str {
        "laravel-lsp-rust"
    }

    fn server_version(&self) -> &'static str {
        concat!(env!("CARGO_PKG_VERSION"), " (compat laravel/lsp)")
    }

    fn completion_triggers(&self) -> &'static [&'static str] {
        &["@", ":", "'", "\"", ">"]
    }

    fn analyze(&self, text: &str) -> EngineAnalysis {
        let started = Instant::now();
        let mut symbols = Vec::new();
        let mut diagnostics = Vec::new();
        let mut blade_stack: Vec<(&'static str, u32, Range)> = Vec::new();

        for (line_idx, line) in text.lines().enumerate() {
            let line_no = line_idx as u32;
            let trimmed = line.trim();
            let range = Range {
                start: Position { line: line_no, character: 0 },
                end: Position { line: line_no, character: line.len() as u32 },
            };

            // Index Laravel Route::get/post/put/delete(...)
            if trimmed.contains("Route::") {
                symbols.push(EngineSymbol {
                    name: trimmed.split('(').next().unwrap_or("Route").trim().to_string(),
                    detail: trimmed.to_string(),
                    kind: SymbolKind::Function,
                    range,
                    selection_range: range,
                    documentation: Some("Laravel HTTP route definition".to_string()),
                });
            }

            // Index Blade @section('name') / @extends('layout')
            for dir in ["@section", "@extends", "@include", "@yield"] {
                if let Some(pos) = trimmed.find(dir) {
                    symbols.push(EngineSymbol {
                        name: dir.to_string(),
                        detail: trimmed[pos..].to_string(),
                        kind: SymbolKind::Property,
                        range,
                        selection_range: range,
                        documentation: None,
                    });
                }
            }

            // Track Blade block directives
            for (open, close) in [
                ("@if", "@endif"),
                ("@foreach", "@endforeach"),
                ("@auth", "@endauth"),
                ("@section", "@endsection"),
            ] {
                if trimmed.starts_with(open)
                    && !(open == "@section" && trimmed.contains(','))
                {
                    blade_stack.push((close, line_no, range));
                } else if trimmed.starts_with(close) {
                    if let Some((expected, _, _)) = blade_stack.pop() {
                        if expected != close {
                            diagnostics.push(Diagnostic {
                                range,
                                severity: Some(DiagnosticSeverity::Error as u32),
                                code: Some("LRV001".to_string()),
                                source: Some("laravel-lsp-rust".to_string()),
                                message: format!("Mismatched Blade directive '{}'; expected '{}'.", close, expected),
                            });
                        }
                    }
                }
            }

            // LRV002: Unescaped Blade `{!! ... !!}` XSS warning
            if trimmed.contains("{!!") {
                diagnostics.push(Diagnostic {
                    range,
                    severity: Some(DiagnosticSeverity::Warning as u32),
                    code: Some("LRV002".to_string()),
                    source: Some("laravel-lsp-rust".to_string()),
                    message: "Unescaped Blade output '{!! ... !!}' can expose XSS; prefer '{{ ... }}' unless sanitized.".to_string(),
                });
            }

            // LRV003: Direct `env(...)` call warning
            if trimmed.contains("env('") || trimmed.contains("env(\"") {
                diagnostics.push(Diagnostic {
                    range,
                    severity: Some(DiagnosticSeverity::Warning as u32),
                    code: Some("LRV003".to_string()),
                    source: Some("laravel-lsp-rust".to_string()),
                    message: "Avoid calling env() outside config files; use config('...') so config:cache works.".to_string(),
                });
            }
        }

        for (expected_close, _, range) in blade_stack {
            diagnostics.push(Diagnostic {
                range,
                severity: Some(DiagnosticSeverity::Error as u32),
                code: Some("LRV001".to_string()),
                source: Some("laravel-lsp-rust".to_string()),
                message: format!("Unclosed Blade block: missing '{}'.", expected_close),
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

    fn hover(&self, text: &str, _analysis: &EngineAnalysis, pos: Position) -> Option<String> {
        let word = word_at_position(text, pos);
        for &(name, desc) in LARAVEL_HELPERS {
            if name == word {
                return Some(format!("```php\n{}\n```\n\n{}", name, desc));
            }
        }
        None
    }

    fn definition(&self, _uri: &str, _text: &str, _analysis: &EngineAnalysis, _pos: Position) -> Option<Location> {
        None
    }

    fn completions(&self, text: &str, _analysis: &EngineAnalysis, pos: Position) -> Vec<CompletionItem> {
        let prefix = word_at_position(text, pos);
        LARAVEL_HELPERS
            .iter()
            .filter(|(k, _)| prefix.is_empty() || k.starts_with(&prefix))
            .map(|&(k, desc)| CompletionItem {
                label: k.to_string(),
                kind: 3,
                detail: Some(desc.to_string()),
                documentation: None,
                insert_text: Some(k.to_string()),
            })
            .collect()
    }

    fn format(&self, text: &str, _tab_size: usize) -> String {
        text.lines().map(str::trim_end).collect::<Vec<_>>().join("\n") + "\n"
    }
}
