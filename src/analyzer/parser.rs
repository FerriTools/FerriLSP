//! Fast, memory-safe TypeScript / JavaScript analyzer:
//! - Symbol table (functions, classes, interfaces, types, enums, variables, methods, params)
//! - References & Go-to-Definition
//! - Real diagnostics (syntax errors, unmatched delimiters, duplicate decls, `any` warnings, unused locals)
//! - Folding ranges, Semantic tokens (LSP 5-int delta encoding), Inlay hints, Formatting

use std::collections::{HashMap, HashSet};
use std::time::Instant;

use super::lexer::{tokenize, Token, TokenKind};
use crate::lsp::protocol::{
    Diagnostic, DiagnosticSeverity, FoldingRange, InlayHint, InlayHintKind, Position, Range,
    SymbolKind,
};

#[derive(Debug, Clone)]
pub struct SymbolInfo {
    pub name: String,
    pub kind: SymbolKind,
    pub detail: String,
    pub documentation: Option<String>,
    pub range: Range,
    pub selection_range: Range,
    pub is_exported: bool,
    pub is_async: bool,
    pub is_readonly: bool,
    pub scope_depth: usize,
    pub params: Vec<String>,
    pub return_type: Option<String>,
    pub parent: Option<String>,
}

#[derive(Debug, Clone)]
pub struct SymbolReference {
    pub name: String,
    pub range: Range,
    pub is_declaration: bool,
}

#[derive(Debug, Clone)]
pub struct AnalysisResult {
    pub tokens: Vec<Token>,
    pub symbols: Vec<SymbolInfo>,
    pub references: Vec<SymbolReference>,
    pub diagnostics: Vec<Diagnostic>,
    pub folding_ranges: Vec<FoldingRange>,
    pub semantic_tokens: Vec<u32>,
    pub inlay_hints: Vec<InlayHint>,
    pub parse_time_us: u64,
}

impl AnalysisResult {
    pub fn symbol_at(&self, pos: Position) -> Option<&SymbolInfo> {
        // First check if cursor is on an identifier reference, then resolve its symbol
        if let Some(reference) = self.references.iter().find(|r| contains_pos(r.range, pos)) {
            if let Some(sym) = self.symbols.iter().find(|s| s.name == reference.name) {
                return Some(sym);
            }
        }
        self.symbols
            .iter()
            .find(|s| contains_pos(s.selection_range, pos))
    }

    pub fn references_for(&self, name: &str) -> Vec<&SymbolReference> {
        self.references.iter().filter(|r| r.name == name).collect()
    }
}

pub fn contains_pos(range: Range, pos: Position) -> bool {
    if pos.line < range.start.line || pos.line > range.end.line {
        return false;
    }
    if pos.line == range.start.line && pos.character < range.start.character {
        return false;
    }
    if pos.line == range.end.line && pos.character > range.end.character {
        return false;
    }
    true
}

fn tok_range(t: &Token) -> Range {
    Range {
        start: Position {
            line: t.line,
            character: t.col_utf16,
        },
        end: Position {
            line: t.end_line,
            character: t.end_col_utf16,
        },
    }
}

