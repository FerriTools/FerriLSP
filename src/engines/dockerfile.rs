//! Dockerfile Language Engine (compat `dockerfile-language-server`).

use std::collections::HashMap;
use std::time::Instant;

use crate::engines::{word_at_position, EngineAnalysis, EngineSymbol, LanguageEngine};
use crate::lsp::protocol::{
    CompletionItem, Diagnostic, DiagnosticSeverity, Location, Position, Range, SymbolKind,
};

#[derive(Default)]
pub struct DockerfileEngine;

const DOCKER_INSTRUCTIONS: &[(&str, &str)] = &[
    ("FROM", "Initialize a new build stage and set the base image"),
    ("RUN", "Execute commands in a new layer on top of the current image"),
    ("CMD", "Provide defaults for an executing container"),
    ("LABEL", "Add metadata to an image"),
    ("EXPOSE", "Inform Docker that the container listens on specified ports"),
    ("ENV", "Set environment variables"),
    ("ADD", "Copy files/URLs/tarballs into the image filesystem"),
    ("COPY", "Copy new files or directories into the container filesystem"),
    ("ENTRYPOINT", "Configure a container that will run as an executable"),
    ("VOLUME", "Create a mount point for externally mounted volumes"),
    ("USER", "Set the user name or UID for subsequent instructions"),
    ("WORKDIR", "Set the working directory for RUN, CMD, ENTRYPOINT, COPY, ADD"),
    ("ARG", "Define a build-time variable"),
    ("HEALTHCHECK", "Tell Docker how to test a container to check it is still working"),
    ("SHELL", "Override the default shell used for the shell form of commands"),
];

