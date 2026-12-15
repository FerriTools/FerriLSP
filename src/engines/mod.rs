//! Shared `LanguageEngine` trait + generic LSP 3.18 JSON-RPC 2.0 server for all cloned LSPs.

pub mod bash;
pub mod css;
pub mod dockerfile;
pub mod eslint;
pub mod html;
pub mod json;
pub mod laravel;
pub mod markdown;
pub mod sql;
pub mod tailwind;
pub mod xml;

use std::collections::HashMap;
use std::io::{self, BufReader, BufWriter};
use std::time::Instant;

use serde_json::{json, Value};

use crate::lsp::documents::position_to_byte_offset;
use crate::lsp::protocol::{
    CompletionItem, Diagnostic, DocumentSymbol, FoldingRange, JsonRpcMessage, Location, Position,
    Range, SymbolKind, TextEdit,
};
use crate::lsp::server::WireLogEntry;
use crate::lsp::transport::{read_message, write_message, TransportError};

#[derive(Debug, Clone)]
pub struct EngineSymbol {
    pub name: String,
    pub detail: String,
    pub kind: SymbolKind,
    pub range: Range,
    pub selection_range: Range,
    pub documentation: Option<String>,
}

#[derive(Debug, Clone)]
pub struct QuickFixSpec {
    pub code: String,
    pub title: String,
    pub range: Range,
    pub new_text: String,
}

#[derive(Debug, Clone, Default)]
pub struct EngineAnalysis {
    pub symbols: Vec<EngineSymbol>,
    pub diagnostics: Vec<Diagnostic>,
    pub folding_ranges: Vec<FoldingRange>,
    pub quick_fixes: Vec<QuickFixSpec>,
    pub parse_time_us: u64,
}

pub trait LanguageEngine: Default {
    fn server_name(&self) -> &'static str;
    fn server_version(&self) -> &'static str;
    fn completion_triggers(&self) -> &'static [&'static str];
    fn analyze(&self, text: &str) -> EngineAnalysis;
    fn hover(&self, text: &str, analysis: &EngineAnalysis, pos: Position) -> Option<String>;
    fn definition(&self, uri: &str, text: &str, analysis: &EngineAnalysis, pos: Position) -> Option<Location>;
    fn completions(&self, text: &str, analysis: &EngineAnalysis, pos: Position) -> Vec<CompletionItem>;
    fn format(&self, text: &str, tab_size: usize) -> String;
}

#[derive(Debug, Clone)]
pub struct EngineDocument {
    pub version: i32,
    pub text: String,
    pub analysis: EngineAnalysis,
}

impl EngineDocument {
    pub fn full_range(&self) -> Range {
        let lines: Vec<&str> = self.text.split('\n').collect();
        let last_line = lines.len().saturating_sub(1) as u32;
        let last_col = lines
            .last()
            .map(|l| l.encode_utf16().count() as u32)
            .unwrap_or(0);
        Range {
            start: Position {
                line: 0,
                character: 0,
            },
            end: Position {
                line: last_line,
                character: last_col,
            },
        }
    }

    pub fn apply_incremental_change(&mut self, range: Range, new_text: &str) {
        let start = position_to_byte_offset(&self.text, range.start);
        let end = position_to_byte_offset(&self.text, range.end);
        if start <= end && end <= self.text.len() {
            self.text.replace_range(start..end, new_text);
        }
    }
}

pub struct GenericLspServer<E: LanguageEngine> {
    pub engine: E,
    pub documents: HashMap<String, EngineDocument>,
    pub initialized: bool,
    pub shutdown_requested: bool,
    pub wire_log: Vec<WireLogEntry>,
    seq_counter: usize,
}

impl<E: LanguageEngine> Default for GenericLspServer<E> {
    fn default() -> Self {
        Self::new()
    }
}

