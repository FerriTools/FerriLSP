//! Core YAML Language Server (LSP 3.18) mirroring `redhat-developer/yaml-language-server` v2.1.0.
//! Reuses the exact same JSON-RPC 2.0 transport and protocol types from `crate::lsp`.

use std::collections::HashMap;
use std::io::{self, BufReader, BufWriter};
use std::time::Instant;

use serde_json::{json, Value};

use crate::lsp::documents::position_to_byte_offset;
use crate::lsp::protocol::{
    CompletionItem, DocumentSymbol, JsonRpcMessage, Location, Position, Range, TextEdit,
};
use crate::lsp::server::WireLogEntry;
use crate::lsp::transport::{read_message, write_message, TransportError};
use crate::yaml::analyzer::{analyze_yaml, format_yaml, YamlAnalysis};

pub const YAML_SERVER_NAME: &str = "yaml-lsp-rust";
pub const YAML_SERVER_VERSION: &str = concat!(env!("CARGO_PKG_VERSION"), " (compat yaml-language-server 2.1.0)");

const YAML_COMPLETION_SUGGESTIONS: &[(&str, &str)] = &[
    ("apiVersion", "Kubernetes API version (e.g. apps/v1)"),
    ("kind", "Kubernetes resource kind (e.g. Deployment, Service)"),
    ("metadata", "Resource metadata block (name, labels, namespace)"),
    ("spec", "Desired specification block"),
    ("services", "Docker Compose services mapping"),
    ("image", "Container image name and tag"),
    ("ports", "Exposed container port mappings"),
    ("environment", "Environment variables mapping or list"),
    ("volumes", "Persistent volume mounts"),
    ("version", "Schema or specification version"),
    ("name", "Workflow, job, or resource name"),
    ("on", "GitHub Actions trigger events"),
    ("jobs", "CI/CD pipeline jobs mapping"),
    ("steps", "Ordered list of job steps"),
    ("true", "YAML boolean true"),
    ("false", "YAML boolean false"),
    ("null", "YAML null scalar"),
];

#[derive(Debug, Clone)]
pub struct YamlDocument {
    pub version: i32,
    pub text: String,
    pub analysis: YamlAnalysis,
}

impl YamlDocument {
    pub fn new(version: i32, text: String) -> Self {
        let analysis = analyze_yaml(&text);
        Self {
            version,
            text,
            analysis,
        }
    }

    pub fn apply_incremental_change(&mut self, range: Range, new_text: &str) {
        let start = position_to_byte_offset(&self.text, range.start);
        let end = position_to_byte_offset(&self.text, range.end);
        if start <= end && end <= self.text.len() {
            self.text.replace_range(start..end, new_text);
        }
    }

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
}

#[derive(Default)]
pub struct YamlLspServer {
    pub documents: HashMap<String, YamlDocument>,
    pub initialized: bool,
    pub shutdown_requested: bool,
    pub wire_log: Vec<WireLogEntry>,
    seq_counter: usize,
}