pub fn analyze(source: &str) -> AnalysisResult {
    let start_time = Instant::now();
    let tokens = tokenize(source);

    let mut symbols: Vec<SymbolInfo> = Vec::new();
    let mut references: Vec<SymbolReference> = Vec::new();
    let mut diagnostics: Vec<Diagnostic> = Vec::new();
    let mut folding_ranges: Vec<FoldingRange> = Vec::new();
    let mut inlay_hints: Vec<InlayHint> = Vec::new();

    // 1. Lexer error diagnostics + comment folding
    for tok in &tokens {
        match tok.kind {
            TokenKind::UnterminatedString => {
                diagnostics.push(Diagnostic {
                    range: tok_range(tok),
                    severity: Some(DiagnosticSeverity::Error as u32),
                    code: Some("TS1002".to_string()),
                    source: Some("ts-lsp-rust".to_string()),
                    message: "Unterminated string literal.".to_string(),
                });
            }
            TokenKind::UnterminatedComment => {
                diagnostics.push(Diagnostic {
                    range: tok_range(tok),
                    severity: Some(DiagnosticSeverity::Error as u32),
                    code: Some("TS1010".to_string()),
                    source: Some("ts-lsp-rust".to_string()),
                    message: "Unterminated block comment '*/' expected.".to_string(),
                });
            }
            TokenKind::BlockComment | TokenKind::DocComment if tok.end_line > tok.line => {
                folding_ranges.push(FoldingRange {
                    start_line: tok.line,
                    end_line: tok.end_line,
                    kind: Some("comment".to_string()),
                });
            }
            _ => {}
        }
    }

    // Build filtered code-only token indices (skipping comments) while preserving JSDoc attachment
    let mut code_indices: Vec<usize> = Vec::with_capacity(tokens.len());
    for (idx, tok) in tokens.iter().enumerate() {
        if !matches!(
            tok.kind,
            TokenKind::LineComment
                | TokenKind::BlockComment
                | TokenKind::DocComment
                | TokenKind::UnterminatedComment
        ) {
            code_indices.push(idx);
        }
    }

    // 2. Bracket matching & folding ranges
    let mut delimiter_stack: Vec<(char, usize)> = Vec::new();
    for &idx in &code_indices {
        let tok = &tokens[idx];
        match tok.kind {
            TokenKind::LBrace => delimiter_stack.push(('{', idx)),
            TokenKind::LParen => delimiter_stack.push(('(', idx)),
            TokenKind::LBracket => delimiter_stack.push(('[', idx)),
            TokenKind::RBrace | TokenKind::RParen | TokenKind::RBracket => {
                let expected = match tok.kind {
                    TokenKind::RBrace => '{',
                    TokenKind::RParen => '(',
                    _ => '[',
                };
                if let Some((open_ch, open_idx)) = delimiter_stack.pop() {
                    if open_ch != expected {
                        diagnostics.push(Diagnostic {
                            range: tok_range(tok),
                            severity: Some(DiagnosticSeverity::Error as u32),
                            code: Some("TS1005".to_string()),
                            source: Some("ts-lsp-rust".to_string()),
                            message: format!(
                                "Unexpected '{}'; expected closing delimiter for '{}'.",
                                tok.text, open_ch
                            ),
                        });
                    } else if tok.kind == TokenKind::RBrace
                        && tok.end_line > tokens[open_idx].line
                    {
                        folding_ranges.push(FoldingRange {
                            start_line: tokens[open_idx].line,
                            end_line: tok.end_line,
                            kind: Some("region".to_string()),
                        });
                    }
                } else {
                    diagnostics.push(Diagnostic {
                        range: tok_range(tok),
                        severity: Some(DiagnosticSeverity::Error as u32),
                        code: Some("TS1128".to_string()),
                        source: Some("ts-lsp-rust".to_string()),
                        message: format!("Unexpected closing '{}'.", tok.text),
                    });
                }
            }
            _ => {}
        }
    }
    for (open_ch, open_idx) in delimiter_stack {
        let tok = &tokens[open_idx];
        let closing = match open_ch {
            '{' => '}',
            '(' => ')',
            _ => ']',
        };
        diagnostics.push(Diagnostic {
            range: tok_range(tok),
            severity: Some(DiagnosticSeverity::Error as u32),
            code: Some("TS1005".to_string()),
            source: Some("ts-lsp-rust".to_string()),
            message: format!("Unclosed '{}': '{}' expected.", open_ch, closing),
        });
    }

    // 3. Symbol extraction, explicit `any` lint, duplicate declaration checks & inlay hints
    let mut scope_depth: usize = 0;
    let mut current_class: Option<(String, usize)> = None;
    let mut current_fn_async_stack: Vec<(usize, bool)> = Vec::new();
    let mut returned_at_depth: Option<usize> = None;
    let mut declared_in_scope: HashMap<(usize, String), Range> = HashMap::new();
    let mut declaration_positions: HashSet<(u32, u32)> = HashSet::new();

    let mut ci = 0;
    while ci < code_indices.len() {
        let idx = code_indices[ci];
        let tok = &tokens[idx];

        if tok.kind == TokenKind::LBrace {
            scope_depth += 1;
            ci += 1;
            continue;
        }
        if tok.kind == TokenKind::RBrace {
            if let Some((_, class_depth)) = &current_class {
                if scope_depth == *class_depth {
                    current_class = None;
                }
            }
            if let Some(&(fn_depth, _)) = current_fn_async_stack.last() {
                if scope_depth == fn_depth {
                    current_fn_async_stack.pop();
                }
            }
            if returned_at_depth == Some(scope_depth) {
                returned_at_depth = None;
            }
            // Clear symbols from exiting scope
            declared_in_scope.retain(|(d, _), _| *d < scope_depth);
            scope_depth = scope_depth.saturating_sub(1);
            ci += 1;
            continue;
        }

        // TS7027: Unreachable code detected after `return` in the same block (src/utils/errorCodes.ts:9)
        if returned_at_depth == Some(scope_depth)
            && tok.kind == TokenKind::Keyword
            && matches!(
                tok.text.as_str(),
                "const" | "let" | "var" | "return" | "if" | "for" | "while" | "throw"
            )
        {
            diagnostics.push(Diagnostic {
                range: tok_range(tok),
                severity: Some(DiagnosticSeverity::Hint as u32),
                code: Some("TS7027".to_string()),
                source: Some("ts-lsp-rust".to_string()),
                message: "Unreachable code detected.".to_string(),
            });
            returned_at_depth = None;
        }

        // TS1308: `await` only allowed inside `async` functions (src/utils/errorCodes.ts:16)
        if tok.kind == TokenKind::Keyword && tok.text == "await" {
            if let Some(&(_, in_async)) = current_fn_async_stack.last() {
                if !in_async {
                    diagnostics.push(Diagnostic {
                        range: tok_range(tok),
                        severity: Some(DiagnosticSeverity::Error as u32),
                        code: Some("TS1308".to_string()),
                        source: Some("ts-lsp-rust".to_string()),
                        message: "'await' expressions are only allowed within async functions."
                            .to_string(),
                    });
                }
            }
        }

        // Track `return` statements (reset on semicolon)
        if tok.kind == TokenKind::Keyword && tok.text == "return" {
            // Advance check: mark this depth as returned once the return statement ends
            if let Some(semi_offset) = code_indices[ci + 1..]
                .iter()
                .position(|&k| tokens[k].kind == TokenKind::Semicolon || tokens[k].kind == TokenKind::RBrace)
            {
                if tokens[code_indices[ci + 1 + semi_offset]].kind == TokenKind::Semicolon {
                    returned_at_depth = Some(scope_depth);
                }
            }
        }

        // Flag explicit `any` type annotations
        if tok.kind == TokenKind::TypeKeyword && tok.text == "any" && ci > 0 {
            let prev = &tokens[code_indices[ci - 1]];
            if prev.kind == TokenKind::Colon || prev.text == "as" || prev.text == "<" {
                diagnostics.push(Diagnostic {
                    range: tok_range(tok),
                    severity: Some(DiagnosticSeverity::Warning as u32),
                    code: Some("TS7006".to_string()),
                    source: Some("ts-lsp-rust".to_string()),
                    message: "Avoid explicit 'any'; prefer 'unknown' or a concrete TypeScript type."
                        .to_string(),
                });
            }
        }

        // Check preceding modifiers (export, async, readonly) and JSDoc
        let is_exported = ci > 0 && tokens[code_indices[ci - 1]].text == "export"
            || (ci > 1 && tokens[code_indices[ci - 2]].text == "export");
        let is_async = ci > 0 && tokens[code_indices[ci - 1]].text == "async";
        let doc = find_preceding_jsdoc(&tokens, idx);

        if tok.kind == TokenKind::Keyword {
            match tok.text.as_str() {
                "function" => {
                    current_fn_async_stack.push((scope_depth + 1, is_async));
                    if let Some(name_tok) = next_ident(&tokens, &code_indices, ci + 1) {
                        let (params, ret_type, sig_end_ci) =
                            parse_fn_signature(&tokens, &code_indices, ci + 2);
                        let ret_str = ret_type.clone().unwrap_or_else(|| "void".to_string());
                        let async_prefix = if is_async { "async " } else { "" };
                        let detail = format!(
                            "{}function {}({}): {}",
                            async_prefix,
                            name_tok.text,
                            params.join(", "),
                            ret_str
                        );
                        let sel_range = tok_range(name_tok);
                        let end_tok = &tokens[code_indices[sig_end_ci.min(code_indices.len() - 1)]];
                        let full_range = Range {
                            start: tok_range(tok).start,
                            end: tok_range(end_tok).end,
                        };
                        record_symbol(
                            &mut symbols,
                            &mut declared_in_scope,
                            &mut diagnostics,
                            &mut declaration_positions,
                            SymbolInfo {
                                name: name_tok.text.clone(),
                                kind: SymbolKind::Function,
                                detail,
                                documentation: doc,
                                range: full_range,
                                selection_range: sel_range,
                                is_exported,
                                is_async,
                                is_readonly: false,
                                scope_depth,
                                params,
                                return_type: ret_type,
                                parent: None,
                            },
                        );
                    }
                }
                "class" => {
                    if let Some(name_tok) = next_ident(&tokens, &code_indices, ci + 1) {
                        let sel_range = tok_range(name_tok);
                        let detail = format!("class {}", name_tok.text);
                        current_class = Some((name_tok.text.clone(), scope_depth + 1));
                        record_symbol(
                            &mut symbols,
                            &mut declared_in_scope,
                            &mut diagnostics,
                            &mut declaration_positions,
                            SymbolInfo {
                                name: name_tok.text.clone(),
                                kind: SymbolKind::Class,
                                detail,
                                documentation: doc,
                                range: Range {
                                    start: tok_range(tok).start,
                                    end: sel_range.end,
                                },
                                selection_range: sel_range,
                                is_exported,
                                is_async: false,
                                is_readonly: false,
                                scope_depth,
                                params: Vec::new(),
                                return_type: None,
                                parent: None,
                            },
                        );
                    }
                }
                "interface" => {
                    if let Some(name_tok) = next_ident(&tokens, &code_indices, ci + 1) {
                        let sel_range = tok_range(name_tok);
                        record_symbol(
                            &mut symbols,
                            &mut declared_in_scope,
                            &mut diagnostics,
                            &mut declaration_positions,
                            SymbolInfo {
                                name: name_tok.text.clone(),
                                kind: SymbolKind::Interface,
                                detail: format!("interface {}", name_tok.text),
                                documentation: doc,
                                range: Range {
                                    start: tok_range(tok).start,
                                    end: sel_range.end,
                                },
                                selection_range: sel_range,
                                is_exported,
                                is_async: false,
                                is_readonly: false,
                                scope_depth,
                                params: Vec::new(),
                                return_type: None,
                                parent: None,
                            },
                        );
                    }
                }
                "type" => {
                    if let Some(name_tok) = next_ident(&tokens, &code_indices, ci + 1) {
                        let sel_range = tok_range(name_tok);
                        let rhs = collect_type_after(&tokens, &code_indices, ci + 2, "=");
                        let detail = if rhs.is_empty() {
                            format!("type {}", name_tok.text)
                        } else {
                            format!("type {} = {}", name_tok.text, rhs)
                        };
                        record_symbol(
                            &mut symbols,
                            &mut declared_in_scope,
                            &mut diagnostics,
                            &mut declaration_positions,
                            SymbolInfo {
                                name: name_tok.text.clone(),
                                kind: SymbolKind::TypeParameter,
                                detail,
                                documentation: doc,
                                range: Range {
                                    start: tok_range(tok).start,
                                    end: sel_range.end,
                                },
                                selection_range: sel_range,
                                is_exported,
                                is_async: false,
                                is_readonly: false,
                                scope_depth,
                                params: Vec::new(),
                                return_type: None,
                                parent: None,
                            },
                        );
                    }
                }
                "enum" => {
                    if let Some(name_tok) = next_ident(&tokens, &code_indices, ci + 1) {
                        let sel_range = tok_range(name_tok);
                        record_symbol(
                            &mut symbols,
                            &mut declared_in_scope,
                            &mut diagnostics,
                            &mut declaration_positions,
                            SymbolInfo {
                                name: name_tok.text.clone(),
                                kind: SymbolKind::Enum,
                                detail: format!("enum {}", name_tok.text),
                                documentation: doc,
                                range: Range {
                                    start: tok_range(tok).start,
                                    end: sel_range.end,
                                },
                                selection_range: sel_range,
                                is_exported,
                                is_async: false,
                                is_readonly: false,
                                scope_depth,
                                params: Vec::new(),
                                return_type: None,
                                parent: None,
                            },
                        );
                    }
                }
                "const" | "let" | "var" => {
                    if let Some(name_tok) = next_ident(&tokens, &code_indices, ci + 1) {
                        let sel_range = tok_range(name_tok);
                        let is_const = tok.text == "const";
                        let explicit_type = collect_type_after(&tokens, &code_indices, ci + 2, ":");
                        let inferred = if explicit_type.is_empty() {
                            infer_initializer_type(&tokens, &code_indices, ci + 2)
                        } else {
                            None
                        };
                        if explicit_type.is_empty() {
                            if let Some(ref inf) = inferred {
                                inlay_hints.push(InlayHint {
                                    position: sel_range.end,
                                    label: format!(": {}", inf),
                                    kind: Some(InlayHintKind::Type as u32),
                                });
                            }
                        }
                        let ty_display = if !explicit_type.is_empty() {
                            explicit_type
                        } else {
                            inferred.unwrap_or_else(|| "unknown".to_string())
                        };
                        let detail = format!("{} {}: {}", tok.text, name_tok.text, ty_display);
                        record_symbol(
                            &mut symbols,
                            &mut declared_in_scope,
                            &mut diagnostics,
                            &mut declaration_positions,
                            SymbolInfo {
                                name: name_tok.text.clone(),
                                kind: if is_const {
                                    SymbolKind::Constant
                                } else {
                                    SymbolKind::Variable
                                },
                                detail,
                                documentation: doc,
                                range: Range {
                                    start: tok_range(tok).start,
                                    end: sel_range.end,
                                },
                                selection_range: sel_range,
                                is_exported,
                                is_async: false,
                                is_readonly: is_const,
                                scope_depth,
                                params: Vec::new(),
                                return_type: Some(ty_display),
                                parent: None,
                            },
                        );
                    }
                }
                _ => {}
            }
        } else if tok.kind == TokenKind::Identifier {
            // Detect class methods: `identifier(` inside a class body
            if let Some((ref class_name, class_depth)) = current_class {
                if scope_depth == class_depth
                    && ci + 1 < code_indices.len()
                    && tokens[code_indices[ci + 1]].kind == TokenKind::LParen
                {
                    let (params, ret_type, _) = parse_fn_signature(&tokens, &code_indices, ci + 1);
                    let ret_str = ret_type.clone().unwrap_or_else(|| "void".to_string());
                    let sel_range = tok_range(tok);
                    record_symbol(
                        &mut symbols,
                        &mut declared_in_scope,
                        &mut diagnostics,
                        &mut declaration_positions,
                        SymbolInfo {
                            name: tok.text.clone(),
                            kind: SymbolKind::Method,
                            detail: format!(
                                "{}.{}({}): {}",
                                class_name,
                                tok.text,
                                params.join(", "),
                                ret_str
                            ),
                            documentation: doc,
                            range: sel_range,
                            selection_range: sel_range,
                            is_exported: false,
                            is_async,
                            is_readonly: false,
                            scope_depth,
                            params,
                            return_type: ret_type,
                            parent: Some(class_name.clone()),
                        },
                    );
                }
            }
        }

        ci += 1;
    }

    // 4. Collect all identifier references (including `${expr}` inside template literals)
    let mut ref_counts: HashMap<String, usize> = HashMap::new();
    for &idx in &code_indices {
        let tok = &tokens[idx];
        if tok.kind == TokenKind::Identifier {
            let is_decl = declaration_positions.contains(&(tok.line, tok.col_utf16));
            *ref_counts.entry(tok.text.clone()).or_insert(0) += 1;
            references.push(SymbolReference {
                name: tok.text.clone(),
                range: tok_range(tok),
                is_declaration: is_decl,
            });
        } else if tok.kind == TokenKind::TemplateLiteral {
            // Scan `${...}` interpolations so referenced variables aren't falsely flagged unused
            let mut rest = tok.text.as_str();
            while let Some(pos) = rest.find("${") {
                rest = &rest[pos + 2..];
                if let Some(end) = rest.find('}') {
                    let expr = &rest[..end];
                    for sub_tok in tokenize(expr) {
                        if sub_tok.kind == TokenKind::Identifier {
                            *ref_counts.entry(sub_tok.text).or_insert(0) += 1;
                        }
                    }
                    rest = &rest[end + 1..];
                } else {
                    break;
                }
            }
        }
    }

    // 5. Unused non-exported local variable / function hint diagnostics
    for sym in &symbols {
        if !sym.is_exported
            && !sym.name.starts_with('_')
            && matches!(sym.kind, SymbolKind::Variable | SymbolKind::Constant)
            && ref_counts.get(&sym.name).copied().unwrap_or(0) <= 1
        {
            diagnostics.push(Diagnostic {
                range: sym.selection_range,
                severity: Some(DiagnosticSeverity::Hint as u32),
                code: Some("TS6133".to_string()),
                source: Some("ts-lsp-rust".to_string()),
                message: format!(
                    "'{}' is declared but its value is never read.",
                    sym.name
                ),
            });
        }
    }

    // 6. Semantic tokens (exact 12-type / 6-modifier legend from typescript-language-server)
    let semantic_tokens = build_semantic_tokens(&tokens, &symbols, &declaration_positions);

    let parse_time_us = start_time.elapsed().as_micros() as u64;

    AnalysisResult {
        tokens,
        symbols,
        references,
        diagnostics,
        folding_ranges,
        semantic_tokens,
        inlay_hints,
        parse_time_us,
    }
}

