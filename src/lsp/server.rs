//! Core LSP 3.18 server state machine & dispatcher.
//! Runs identically over `--stdio` (for VS Code / Neovim / Helix / Zed) and in-process (for Desktop Studio).

use std::collections::HashMap;
use std::io::{self, BufReader, BufWriter};
use std::time::Instant;

use serde_json::{json, Value};

use crate::analyzer::lexer::{TS_BUILTIN_TYPES, TS_KEYWORDS};
use crate::analyzer::parser::format_typescript;
use crate::lsp::documents::DocumentStore;
use crate::lsp::protocol::{
    CompletionItem, DocumentSymbol, JsonRpcMessage, Location, Position, Range, TextEdit, COMMANDS,
    COMPLETION_TRIGGER_CHARS, DISABLED_SCHEMES, SEMANTIC_TOKEN_MODIFIERS, SEMANTIC_TOKEN_TYPES,
    SERVER_NAME, SERVER_VERSION, SIGNATURE_RETRIGGER_CHARS, SIGNATURE_TRIGGER_CHARS,
};
use crate::lsp::transport::{read_message, write_message, TransportError};

#[derive(Debug, Clone)]
pub struct WireLogEntry {
    pub seq: usize,
    pub direction: &'static str, // "Client -> Server" | "Server -> Client"
    pub method: String,
    pub payload_json: String,
    pub latency_us: u64,
}

pub struct LspServer {
    pub documents: DocumentStore,
    pub initialized: bool,
    pub shutdown_requested: bool,
    pub log_level: u8,
    pub wire_log: Vec<WireLogEntry>,
    seq_counter: usize,
}

impl Default for LspServer {
    fn default() -> Self {
        Self::new(2)
    }
}

impl LspServer {
    pub fn new(log_level: u8) -> Self {
        Self {
            documents: DocumentStore::default(),
            initialized: false,
            shutdown_requested: false,
            log_level,
            wire_log: Vec::new(),
            seq_counter: 0,
        }
    }

    /// Runs the standard LSP JSON-RPC 2.0 loop over stdin/stdout (`--stdio`).
    pub fn run_stdio(&mut self) -> Result<(), TransportError> {
        let stdin = io::stdin();
        let stdout = io::stdout();
        let mut reader = BufReader::new(stdin.lock());
        let mut writer = BufWriter::new(stdout.lock());

        while let Some(msg) = read_message(&mut reader)? {
            let is_exit = msg.method.as_deref() == Some("exit");
            let responses = self.handle_message(msg);
            for resp in responses {
                write_message(&mut writer, &resp)?;
            }
            if is_exit {
                break;
            }
        }
        Ok(())
    }

    fn record_wire(&mut self, direction: &'static str, method: &str, msg: &JsonRpcMessage, latency_us: u64) {
        self.seq_counter += 1;
        let payload_json = serde_json::to_string_pretty(msg).unwrap_or_default();
        self.wire_log.push(WireLogEntry {
            seq: self.seq_counter,
            direction,
            method: method.to_string(),
            payload_json,
            latency_us,
        });
        if self.wire_log.len() > 80 {
            self.wire_log.remove(0);
        }
    }