impl LanguageEngine for DockerfileEngine {
    fn server_name(&self) -> &'static str {
        "dockerfile-lsp-rust"
    }

    fn server_version(&self) -> &'static str {
        concat!(env!("CARGO_PKG_VERSION"), " (compat dockerfile-language-server)")
    }

    fn completion_triggers(&self) -> &'static [&'static str] {
        &[" ", "=", "-"]
    }

    fn analyze(&self, text: &str) -> EngineAnalysis {
        let started = Instant::now();
        let mut symbols = Vec::new();
        let mut diagnostics = Vec::new();
        let mut has_from = false;
        let mut stages: HashMap<String, Range> = HashMap::new();

        for (line_idx, line) in text.lines().enumerate() {
            let line_no = line_idx as u32;
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            let mut parts = trimmed.split_whitespace();
            let Some(instr) = parts.next() else {
                continue;
            };
            let rest = trimmed[instr.len()..].trim();
            let upper = instr.to_uppercase();
            let range = Range {
                start: Position { line: line_no, character: 0 },
                end: Position { line: line_no, character: line.len() as u32 },
            };

            let known = DOCKER_INSTRUCTIONS.iter().any(|&(k, _)| k == upper);
            if !known {
                diagnostics.push(Diagnostic {
                    range,
                    severity: Some(DiagnosticSeverity::Error as u32),
                    code: Some("DL1001".to_string()),
                    source: Some("dockerfile-lsp-rust".to_string()),
                    message: format!("Unknown Dockerfile instruction '{}'.", instr),
                });
                continue;
            }

            if instr != upper {
                diagnostics.push(Diagnostic {
                    range,
                    severity: Some(DiagnosticSeverity::Hint as u32),
                    code: Some("DL4000".to_string()),
                    source: Some("dockerfile-lsp-rust".to_string()),
                    message: format!("Dockerfile instructions should be uppercase: '{}'.", upper),
                });
            }

            match upper.as_str() {
                "FROM" => {
                    has_from = true;
                    if rest.contains(":latest") || (!rest.contains(':') && !rest.contains('@') && !rest.eq_ignore_ascii_case("scratch")) {
                        diagnostics.push(Diagnostic {
                            range,
                            severity: Some(DiagnosticSeverity::Warning as u32),
                            code: Some("DL3007".to_string()),
                            source: Some("dockerfile-lsp-rust".to_string()),
                            message: "Pin base image version instead of using ':latest' or untagged image.".to_string(),
                        });
                    }
                    let tokens: Vec<&str> = rest.split_whitespace().collect();
                    let stage_name = tokens
                        .windows(2)
                        .find(|w| w[0].eq_ignore_ascii_case("AS"))
                        .map(|w| w[1].to_string());
                    if let Some(ref st) = stage_name {
                        stages.insert(st.clone(), range);
                    }
                    symbols.push(EngineSymbol {
                        name: stage_name.unwrap_or_else(|| format!("FROM {}", rest)),
                        detail: format!("FROM {}", rest),
                        kind: SymbolKind::Class,
                        range,
                        selection_range: range,
                        documentation: None,
                    });
                }
                "ARG" | "ENV" | "EXPOSE" | "WORKDIR" => {
                    let sym_name = rest.split(['=', ' ']).next().unwrap_or(rest).to_string();
                    symbols.push(EngineSymbol {
                        name: sym_name,
                        detail: format!("{} {}", upper, rest),
                        kind: SymbolKind::Variable,
                        range,
                        selection_range: range,
                        documentation: None,
                    });
                }
                "RUN" => {
                    if rest.starts_with("cd ") {
                        diagnostics.push(Diagnostic {
                            range,
                            severity: Some(DiagnosticSeverity::Warning as u32),
                            code: Some("DL3003".to_string()),
                            source: Some("dockerfile-lsp-rust".to_string()),
                            message: "Use WORKDIR to switch directories instead of 'RUN cd ...'.".to_string(),
                        });
                    }
                }
                "ADD" => {
                    if !rest.contains("http://") && !rest.contains("https://") && !rest.contains(".tar") {
                        diagnostics.push(Diagnostic {
                            range,
                            severity: Some(DiagnosticSeverity::Hint as u32),
                            code: Some("DL3020".to_string()),
                            source: Some("dockerfile-lsp-rust".to_string()),
                            message: "Use COPY instead of ADD for local files and folders.".to_string(),
                        });
                    }
                }
                "COPY" => {
                    if let Some(from_arg) = rest.split_whitespace().find_map(|t| t.strip_prefix("--from=")) {
                        if !stages.contains_key(from_arg) && from_arg.parse::<usize>().is_err() && !from_arg.contains(':') {
                            diagnostics.push(Diagnostic {
                                range,
                                severity: Some(DiagnosticSeverity::Warning as u32),
                                code: Some("DL3022".to_string()),
                                source: Some("dockerfile-lsp-rust".to_string()),
                                message: format!("COPY --from='{}' references an unknown build stage.", from_arg),
                            });
                        }
                    }
                }
                _ => {}
            }
        }

        if !has_from && !text.trim().is_empty() {
            diagnostics.push(Diagnostic {
                range: Range {
                    start: Position { line: 0, character: 0 },
                    end: Position { line: 0, character: 1 },
                },
                severity: Some(DiagnosticSeverity::Error as u32),
                code: Some("DL3000".to_string()),
                source: Some("dockerfile-lsp-rust".to_string()),
                message: "Dockerfile must begin with a 'FROM' instruction.".to_string(),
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
        let word = word_at_position(text, pos).to_uppercase();
        for &(instr, desc) in DOCKER_INSTRUCTIONS {
            if instr == word {
                return Some(format!("```dockerfile\n{}\n```\n\n{}", instr, desc));
            }
        }
        None
    }

    fn definition(&self, uri: &str, text: &str, analysis: &EngineAnalysis, pos: Position) -> Option<Location> {
        let word = word_at_position(text, pos);
        let stage = word.strip_prefix("--from=").unwrap_or(&word);
        let sym = analysis.symbols.iter().find(|s| s.name == stage)?;
        Some(Location {
            uri: uri.to_string(),
            range: sym.selection_range,
        })
    }

    fn completions(&self, text: &str, _analysis: &EngineAnalysis, pos: Position) -> Vec<CompletionItem> {
        let prefix = word_at_position(text, pos).to_uppercase();
        DOCKER_INSTRUCTIONS
            .iter()
            .filter(|(k, _)| prefix.is_empty() || k.starts_with(&prefix))
            .map(|&(k, desc)| CompletionItem {
                label: k.to_string(),
                kind: 14,
                detail: Some(desc.to_string()),
                documentation: None,
                insert_text: Some(format!("{} ", k)),
            })
            .collect()
    }

    fn format(&self, text: &str, _tab_size: usize) -> String {
        text.lines().map(str::trim_end).collect::<Vec<_>>().join("\n") + "\n"
    }
}