fn record_symbol(
    symbols: &mut Vec<SymbolInfo>,
    declared_in_scope: &mut HashMap<(usize, String), Range>,
    diagnostics: &mut Vec<Diagnostic>,
    declaration_positions: &mut HashSet<(u32, u32)>,
    sym: SymbolInfo,
) {
    let key = (sym.scope_depth, sym.name.clone());
    if declared_in_scope.contains_key(&key) {
        diagnostics.push(Diagnostic {
            range: sym.selection_range,
            severity: Some(DiagnosticSeverity::Error as u32),
            code: Some("TS2451".to_string()),
            source: Some("ts-lsp-rust".to_string()),
            message: format!("Cannot redeclare block-scoped identifier '{}'.", sym.name),
        });
    } else {
        declared_in_scope.insert(key, sym.selection_range);
    }
    declaration_positions.insert((
        sym.selection_range.start.line,
        sym.selection_range.start.character,
    ));
    symbols.push(sym);
}

fn next_ident<'a>(tokens: &'a [Token], code_indices: &[usize], pos: usize) -> Option<&'a Token> {
    let idx = *code_indices.get(pos)?;
    let tok = &tokens[idx];
    if tok.kind == TokenKind::Identifier {
        Some(tok)
    } else {
        None
    }
}

fn find_preceding_jsdoc(tokens: &[Token], tok_idx: usize) -> Option<String> {
    let target_line = tokens[tok_idx].line;
    let mut k = tok_idx;
    while k > 0 {
        k -= 1;
        let prev = &tokens[k];
        if target_line.saturating_sub(prev.end_line) > 2 {
            break;
        }
        if prev.kind == TokenKind::DocComment {
            let cleaned = prev
                .text
                .trim_start_matches("/**")
                .trim_end_matches("*/")
                .lines()
                .map(|l| l.trim().trim_start_matches('*').trim())
                .filter(|l| !l.is_empty())
                .collect::<Vec<_>>()
                .join("\n");
            if !cleaned.is_empty() {
                return Some(cleaned);
            }
        }
        if !matches!(
            prev.kind,
            TokenKind::Keyword | TokenKind::LineComment | TokenKind::BlockComment
        ) {
            break;
        }
    }
    None
}