    /// Processes one incoming JSON-RPC request or notification and returns all outgoing messages.
    pub fn handle_message(&mut self, msg: JsonRpcMessage) -> Vec<JsonRpcMessage> {
        let started = Instant::now();
        let method = msg.method.clone().unwrap_or_else(|| "<response>".to_string());
        self.record_wire("Client -> Server", &method, &msg, 0);

        let mut outgoing = Vec::new();
        let params = msg.params.unwrap_or(Value::Null);

        match method.as_str() {
            "initialize" => {
                self.initialized = true;
                let result = self.build_initialize_result();
                if let Some(id) = msg.id {
                    outgoing.push(JsonRpcMessage::response(id, result));
                }
            }
            "initialized" => {
                outgoing.push(JsonRpcMessage::notification(
                    "$/typescriptVersion",
                    json!({
                        "version": "6.0.3-rust-native",
                        "source": "ts-lsp-rust"
                    }),
                ));
            }
            "shutdown" => {
                self.shutdown_requested = true;
                if let Some(id) = msg.id {
                    outgoing.push(JsonRpcMessage::response(id, Value::Null));
                }
            }
            "exit" => {}
            "textDocument/didOpen" => {
                if let Some(td) = params.get("textDocument") {
                    let uri = td.get("uri").and_then(Value::as_str).unwrap_or_default().to_string();
                    if !is_disabled_scheme(&uri) {
                        let lang = td
                            .get("languageId")
                            .and_then(Value::as_str)
                            .unwrap_or("typescript")
                            .to_string();
                        let version = td.get("version").and_then(Value::as_i64).unwrap_or(1) as i32;
                        let text = td.get("text").and_then(Value::as_str).unwrap_or_default().to_string();
                        self.documents.open(uri.clone(), lang, version, text);
                        if let Some(diag_notif) = self.publish_diagnostics_for(&uri) {
                            outgoing.push(diag_notif);
                        }
                    }
                }
            }
            "textDocument/didChange" => {
                if let Some(uri) = params
                    .get("textDocument")
                    .and_then(|td| td.get("uri"))
                    .and_then(Value::as_str)
                {
                    let version = params
                        .get("textDocument")
                        .and_then(|td| td.get("version"))
                        .and_then(Value::as_i64)
                        .unwrap_or(1) as i32;
                    if let Some(changes) = params.get("contentChanges").and_then(Value::as_array) {
                        if let Some(doc) = self.documents.get_mut(uri) {
                            doc.version = version;
                            for change in changes {
                                let new_text = change
                                    .get("text")
                                    .and_then(Value::as_str)
                                    .unwrap_or_default();
                                if let Some(range_val) = change.get("range") {
                                    if let Ok(range) = serde_json::from_value::<Range>(range_val.clone()) {
                                        doc.apply_incremental_change(range, new_text);
                                    }
                                } else {
                                    doc.text = new_text.to_string();
                                }
                            }
                            doc.reanalyze();
                        }
                    }
                    if let Some(diag_notif) = self.publish_diagnostics_for(uri) {
                        outgoing.push(diag_notif);
                    }
                }
            }
            "textDocument/didSave" => {
                if let Some(uri) = params
                    .get("textDocument")
                    .and_then(|td| td.get("uri"))
                    .and_then(Value::as_str)
                {
                    if let Some(diag_notif) = self.publish_diagnostics_for(uri) {
                        outgoing.push(diag_notif);
                    }
                }
            }
            "textDocument/didClose" => {
                if let Some(uri) = params
                    .get("textDocument")
                    .and_then(|td| td.get("uri"))
                    .and_then(Value::as_str)
                {
                    self.documents.close(uri);
                    outgoing.push(JsonRpcMessage::notification(
                        "textDocument/publishDiagnostics",
                        json!({ "uri": uri, "diagnostics": [] }),
                    ));
                }
            }
            "textDocument/hover" => {
                if let Some(id) = msg.id {
                    let result = self.handle_hover(&params);
                    outgoing.push(JsonRpcMessage::response(id, result));
                }
            }
            "textDocument/definition"
            | "textDocument/typeDefinition"
            | "textDocument/implementation" => {
                if let Some(id) = msg.id {
                    let result = self.handle_definition(&params);
                    outgoing.push(JsonRpcMessage::response(id, result));
                }
            }
            "textDocument/references" | "textDocument/documentHighlight" => {
                if let Some(id) = msg.id {
                    let result = self.handle_references(&params, method == "textDocument/documentHighlight");
                    outgoing.push(JsonRpcMessage::response(id, result));
                }
            }
            "textDocument/documentSymbol" => {
                if let Some(id) = msg.id {
                    let result = self.handle_document_symbols(&params);
                    outgoing.push(JsonRpcMessage::response(id, result));
                }
            }
            "workspace/symbol" => {
                if let Some(id) = msg.id {
                    let result = self.handle_workspace_symbols(&params);
                    outgoing.push(JsonRpcMessage::response(id, result));
                }
            }
            "textDocument/completion" => {
                if let Some(id) = msg.id {
                    let result = self.handle_completion(&params);
                    outgoing.push(JsonRpcMessage::response(id, result));
                }
            }
            "completionItem/resolve" => {
                if let Some(id) = msg.id {
                    outgoing.push(JsonRpcMessage::response(id, params));
                }
            }
            "textDocument/signatureHelp" => {
                if let Some(id) = msg.id {
                    let result = self.handle_signature_help(&params);
                    outgoing.push(JsonRpcMessage::response(id, result));
                }
            }
            "textDocument/prepareRename" => {
                if let Some(id) = msg.id {
                    let result = self.handle_prepare_rename(&params);
                    outgoing.push(JsonRpcMessage::response(id, result));
                }
            }
            "textDocument/rename" => {
                if let Some(id) = msg.id {
                    let result = self.handle_rename(&params);
                    outgoing.push(JsonRpcMessage::response(id, result));
                }
            }
            "textDocument/formatting" | "textDocument/rangeFormatting" => {
                if let Some(id) = msg.id {
                    let result = self.handle_formatting(&params);
                    outgoing.push(JsonRpcMessage::response(id, result));
                }
            }
            "textDocument/foldingRange" => {
                if let Some(id) = msg.id {
                    let result = self.handle_folding_ranges(&params);
                    outgoing.push(JsonRpcMessage::response(id, result));
                }
            }
            "textDocument/semanticTokens/full" => {
                if let Some(id) = msg.id {
                    let result = self.handle_semantic_tokens(&params);
                    outgoing.push(JsonRpcMessage::response(id, result));
                }
            }
            "textDocument/inlayHint" => {
                if let Some(id) = msg.id {
                    let result = self.handle_inlay_hints(&params);
                    outgoing.push(JsonRpcMessage::response(id, result));
                }
            }
            "textDocument/codeAction" => {
                if let Some(id) = msg.id {
                    let result = self.handle_code_actions(&params);
                    outgoing.push(JsonRpcMessage::response(id, result));
                }
            }
            "textDocument/prepareCallHierarchy" => {
                if let Some(id) = msg.id {
                    let result = self.handle_prepare_call_hierarchy(&params);
                    outgoing.push(JsonRpcMessage::response(id, result));
                }
            }
            "workspace/executeCommand" => {
                if let Some(id) = msg.id {
                    outgoing.push(JsonRpcMessage::response(id, json!({ "ok": true })));
                }
            }
            _ => {
                if let Some(id) = msg.id {
                    outgoing.push(JsonRpcMessage::error_response(
                        id,
                        -32601,
                        format!("Method not found: {}", method),
                    ));
                }
            }
        }

        let latency = started.elapsed().as_micros() as u64;
        for resp in &outgoing {
            let resp_method = resp
                .method
                .as_deref()
                .unwrap_or(method.as_str())
                .to_string();
            self.record_wire("Server -> Client", &resp_method, resp, latency);
        }
        outgoing
    }