impl<E: LanguageEngine> GenericLspServer<E> {
    pub fn new() -> Self {
        Self {
            engine: E::default(),
            documents: HashMap::new(),
            initialized: false,
            shutdown_requested: false,
            wire_log: Vec::new(),
            seq_counter: 0,
        }
    }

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
        if self.wire_log.len() > 60 {
            self.wire_log.remove(0);
        }
    }

    pub fn handle_message(&mut self, msg: JsonRpcMessage) -> Vec<JsonRpcMessage> {
        let started = Instant::now();
        let method = msg.method.clone().unwrap_or_else(|| "<response>".to_string());
        self.record_wire("Client -> Server", &method, &msg, 0);

        let mut outgoing = Vec::new();
        let params = msg.params.unwrap_or(Value::Null);

        match method.as_str() {
            "initialize" => {
                self.initialized = true;
                if let Some(id) = msg.id {
                    outgoing.push(JsonRpcMessage::response(
                        id,
                        json!({
                            "serverInfo": {
                                "name": self.engine.server_name(),
                                "version": self.engine.server_version()
                            },
                            "capabilities": {
                                "textDocumentSync": 2,
                                "completionProvider": {
                                    "triggerCharacters": self.engine.completion_triggers(),
                                    "resolveProvider": false
                                },
                                "hoverProvider": true,
                                "definitionProvider": true,
                                "documentSymbolProvider": true,
                                "documentFormattingProvider": true,
                                "foldingRangeProvider": true,
                                "codeActionProvider": true
                            }
                        }),
                    ));
                }
            }
            "initialized" | "exit" => {}
            "shutdown" => {
                self.shutdown_requested = true;
                if let Some(id) = msg.id {
                    outgoing.push(JsonRpcMessage::response(id, Value::Null));
                }
            }
            "textDocument/didOpen" => {
                if let Some(td) = params.get("textDocument") {
                    let uri = td.get("uri").and_then(Value::as_str).unwrap_or_default().to_string();
                    let version = td.get("version").and_then(Value::as_i64).unwrap_or(1) as i32;
                    let text = td.get("text").and_then(Value::as_str).unwrap_or_default().to_string();
                    let analysis = self.engine.analyze(&text);
                    self.documents.insert(uri.clone(), EngineDocument { version, text, analysis });
                    if let Some(diag) = self.publish_diagnostics_for(&uri) {
                        outgoing.push(diag);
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
                            doc.analysis = self.engine.analyze(&doc.text);
                        }
                    }
                    if let Some(diag) = self.publish_diagnostics_for(uri) {
                        outgoing.push(diag);
                    }
                }
            }
            "textDocument/didSave" => {
                if let Some(uri) = params
                    .get("textDocument")
                    .and_then(|td| td.get("uri"))
                    .and_then(Value::as_str)
                {
                    if let Some(diag) = self.publish_diagnostics_for(uri) {
                        outgoing.push(diag);
                    }
                }
            }
            "textDocument/didClose" => {
                if let Some(uri) = params
                    .get("textDocument")
                    .and_then(|td| td.get("uri"))
                    .and_then(Value::as_str)
                {
                    self.documents.remove(uri);
                    outgoing.push(JsonRpcMessage::notification(
                        "textDocument/publishDiagnostics",
                        json!({ "uri": uri, "diagnostics": [] }),
                    ));
                }
            }
            "textDocument/hover" => {
                if let Some(id) = msg.id {
                    let result = Self::extract_uri_pos(&params)
                        .and_then(|(uri, pos)| {
                            let doc = self.documents.get(uri)?;
                            let md = self.engine.hover(&doc.text, &doc.analysis, pos)?;
                            Some(json!({ "contents": { "kind": "markdown", "value": md } }))
                        })
                        .unwrap_or(Value::Null);
                    outgoing.push(JsonRpcMessage::response(id, result));
                }
            }
            "textDocument/definition" => {
                if let Some(id) = msg.id {
                    let result = Self::extract_uri_pos(&params)
                        .and_then(|(uri, pos)| {
                            let doc = self.documents.get(uri)?;
                            let loc = self.engine.definition(uri, &doc.text, &doc.analysis, pos)?;
                            Some(json!(loc))
                        })
                        .unwrap_or(Value::Null);
                    outgoing.push(JsonRpcMessage::response(id, result));
                }
            }
            "textDocument/documentSymbol" => {
                if let Some(id) = msg.id {
                    let result = params
                        .get("textDocument")
                        .and_then(|td| td.get("uri"))
                        .and_then(Value::as_str)
                        .and_then(|uri| self.documents.get(uri))
                        .map(|doc| {
                            let syms: Vec<DocumentSymbol> = doc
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
                            json!(syms)
                        })
                        .unwrap_or_else(|| json!([]));
                    outgoing.push(JsonRpcMessage::response(id, result));
                }
            }
            "textDocument/completion" => {
                if let Some(id) = msg.id {
                    let items = Self::extract_uri_pos(&params)
                        .and_then(|(uri, pos)| {
                            let doc = self.documents.get(uri)?;
                            Some(self.engine.completions(&doc.text, &doc.analysis, pos))
                        })
                        .unwrap_or_default();
                    outgoing.push(JsonRpcMessage::response(
                        id,
                        json!({ "isIncomplete": false, "items": items }),
                    ));
                }
            }
            "textDocument/formatting" => {
                if let Some(id) = msg.id {
                    let tab_size = params
                        .get("options")
                        .and_then(|o| o.get("tabSize"))
                        .and_then(Value::as_u64)
                        .unwrap_or(2) as usize;
                    let result = params
                        .get("textDocument")
                        .and_then(|td| td.get("uri"))
                        .and_then(Value::as_str)
                        .and_then(|uri| self.documents.get(uri))
                        .map(|doc| {
                            let formatted = self.engine.format(&doc.text, tab_size);
                            json!([TextEdit {
                                range: doc.full_range(),
                                new_text: formatted
                            }])
                        })
                        .unwrap_or_else(|| json!([]));
                    outgoing.push(JsonRpcMessage::response(id, result));
                }
            }
            "textDocument/foldingRange" => {
                if let Some(id) = msg.id {
                    let result = params
                        .get("textDocument")
                        .and_then(|td| td.get("uri"))
                        .and_then(Value::as_str)
                        .and_then(|uri| self.documents.get(uri))
                        .map(|doc| json!(doc.analysis.folding_ranges))
                        .unwrap_or_else(|| json!([]));
                    outgoing.push(JsonRpcMessage::response(id, result));
                }
            }
            "textDocument/codeAction" => {
                if let Some(id) = msg.id {
                    let result = params
                        .get("textDocument")
                        .and_then(|td| td.get("uri"))
                        .and_then(Value::as_str)
                        .and_then(|uri| {
                            let doc = self.documents.get(uri)?;
                            let actions: Vec<Value> = doc
                                .analysis
                                .quick_fixes
                                .iter()
                                .map(|qf| {
                                    json!({
                                        "title": qf.title,
                                        "kind": "quickfix",
                                        "edit": {
                                            "changes": {
                                                uri: [{
                                                    "range": qf.range,
                                                    "newText": qf.new_text
                                                }]
                                            }
                                        }
                                    })
                                })
                                .collect();
                            Some(json!(actions))
                        })
                        .unwrap_or_else(|| json!([]));
                    outgoing.push(JsonRpcMessage::response(id, result));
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
}

pub fn word_at_position(text: &str, pos: Position) -> String {
    let Some(line) = text.lines().nth(pos.line as usize) else {
        return String::new();
    };
    let col = (pos.character as usize).min(line.len());
    let is_word = |c: char| c.is_alphanumeric() || matches!(c, '_' | '-' | ':' | '/' | '.' | '$' | '@');
    let start = line[..col]
        .rfind(|c: char| !is_word(c))
        .map(|i| i + 1)
        .unwrap_or(0);
    let end = line[col..]
        .find(|c: char| !is_word(c))
        .map(|i| col + i)
        .unwrap_or(line.len());
    line[start..end].to_string()
}

pub fn run_cli_for_engine<E: LanguageEngine>() {
    let engine = E::default();
    for arg in std::env::args().skip(1) {
        if arg == "--version" || arg == "-V" {
            println!("{} {}", engine.server_name(), engine.server_version());
            return;
        }
    }
    let mut server = GenericLspServer::<E>::new();
    if let Err(err) = server.run_stdio() {
        eprintln!("{} stdio error: {}", engine.server_name(), err);
        std::process::exit(1);
    }
}