fn parse_fn_signature(
    tokens: &[Token],
    code_indices: &[usize],
    start_ci: usize,
) -> (Vec<String>, Option<String>, usize) {
    let mut ci = start_ci;
    // Skip optional generic `<T, U>`
    if ci < code_indices.len() && tokens[code_indices[ci]].text == "<" {
        let mut depth = 0;
        while ci < code_indices.len() {
            let t = &tokens[code_indices[ci]].text;
            if t == "<" {
                depth += 1;
            } else if t == ">" {
                depth -= 1;
                if depth == 0 {
                    ci += 1;
                    break;
                }
            }
            ci += 1;
        }
    }

    let mut params = Vec::new();
    if ci < code_indices.len() && tokens[code_indices[ci]].kind == TokenKind::LParen {
        ci += 1;
        let mut current = String::new();
        let mut paren_depth = 1;
        while ci < code_indices.len() && paren_depth > 0 {
            let tok = &tokens[code_indices[ci]];
            match tok.kind {
                TokenKind::LParen => {
                    paren_depth += 1;
                    current.push('(');
                }
                TokenKind::RParen => {
                    paren_depth -= 1;
                    if paren_depth == 0 {
                        if !current.trim().is_empty() {
                            params.push(current.trim().to_string());
                        }
                        ci += 1;
                        break;
                    }
                    current.push(')');
                }
                TokenKind::Comma if paren_depth == 1 => {
                    if !current.trim().is_empty() {
                        params.push(current.trim().to_string());
                    }
                    current.clear();
                }
                _ => {
                    if !current.is_empty()
                        && !matches!(tok.kind, TokenKind::Colon | TokenKind::Question | TokenKind::Dot)
                        && !current.ends_with('.')
                    {
                        current.push(' ');
                    }
                    current.push_str(&tok.text);
                }
            }
            ci += 1;
        }
    }

    let mut ret_type = None;
    if ci < code_indices.len() && tokens[code_indices[ci]].kind == TokenKind::Colon {
        ci += 1;
        let mut parts = Vec::new();
        while ci < code_indices.len() {
            let tok = &tokens[code_indices[ci]];
            if matches!(
                tok.kind,
                TokenKind::LBrace | TokenKind::Semicolon | TokenKind::Arrow
            ) {
                break;
            }
            parts.push(tok.text.as_str());
            ci += 1;
        }
        if !parts.is_empty() {
            ret_type = Some(parts.join(" "));
        }
    }

    (params, ret_type, ci)
}