    fn build_initialize_result(&self) -> Value {
        json!({
            "serverInfo": {
                "name": SERVER_NAME,
                "version": SERVER_VERSION
            },
            "capabilities": {
                "textDocumentSync": 2,
                "completionProvider": {
                    "triggerCharacters": COMPLETION_TRIGGER_CHARS,
                    "resolveProvider": true
                },
                "hoverProvider": true,
                "signatureHelpProvider": {
                    "triggerCharacters": SIGNATURE_TRIGGER_CHARS,
                    "retriggerCharacters": SIGNATURE_RETRIGGER_CHARS
                },
                "definitionProvider": true,
                "typeDefinitionProvider": true,
                "implementationProvider": true,
                "referencesProvider": true,
                "documentHighlightProvider": true,
                "documentSymbolProvider": true,
                "workspaceSymbolProvider": true,
                "codeActionProvider": {
                    "codeActionKinds": [
                        "quickfix",
                        "refactor",
                        "source.organizeImports.ts",
                        "source.removeUnusedImports.ts",
                        "source.sortImports.ts"
                    ],
                    "resolveProvider": false
                },
                "documentFormattingProvider": true,
                "documentRangeFormattingProvider": true,
                "renameProvider": {
                    "prepareProvider": true
                },
                "foldingRangeProvider": true,
                "inlayHintProvider": true,
                "callHierarchyProvider": true,
                "linkedEditingRangeProvider": false,
                "executeCommandProvider": {
                    "commands": COMMANDS
                },
                "semanticTokensProvider": {
                    "legend": {
                        "tokenTypes": SEMANTIC_TOKEN_TYPES,
                        "tokenModifiers": SEMANTIC_TOKEN_MODIFIERS
                    },
                    "full": true,
                    "range": false
                },
                "workspace": {
                    "fileOperations": {
                        "willRename": {
                            "filters": [
                                {
                                    "scheme": "file",
                                    "pattern": {
                                        "glob": "**/*.{ts,js,jsx,tsx,mjs,mts,cjs,cts}",
                                        "matches": "file"
                                    }
                                },
                                {
                                    "scheme": "file",
                                    "pattern": {
                                        "glob": "**",
                                        "matches": "folder"
                                    }
                                }
                            ]
                        }
                    }
                }
            }
        })
    }