impl YamlLspServer {
    pub fn new() -> Self {
        Self::default()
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
        if self.wire_log.len() > 80 {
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
                    outgoing.push(JsonRpcMessage::response(id, self.build_initialize_result()));
                }
            }
            "initialized" => {}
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
                    let version = td.get("version").and_then(Value::as_i64).unwrap_or(1) as i32;
                    let text = td.get("text").and_then(Value::as_str).unwrap_or_default().to_string();
                    self.documents.insert(uri.clone(), YamlDocument::new(version, text));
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
                            doc.analysis = analyze_yaml(&doc.text);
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
                    outgoing.push(JsonRpcMessage::response(id, self.handle_hover(&params)));
                }
            }
            "textDocument/definition" => {
                if let Some(id) = msg.id {
                    outgoing.push(JsonRpcMessage::response(id, self.handle_definition(&params)));
                }
            }
            "textDocument/documentSymbol" => {
                if let Some(id) = msg.id {
                    outgoing.push(JsonRpcMessage::response(id, self.handle_document_symbols(&params)));
                }
            }
            "textDocument/completion" => {
                if let Some(id) = msg.id {
                    outgoing.push(JsonRpcMessage::response(id, self.handle_completion(&params)));
                }
            }
            "textDocument/formatting" => {
                if let Some(id) = msg.id {
                    outgoing.push(JsonRpcMessage::response(id, self.handle_formatting(&params)));
                }
            }
            "textDocument/foldingRange" => {
                if let Some(id) = msg.id {
                    outgoing.push(JsonRpcMessage::response(id, self.handle_folding_ranges(&params)));
                }
            }
            "textDocument/documentLink" => {
                if let Some(id) = msg.id {
                    outgoing.push(JsonRpcMessage::response(id, self.handle_document_links(&params)));
                }
            }
            "textDocument/prepareRename" => {
                if let Some(id) = msg.id {
                    outgoing.push(JsonRpcMessage::response(id, self.handle_prepare_rename(&params)));
                }
            }
            "textDocument/rename" => {
                if let Some(id) = msg.id {
                    outgoing.push(JsonRpcMessage::response(id, self.handle_rename(&params)));
                }
            }
            "textDocument/codeAction" => {
                if let Some(id) = msg.id {
                    outgoing.push(JsonRpcMessage::response(id, self.handle_code_actions(&params)));
                }
            }
            "textDocument/codeLens" => {
                if let Some(id) = msg.id {
                    outgoing.push(JsonRpcMessage::response(id, self.handle_code_lens(&params)));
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
        // Mirrors redhat-developer/yaml-language-server src/yamlServerInit.ts:104-132
        json!({
            "serverInfo": {
                "name": YAML_SERVER_NAME,
                "version": YAML_SERVER_VERSION
            },
            "capabilities": {
                "textDocumentSync": 2,
                "completionProvider": {
                    "resolveProvider": false
                },
                "hoverProvider": true,
                "documentSymbolProvider": true,
                "documentFormattingProvider": true,
                "documentOnTypeFormattingProvider": {
                    "firstTriggerCharacter": "\n"
                },
                "documentRangeFormattingProvider": false,
                "definitionProvider": true,
                "renameProvider": {
                    "prepareProvider": true
                },
                "documentLinkProvider": {},
                "foldingRangeProvider": true,
                "selectionRangeProvider": true,
                "codeActionProvider": true,
                "codeLensProvider": {
                    "resolveProvider": false
                },
                "executeCommandProvider": {
                    "commands": ["jumpToSchema"]
                },
                "workspace": {
                    "workspaceFolders": {
                        "changeNotifications": true,
                        "supported": true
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
        if let Some(anc) = doc.analysis.anchor_for_alias_at(pos) {
            return json!({
                "contents": {
                    "kind": "markdown",
                    "value": format!("```yaml\n&{}\n```\n\nAnchor definido en la línea {}", anc.name, anc.line + 1)
                },
                "range": anc.range
            });
        }
        let Some(sym) = doc.analysis.symbol_at(pos) else {
            return Value::Null;
        };
        let mut md = format!(
            "```yaml\n{}: {}  # ({})\n```",
            sym.full_path, sym.value_preview, sym.value_type
        );
        if let Some(ref docs) = sym.documentation {
            md.push_str("\n\n");
            md.push_str(docs);
        }
        if let Some(ref schema) = doc.analysis.schema_url {
            md.push_str(&format!("\n\nSchema: {}", schema));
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
        if let Some(anc) = doc.analysis.anchor_for_alias_at(pos) {
            return json!(Location {
                uri: uri.to_string(),
                range: anc.range
            });
        }
        Value::Null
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
                name: s.full_path.clone(),
                detail: Some(format!("{} ({})", s.value_preview, s.value_type)),
                kind: s.kind as u32,
                range: s.range,
                selection_range: s.selection_range,
            })
            .collect();
        json!(items)
    }

    fn handle_completion(&self, params: &Value) -> Value {
        let Some((uri, _pos)) = Self::extract_uri_pos(params) else {
            return json!([]);
        };
        let mut items: Vec<CompletionItem> = YAML_COMPLETION_SUGGESTIONS
            .iter()
            .map(|&(label, detail)| CompletionItem {
                label: label.to_string(),
                kind: 10,
                detail: Some(detail.to_string()),
                documentation: None,
                insert_text: Some(format!("{}: ", label)),
            })
            .collect();

        if let Some(doc) = self.documents.get(uri) {
            for anc in &doc.analysis.anchors {
                items.push(CompletionItem {
                    label: format!("*{}", anc.name),
                    kind: 18,
                    detail: Some(format!("Alias for anchor &{} (line {})", anc.name, anc.line + 1)),
                    documentation: None,
                    insert_text: Some(format!("*{}", anc.name)),
                });
            }
        }
        json!({ "isIncomplete": false, "items": items })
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
        let formatted = format_yaml(&doc.text, tab_size);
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

    fn handle_document_links(&self, params: &Value) -> Value {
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
        let links: Vec<Value> = doc
            .analysis
            .links
            .iter()
            .map(|l| {
                json!({
                    "range": l.range,
                    "target": l.target,
                    "tooltip": l.tooltip
                })
            })
            .collect();
        json!(links)
    }

    fn handle_prepare_rename(&self, params: &Value) -> Value {
        let Some((uri, pos)) = Self::extract_uri_pos(params) else {
            return Value::Null;
        };
        let Some(doc) = self.documents.get(uri) else {
            return Value::Null;
        };
        let Some((name, range)) = doc.analysis.anchor_or_alias_name_at(pos) else {
            return Value::Null;
        };
        json!({
            "range": range,
            "placeholder": name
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
        let Some((old_name, _)) = doc.analysis.anchor_or_alias_name_at(pos) else {
            return Value::Null;
        };
        let clean_new = new_name.trim_start_matches(['&', '*']);
        let mut edits = Vec::new();
        for anc in &doc.analysis.anchors {
            if anc.name == old_name {
                edits.push(TextEdit {
                    range: anc.range,
                    new_text: format!("&{}", clean_new),
                });
            }
        }
        for al in &doc.analysis.aliases {
            if al.name == old_name {
                edits.push(TextEdit {
                    range: al.range,
                    new_text: format!("*{}", clean_new),
                });
            }
        }
        let mut changes = HashMap::new();
        changes.insert(uri.to_string(), edits);
        json!({ "changes": changes })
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
            if diag.code.as_deref() == Some("YAML001") {
                actions.push(json!({
                    "title": "Replace tab indentation with 2 spaces",
                    "kind": "quickfix",
                    "edit": {
                        "changes": {
                            uri: [{
                                "range": diag.range,
                                "newText": "  "
                            }]
                        }
                    }
                }));
            } else if diag.code.as_deref() == Some("YAML003") {
                actions.push(json!({
                    "title": "Insert space after ':'",
                    "kind": "quickfix",
                    "edit": {
                        "changes": {
                            uri: [{
                                "range": Range {
                                    start: Position {
                                        line: diag.range.start.line,
                                        character: diag.range.start.character + 1
                                    },
                                    end: Position {
                                        line: diag.range.start.line,
                                        character: diag.range.start.character + 1
                                    }
                                },
                                "newText": " "
                            }]
                        }
                    }
                }));
            }
        }
        json!(actions)
    }

    fn handle_code_lens(&self, params: &Value) -> Value {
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
        if let Some(ref schema) = doc.analysis.schema_url {
            return json!([{
                "range": Range {
                    start: Position { line: 0, character: 0 },
                    end: Position { line: 0, character: 0 }
                },
                "command": {
                    "title": format!("Schema: {}", schema),
                    "command": "jumpToSchema",
                    "arguments": [schema]
                }
            }]);
        }
        json!([])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn yaml_lsp_diagnostics_anchors_and_hover_work() {
        let mut server = YamlLspServer::new();
        let init = server.handle_message(JsonRpcMessage {
            jsonrpc: "2.0".to_string(),
            id: Some(json!(1)),
            method: Some("initialize".to_string()),
            params: Some(json!({})),
            result: None,
            error: None,
        });
        assert_eq!(init.len(), 1);
        assert!(init[0].result.as_ref().unwrap()["capabilities"]["hoverProvider"] == true);

        let sample = "# yaml-language-server: $schema=https://json.schemastore.org/github-workflow.json\n\
                      defaults: &base_cfg\n\
                        retries: 3\n\
                      service:\n\
                        config: *base_cfg\n\
                        broken: *missing_anchor\n\
                        port:8080\n";
        let open = server.handle_message(JsonRpcMessage::notification(
            "textDocument/didOpen",
            json!({
                "textDocument": {
                    "uri": "file:///deploy.yaml",
                    "languageId": "yaml",
                    "version": 1,
                    "text": sample
                }
            }),
        ));
        let diags = open[0].params.as_ref().unwrap()["diagnostics"]
            .as_array()
            .unwrap();
        assert!(diags.iter().any(|d| d["code"] == "YAML006"));
        assert!(diags.iter().any(|d| d["code"] == "YAML003"));

        let def = server.handle_message(JsonRpcMessage {
            jsonrpc: "2.0".to_string(),
            id: Some(json!(2)),
            method: Some("textDocument/definition".to_string()),
            params: Some(json!({
                "textDocument": { "uri": "file:///deploy.yaml" },
                "position": { "line": 4, "character": 12 }
            })),
            result: None,
            error: None,
        });
        assert_eq!(def[0].result.as_ref().unwrap()["range"]["start"]["line"], 1);
    }
}