fn collect_type_after(
    tokens: &[Token],
    code_indices: &[usize],
    start_ci: usize,
    trigger: &str,
) -> String {
    if start_ci >= code_indices.len() || tokens[code_indices[start_ci]].text != trigger {
        return String::new();
    }
    let mut ci = start_ci + 1;
    let mut parts = Vec::new();
    while ci < code_indices.len() {
        let tok = &tokens[code_indices[ci]];
        if tok.kind == TokenKind::Semicolon
            || (trigger == ":" && tok.text == "=")
            || tok.kind == TokenKind::LBrace
        {
            break;
        }
        parts.push(tok.text.as_str());
        ci += 1;
        if parts.len() >= 12 {
            break;
        }
    }
    parts.join(" ")
}

fn infer_initializer_type(
    tokens: &[Token],
    code_indices: &[usize],
    start_ci: usize,
) -> Option<String> {
    if start_ci >= code_indices.len() || tokens[code_indices[start_ci]].text != "=" {
        return None;
    }
    let val_tok = &tokens[*code_indices.get(start_ci + 1)?];
    match val_tok.kind {
        TokenKind::Number => Some("number".to_string()),
        TokenKind::StringLiteral | TokenKind::TemplateLiteral => Some("string".to_string()),
        TokenKind::Keyword if val_tok.text == "true" || val_tok.text == "false" => {
            Some("boolean".to_string())
        }
        TokenKind::LBracket => Some("unknown[]".to_string()),
        TokenKind::Keyword if val_tok.text == "new" => {
            let cls = next_ident(tokens, code_indices, start_ci + 2)?;
            Some(cls.text.clone())
        }
        _ => None,
    }
}