    fn publish_diagnostics_for(&self, uri: &str) -> Option<JsonRpcMessage> {
        let doc = self.documents.get(uri)?;
        Some(JsonRpcMessage::notification(
            "textDocument/publishDiagnostics",
            json!({
                "uri": uri,
                "version": doc.version,
                "diagnostics": doc.analysis.diagnostics
            }),
        ))
    }

    fn extract_uri_pos(params: &Value) -> Option<(&str, Position)> {
        let uri = params.get("textDocument")?.get("uri")?.as_str()?;
        let pos: Position = serde_json::from_value(params.get("position")?.clone()).ok()?;
        Some((uri, pos))
    }

    fn handle_hover(&self, params: &Value) -> Value {
        let Some((uri, pos)) = Self::extract_uri_pos(params) else {
            return Value::Null;
        };
        let Some(doc) = self.documents.get(uri) else {
            return Value::Null;
        };
        let Some(sym) = doc.analysis.symbol_at(pos) else {
            return Value::Null;
        };
        let mut md = format!("```typescript\n{}\n```", sym.detail);
        if let Some(ref docs) = sym.documentation {
            md.push_str("\n\n");
            md.push_str(docs);
        }
        json!({
            "contents": {
                "kind": "markdown",
                "value": md
            },
            "range": sym.selection_range
        })
    }

    fn handle_definition(&self, params: &Value) -> Value {
        let Some((uri, pos)) = Self::extract_uri_pos(params) else {
            return Value::Null;
        };
        let Some(doc) = self.documents.get(uri) else {
            return Value::Null;
        };
        let Some(sym) = doc.analysis.symbol_at(pos) else {
            return Value::Null;
        };
        json!(Location {
            uri: uri.to_string(),
            range: sym.selection_range
        })
    }

    fn handle_references(&self, params: &Value, is_highlight: bool) -> Value {
        let Some((uri, pos)) = Self::extract_uri_pos(params) else {
            return json!([]);
        };
        let Some(doc) = self.documents.get(uri) else {
            return json!([]);
        };
        let Some(sym) = doc.analysis.symbol_at(pos) else {
            return json!([]);
        };
        let refs = doc.analysis.references_for(&sym.name);
        if is_highlight {
            let highlights: Vec<Value> = refs
                .into_iter()
                .map(|r| {
                    json!({
                        "range": r.range,
                        "kind": if r.is_declaration { 3 } else { 2 }
                    })
                })
                .collect();
            json!(highlights)
        } else {
            let locs: Vec<Location> = refs
                .into_iter()
                .map(|r| Location {
                    uri: uri.to_string(),
                    range: r.range,
                })
                .collect();
            json!(locs)
        }
    }

    fn handle_document_symbols(&self, params: &Value) -> Value {
        let Some(uri) = params
            .get("textDocument")
            .and_then(|td| td.get("uri"))
            .and_then(Value::as_str)
        else {
            return json!([]);
        };
        let Some(doc) = self.documents.get(uri) else {
            return json!([]);
        };
        let items: Vec<DocumentSymbol> = doc
            .analysis
            .symbols
            .iter()
            .map(|s| DocumentSymbol {
                name: s.name.clone(),
                detail: Some(s.detail.clone()),
                kind: s.kind as u32,
                range: s.range,
                selection_range: s.selection_range,
            })
            .collect();
        json!(items)
    }

    fn handle_workspace_symbols(&self, params: &Value) -> Value {
        let query = params
            .get("query")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_lowercase();
        let mut results = Vec::new();
        for (uri, doc) in self.documents.iter() {
            for sym in &doc.analysis.symbols {
                if query.is_empty() || sym.name.to_lowercase().contains(&query) {
                    results.push(json!({
                        "name": sym.name,
                        "kind": sym.kind as u32,
                        "location": Location {
                            uri: uri.clone(),
                            range: sym.selection_range
                        }
                    }));
                }
            }
        }
        json!(results)
    }

    fn handle_completion(&self, params: &Value) -> Value {
        let Some((uri, pos)) = Self::extract_uri_pos(params) else {
            return json!([]);
        };
        let Some(doc) = self.documents.get(uri) else {
            return json!([]);
        };
        let prefix = doc.word_prefix_at(pos).to_lowercase();
        let mut items: Vec<CompletionItem> = Vec::new();

        for sym in &doc.analysis.symbols {
            if prefix.is_empty() || sym.name.to_lowercase().starts_with(&prefix) {
                items.push(CompletionItem {
                    label: sym.name.clone(),
                    kind: sym.kind.completion_kind(),
                    detail: Some(sym.detail.clone()),
                    documentation: sym.documentation.clone(),
                    insert_text: Some(sym.name.clone()),
                });
            }
        }
        for &ty in TS_BUILTIN_TYPES {
            if prefix.is_empty() || ty.to_lowercase().starts_with(&prefix) {
                items.push(CompletionItem {
                    label: ty.to_string(),
                    kind: 25,
                    detail: Some("TypeScript built-in type".to_string()),
                    documentation: None,
                    insert_text: Some(ty.to_string()),
                });
            }
        }
        for &kw in TS_KEYWORDS {
            if !prefix.is_empty() && kw.starts_with(&prefix) {
                items.push(CompletionItem {
                    label: kw.to_string(),
                    kind: 14,
                    detail: Some("TypeScript keyword".to_string()),
                    documentation: None,
                    insert_text: Some(kw.to_string()),
                });
            }
        }
        json!({
            "isIncomplete": false,
            "items": items
        })
    }