/// Encodes semantic tokens using the exact legend from `typescript-language-server`:
/// tokenTypes: [0:class, 1:enum, 2:interface, 3:namespace, 4:typeParameter, 5:type,
///              6:parameter, 7:variable, 8:enumMember, 9:property, 10:function, 11:member]
/// tokenModifiers: bit 0=declaration, 1=static, 2=async, 3=readonly, 4=defaultLibrary, 5=local
fn build_semantic_tokens(
    tokens: &[Token],
    symbols: &[SymbolInfo],
    declaration_positions: &HashSet<(u32, u32)>,
) -> Vec<u32> {
    let sym_map: HashMap<&str, &SymbolInfo> = symbols.iter().map(|s| (s.name.as_str(), s)).collect();
    let mut data = Vec::new();
    let mut prev_line: u32 = 0;
    let mut prev_col: u32 = 0;

    for tok in tokens {
        let (tok_type, mut mods): (u32, u32) = if tok.kind == TokenKind::TypeKeyword {
            (5, 1 << 4) // type + defaultLibrary
        } else if tok.kind == TokenKind::Identifier {
            if let Some(sym) = sym_map.get(tok.text.as_str()) {
                let t = match sym.kind {
                    SymbolKind::Class => 0,
                    SymbolKind::Enum => 1,
                    SymbolKind::Interface => 2,
                    SymbolKind::TypeParameter => 4,
                    SymbolKind::Function => 10,
                    SymbolKind::Method => 11,
                    SymbolKind::Property => 9,
                    _ => 7,
                };
                let mut m = 0u32;
                if sym.is_async {
                    m |= 1 << 2;
                }
                if sym.is_readonly {
                    m |= 1 << 3;
                }
                if sym.scope_depth > 0 {
                    m |= 1 << 5;
                }
                (t, m)
            } else {
                continue;
            }
        } else {
            continue;
        };

        if declaration_positions.contains(&(tok.line, tok.col_utf16)) {
            mods |= 1 << 0; // declaration
        }

        let length = tok.end_col_utf16.saturating_sub(tok.col_utf16);
        if length == 0 {
            continue;
        }
        let delta_line = tok.line.saturating_sub(prev_line);
        let delta_start = if delta_line == 0 {
            tok.col_utf16.saturating_sub(prev_col)
        } else {
            tok.col_utf16
        };
        data.extend_from_slice(&[delta_line, delta_start, length, tok_type, mods]);
        prev_line = tok.line;
        prev_col = tok.col_utf16;
    }

    data
}

/// Lightweight deterministic TypeScript formatter (indentation + trailing whitespace cleanup).
pub fn format_typescript(source: &str, tab_size: usize) -> String {
    let mut out = String::with_capacity(source.len());
    let mut indent: usize = 0;
    let indent_unit = " ".repeat(tab_size.max(2));

    for raw_line in source.lines() {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() {
            out.push('\n');
            continue;
        }
        if trimmed.starts_with('}') || trimmed.starts_with(']') || trimmed.starts_with(')') {
            indent = indent.saturating_sub(1);
        }
        for _ in 0..indent {
            out.push_str(&indent_unit);
        }
        out.push_str(trimmed);
        out.push('\n');

        let opens = trimmed.chars().filter(|&c| c == '{').count();
        let closes = trimmed.chars().filter(|&c| c == '}').count();
        if opens > closes {
            indent += opens - closes;
        } else if closes > opens && !trimmed.starts_with('}') {
            indent = indent.saturating_sub(closes - opens);
        }
    }
    out
}