    fn handle_signature_help(&self, params: &Value) -> Value {
        let Some((uri, pos)) = Self::extract_uri_pos(params) else {
            return Value::Null;
        };
        let Some(doc) = self.documents.get(uri) else {
            return Value::Null;
        };
        // Look at line text before cursor to find `fnName(`
        let line_text = doc.text.lines().nth(pos.line as usize).unwrap_or_default();
        let prefix = &line_text[..line_text.len().min(pos.character as usize)];
        let Some(open_paren) = prefix.rfind('(') else {
            return Value::Null;
        };
        let before_paren = prefix[..open_paren].trim_end();
        let fn_name = before_paren
            .rsplit(|c: char| !(c.is_alphanumeric() || c == '_' || c == '$'))
            .next()
            .unwrap_or_default();
        let active_param = prefix[open_paren + 1..].matches(',').count() as u32;

        let Some(sym) = doc.analysis.symbols.iter().find(|s| s.name == fn_name) else {
            return Value::Null;
        };
        let is_variadic = sym
            .params
            .last()
            .map(|p| p.trim_start().starts_with("..."))
            .unwrap_or(false);
        let clamped_active_param = if is_variadic && !sym.params.is_empty() {
            active_param.min((sym.params.len() - 1) as u32)
        } else {
            active_param
        };
        let parameters: Vec<Value> = sym.params.iter().map(|p| json!({ "label": p })).collect();
        json!({
            "signatures": [{
                "label": sym.detail,
                "documentation": sym.documentation,
                "parameters": parameters
            }],
            "activeSignature": 0,
            "activeParameter": clamped_active_param
        })
    }

    fn handle_prepare_rename(&self, params: &Value) -> Value {
        let Some((uri, pos)) = Self::extract_uri_pos(params) else {
            return Value::Null;
        };
        let Some(doc) = self.documents.get(uri) else {
            return Value::Null;
        };
        let Some(sym) = doc.analysis.symbol_at(pos) else {
            return Value::Null;
        };
        json!({
            "range": sym.selection_range,
            "placeholder": sym.name
        })
    }

    fn handle_rename(&self, params: &Value) -> Value {
        let Some((uri, pos)) = Self::extract_uri_pos(params) else {
            return Value::Null;
        };
        let Some(new_name) = params.get("newName").and_then(Value::as_str) else {
            return Value::Null;
        };
        let Some(doc) = self.documents.get(uri) else {
            return Value::Null;
        };
        let Some(sym) = doc.analysis.symbol_at(pos) else {
            return Value::Null;
        };
        let edits: Vec<TextEdit> = doc
            .analysis
            .references_for(&sym.name)
            .into_iter()
            .map(|r| TextEdit {
                range: r.range,
                new_text: new_name.to_string(),
            })
            .collect();
        let mut changes = HashMap::new();
        changes.insert(uri.to_string(), edits);
        json!({ "changes": changes })
    }

    fn handle_formatting(&self, params: &Value) -> Value {
        let Some(uri) = params
            .get("textDocument")
            .and_then(|td| td.get("uri"))
            .and_then(Value::as_str)
        else {
            return json!([]);
        };
        let tab_size = params
            .get("options")
            .and_then(|o| o.get("tabSize"))
            .and_then(Value::as_u64)
            .unwrap_or(2) as usize;
        let Some(doc) = self.documents.get(uri) else {
            return json!([]);
        };
        let formatted = format_typescript(&doc.text, tab_size);
        json!([TextEdit {
            range: doc.full_range(),
            new_text: formatted
        }])
    }

    fn handle_folding_ranges(&self, params: &Value) -> Value {
        let Some(uri) = params
            .get("textDocument")
            .and_then(|td| td.get("uri"))
            .and_then(Value::as_str)
        else {
            return json!([]);
        };
        let Some(doc) = self.documents.get(uri) else {
            return json!([]);
        };
        json!(doc.analysis.folding_ranges)
    }

    fn handle_semantic_tokens(&self, params: &Value) -> Value {
        let Some(uri) = params
            .get("textDocument")
            .and_then(|td| td.get("uri"))
            .and_then(Value::as_str)
        else {
            return json!({ "data": [] });
        };
        let Some(doc) = self.documents.get(uri) else {
            return json!({ "data": [] });
        };
        json!({ "data": doc.analysis.semantic_tokens })
    }

    fn handle_inlay_hints(&self, params: &Value) -> Value {
        let Some(uri) = params
            .get("textDocument")
            .and_then(|td| td.get("uri"))
            .and_then(Value::as_str)
        else {
            return json!([]);
        };
        let Some(doc) = self.documents.get(uri) else {
            return json!([]);
        };
        json!(doc.analysis.inlay_hints)
    }

    fn handle_code_actions(&self, params: &Value) -> Value {
        let Some(uri) = params
            .get("textDocument")
            .and_then(|td| td.get("uri"))
            .and_then(Value::as_str)
        else {
            return json!([]);
        };
        let Some(doc) = self.documents.get(uri) else {
            return json!([]);
        };
        let mut actions = Vec::new();
        for diag in &doc.analysis.diagnostics {
            if diag.code.as_deref() == Some("TS7006") {
                actions.push(json!({
                    "title": "Replace 'any' with 'unknown'",
                    "kind": "quickfix",
                    "edit": {
                        "changes": {
                            uri: [{
                                "range": diag.range,
                                "newText": "unknown"
                            }]
                        }
                    }
                }));
            } else if diag.code.as_deref() == Some("TS6133") {
                actions.push(json!({
                    "title": "Prefix unused identifier with '_'",
                    "kind": "quickfix",
                    "edit": {
                        "changes": {
                            uri: [{
                                "range": Range {
                                    start: diag.range.start,
                                    end: diag.range.start
                                },
                                "newText": "_"
                            }]
                        }
                    }
                }));
            }
        }
        json!(actions)
    }

    fn handle_prepare_call_hierarchy(&self, params: &Value) -> Value {
        let Some((uri, pos)) = Self::extract_uri_pos(params) else {
            return json!([]);
        };
        let Some(doc) = self.documents.get(uri) else {
            return json!([]);
        };
        let Some(sym) = doc.analysis.symbol_at(pos) else {
            return json!([]);
        };
        json!([{
            "name": sym.name,
            "kind": sym.kind as u32,
            "detail": sym.detail,
            "uri": uri,
            "range": sym.range,
            "selectionRange": sym.selection_range
        }])
    }
}

fn is_disabled_scheme(uri: &str) -> bool {
    if let Some((scheme, _)) = uri.split_once(':') {
        return DISABLED_SCHEMES.contains(&scheme);
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initialize_and_hover_and_diagnostics_work_end_to_end() {
        let mut server = LspServer::default();
        let init_resp = server.handle_message(JsonRpcMessage {
            jsonrpc: "2.0".to_string(),
            id: Some(json!(1)),
            method: Some("initialize".to_string()),
            params: Some(json!({})),
            result: None,
            error: None,
        });
        assert_eq!(init_resp.len(), 1);
        assert!(init_resp[0].result.as_ref().unwrap()["capabilities"]["hoverProvider"] == true);

        let sample = "/** Greets a user */\nexport function greet(name: string): string {\n  const unused = 42;\n  return `Hi ${name}`;\n}\n";
        let open_resps = server.handle_message(JsonRpcMessage::notification(
            "textDocument/didOpen",
            json!({
                "textDocument": {
                    "uri": "file:///demo.ts",
                    "languageId": "typescript",
                    "version": 1,
                    "text": sample
                }
            }),
        ));
        assert_eq!(open_resps.len(), 1);
        let diags = open_resps[0].params.as_ref().unwrap()["diagnostics"]
            .as_array()
            .unwrap();
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0]["code"], "TS6133");

        let hover_resps = server.handle_message(JsonRpcMessage {
            jsonrpc: "2.0".to_string(),
            id: Some(json!(2)),
            method: Some("textDocument/hover".to_string()),
            params: Some(json!({
                "textDocument": { "uri": "file:///demo.ts" },
                "position": { "line": 1, "character": 17 }
            })),
            result: None,
            error: None,
        });
        let hover_val = hover_resps[0].result.as_ref().unwrap()["contents"]["value"]
            .as_str()
            .unwrap();
        assert!(hover_val.contains("function greet(name: string): string"));
        assert!(hover_val.contains("Greets a user"));
    }
}
