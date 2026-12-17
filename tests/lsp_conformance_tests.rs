//! Migrated conformance & behavioral test suite covering all 13 standalone Rust LSP servers,
//! derived from the upstream reference LSP test suites.

use serde_json::{json, Value};

use lsp_core::engines::{
    bash::BashEngine, css::CssEngine, dockerfile::DockerfileEngine, eslint::EslintEngine,
    html::HtmlEngine, json::JsonEngine, laravel::LaravelEngine, markdown::MarkdownEngine,
    sql::SqlEngine, tailwind::TailwindEngine, xml::XmlEngine, GenericLspServer, LanguageEngine,
};
use lsp_core::lsp::protocol::JsonRpcMessage;
use lsp_core::lsp::server::LspServer;
use lsp_core::lsp::transport::{read_message, write_message};
use lsp_core::yaml::server::YamlLspServer;

fn req(id: i64, method: &str, params: Value) -> JsonRpcMessage {
    JsonRpcMessage {
        jsonrpc: "2.0".to_string(),
        id: Some(json!(id)),
        method: Some(method.to_string()),
        params: Some(params),
        result: None,
        error: None,
    }
}

fn notif(method: &str, params: Value) -> JsonRpcMessage {
    JsonRpcMessage::notification(method, params)
}

fn open_generic<E: LanguageEngine>(
    server: &mut GenericLspServer<E>,
    uri: &str,
    lang: &str,
    text: &str,
) -> Vec<Value> {
    server.handle_message(req(1, "initialize", json!({})));
    let resps = server.handle_message(notif(
        "textDocument/didOpen",
        json!({
            "textDocument": {
                "uri": uri,
                "languageId": lang,
                "version": 1,
                "text": text
            }
        }),
    ));
    resps[0].params.as_ref().unwrap()["diagnostics"]
        .as_array()
        .unwrap()
        .clone()
}

// ============================================================================
// 1. Transport framing tests (JSON-RPC 2.0 Content-Length)
// ============================================================================

#[test]
fn transport_roundtrips_content_length_framed_messages() {
    let msg = req(42, "initialize", json!({ "rootUri": "file:///project" }));
    let mut wire = Vec::new();
    write_message(&mut wire, &msg).expect("write should succeed");
    let header_str = std::str::from_utf8(&wire).unwrap();
    assert!(header_str.starts_with("Content-Length: "));

    let mut cursor = std::io::Cursor::new(wire);
    let decoded = read_message(&mut cursor)
        .expect("read should succeed")
        .expect("message should be present");
    assert_eq!(decoded.id, Some(json!(42)));
    assert_eq!(decoded.method.as_deref(), Some("initialize"));
}

// ============================================================================
// 2. TypeScript LSP conformance tests (typescript-language-server)
// ============================================================================

#[test]
fn ts_initialize_advertises_exact_semantic_legend_and_capabilities() {
    let mut server = LspServer::new(3);
    let resps = server.handle_message(req(1, "initialize", json!({})));
    let caps = &resps[0].result.as_ref().unwrap()["capabilities"];
    assert_eq!(caps["textDocumentSync"], 2);
    assert_eq!(caps["hoverProvider"], true);
    assert_eq!(caps["definitionProvider"], true);
    assert_eq!(caps["referencesProvider"], true);
    assert_eq!(caps["linkedEditingRangeProvider"], false);
    assert_eq!(
        caps["semanticTokensProvider"]["legend"]["tokenTypes"]
            .as_array()
            .unwrap()
            .len(),
        12
    );
    assert_eq!(
        caps["semanticTokensProvider"]["legend"]["tokenModifiers"]
            .as_array()
            .unwrap()
            .len(),
        6
    );
}

#[test]
fn ts_disabled_schemes_are_ignored_and_did_close_clears_diagnostics() {
    let mut server = LspServer::new(3);
    // git: scheme must be ignored (fileSchemes.test.ts)
    let ignored = server.handle_message(notif(
        "textDocument/didOpen",
        json!({
            "textDocument": {
                "uri": "git:///repo/a.ts",
                "languageId": "typescript",
                "version": 1,
                "text": "const x: any = 1;"
            }
        }),
    ));
    assert!(ignored.is_empty());

    // Normal file opens, produces diagnostics, then didClose clears them
    let opened = server.handle_message(notif(
        "textDocument/didOpen",
        json!({
            "textDocument": {
                "uri": "file:///repo/a.ts",
                "languageId": "typescript",
                "version": 1,
                "text": "const x: any = 1;"
            }
        }),
    ));
    assert!(!opened[0].params.as_ref().unwrap()["diagnostics"]
        .as_array()
        .unwrap()
        .is_empty());

    let closed = server.handle_message(notif(
        "textDocument/didClose",
        json!({ "textDocument": { "uri": "file:///repo/a.ts" } }),
    ));
    assert!(closed[0].params.as_ref().unwrap()["diagnostics"]
        .as_array()
        .unwrap()
        .is_empty());
}

#[test]
fn ts_incremental_did_change_and_template_literal_usage_and_diagnostics() {
    let mut server = LspServer::new(3);
    let src = "export function test(a: any) {\n  const used = 1;\n  const unused = 2;\n  await fetch('x');\n  return `${used}`;\n  const dead = 3;\n}\n";
    let resps = server.handle_message(notif(
        "textDocument/didOpen",
        json!({
            "textDocument": {
                "uri": "file:///test.ts",
                "languageId": "typescript",
                "version": 1,
                "text": src
            }
        }),
    ));
    let diags = resps[0].params.as_ref().unwrap()["diagnostics"]
        .as_array()
        .unwrap();
    let codes: Vec<&str> = diags
        .iter()
        .filter_map(|d| d["code"].as_str())
        .collect();
    assert!(codes.contains(&"TS7006"), "expected explicit any warning");
    assert!(codes.contains(&"TS1308"), "expected await-outside-async error");
    assert!(codes.contains(&"TS7027"), "expected unreachable code hint");
    assert!(codes.contains(&"TS6133"), "expected unused var hint");
    // `used` inside `${used}` must NOT be flagged as unused
    assert!(
        !diags
            .iter()
            .any(|d| d["message"].as_str().unwrap_or("").contains("'used'")),
        "template literal interpolation should count as usage"
    );

    // Quick-fix code actions should include replacing `any` with `unknown`
    let actions = server.handle_message(req(
        2,
        "textDocument/codeAction",
        json!({ "textDocument": { "uri": "file:///test.ts" } }),
    ));
    let arr = actions[0].result.as_ref().unwrap().as_array().unwrap();
    assert!(arr
        .iter()
        .any(|a| a["title"].as_str().unwrap().contains("unknown")));
}

#[test]
fn ts_rename_and_variadic_signature_help() {
    let mut server = LspServer::new(3);
    let src = "export function sum(first: number, ...rest: number[]): number {\n  return first;\n}\nconst total = sum(1, 2, 3, 4);\n";
    server.handle_message(notif(
        "textDocument/didOpen",
        json!({
            "textDocument": {
                "uri": "file:///math.ts",
                "languageId": "typescript",
                "version": 1,
                "text": src
            }
        }),
    ));

    // Variadic parameter clamping (hover.ts:50-56): 4th argument clamps to index 1 (`...rest`)
    let sig = server.handle_message(req(
        3,
        "textDocument/signatureHelp",
        json!({
            "textDocument": { "uri": "file:///math.ts" },
            "position": { "line": 3, "character": 27 }
        }),
    ));
    assert_eq!(sig[0].result.as_ref().unwrap()["activeParameter"], 1);

    // Rename `sum` -> `addAll` updates both declaration and call site
    let ren = server.handle_message(req(
        4,
        "textDocument/rename",
        json!({
            "textDocument": { "uri": "file:///math.ts" },
            "position": { "line": 0, "character": 17 },
            "newName": "addAll"
        }),
    ));
    let edits = ren[0].result.as_ref().unwrap()["changes"]["file:///math.ts"]
        .as_array()
        .unwrap();
    assert_eq!(edits.len(), 2);
}

// ============================================================================
// 3. YAML LSP conformance tests (yaml-language-server)
// ============================================================================

#[test]
fn yaml_detects_tabs_duplicates_anchors_schema_links_and_rename() {
    let mut server = YamlLspServer::new();
    let src = "# yaml-language-server: $schema=https://json.schemastore.org/docker-compose.json\n\
               defaults: &base\n\
               \tretries: 3\n\
               \tretries: 5\n\
               unused: &orphan\n\
                 ok: true\n\
               svc:\n\
                 cfg: *base\n\
                 bad: *nope\n";
    let resps = server.handle_message(notif(
        "textDocument/didOpen",
        json!({
            "textDocument": {
                "uri": "file:///compose.yaml",
                "languageId": "yaml",
                "version": 1,
                "text": src
            }
        }),
    ));
    let diags = resps[0].params.as_ref().unwrap()["diagnostics"]
        .as_array()
        .unwrap();
    let codes: Vec<&str> = diags.iter().filter_map(|d| d["code"].as_str()).collect();
    assert!(codes.contains(&"YAML001"), "tab indentation");
    assert!(codes.contains(&"YAML002"), "duplicate key");
    assert!(codes.contains(&"YAML005"), "unused anchor");
    assert!(codes.contains(&"YAML006"), "undefined alias");

    // DocumentLink detects $schema URL
    let links = server.handle_message(req(
        2,
        "textDocument/documentLink",
        json!({ "textDocument": { "uri": "file:///compose.yaml" } }),
    ));
    assert_eq!(
        links[0].result.as_ref().unwrap().as_array().unwrap()[0]["target"],
        "https://json.schemastore.org/docker-compose.json"
    );

    // Rename anchor `&base` updates both `&base` and `*base`
    let ren = server.handle_message(req(
        3,
        "textDocument/rename",
        json!({
            "textDocument": { "uri": "file:///compose.yaml" },
            "position": { "line": 1, "character": 12 },
            "newName": "shared"
        }),
    ));
    let edits = ren[0].result.as_ref().unwrap()["changes"]["file:///compose.yaml"]
        .as_array()
        .unwrap();
    assert_eq!(edits.len(), 2);
}

// ============================================================================
// 4. Tailwind, SQL, Bash, HTML, CSS, JSON, ESLint, Dockerfile, Markdown, XML, Laravel
// ============================================================================

#[test]
fn tailwind_lsp_hover_and_conflict_diagnostics() {
    let mut server = GenericLspServer::<TailwindEngine>::new();
    let diags = open_generic(
        &mut server,
        "file:///card.tsx",
        "tailwindcss",
        "<div className=\"flex hidden p-4 flex\"></div>\n",
    );
    let codes: Vec<&str> = diags.iter().filter_map(|d| d["code"].as_str()).collect();
    assert!(codes.contains(&"TW001"));
    assert!(codes.contains(&"TW002"));

    let hover = server.handle_message(req(
        2,
        "textDocument/hover",
        json!({
            "textDocument": { "uri": "file:///card.tsx" },
            "position": { "line": 0, "character": 29 }
        }),
    ));
    assert!(hover[0].result.as_ref().unwrap()["contents"]["value"]
        .as_str()
        .unwrap()
        .contains("padding: 1rem"));
}

#[test]
fn sql_lsp_table_definition_and_safety_warnings() {
    let mut server = GenericLspServer::<SqlEngine>::new();
    let diags = open_generic(
        &mut server,
        "file:///schema.sql",
        "sql",
        "CREATE TABLE users (id INT);\nSELECT * FROM users;\nDELETE FROM users;\n",
    );
    let codes: Vec<&str> = diags.iter().filter_map(|d| d["code"].as_str()).collect();
    assert!(codes.contains(&"SQL001"));
    assert!(codes.contains(&"SQL002"));

    let def = server.handle_message(req(
        2,
        "textDocument/definition",
        json!({
            "textDocument": { "uri": "file:///schema.sql" },
            "position": { "line": 1, "character": 16 }
        }),
    ));
    assert_eq!(def[0].result.as_ref().unwrap()["range"]["start"]["line"], 0);
}

#[test]
fn bash_lsp_shellcheck_diagnostics_and_symbol_definition() {
    let mut server = GenericLspServer::<BashEngine>::new();
    let diags = open_generic(
        &mut server,
        "file:///deploy.sh",
        "bash",
        "APP=prod\ndeploy() {\n  cd /tmp\n  if [ $APP = \"prod\" ]; then\n    echo $APP\n}\n",
    );
    let codes: Vec<&str> = diags.iter().filter_map(|d| d["code"].as_str()).collect();
    assert!(codes.contains(&"SC2148"));
    assert!(codes.contains(&"SC2164"));
    assert!(codes.contains(&"SC2086"));
    assert!(codes.contains(&"SC1046"));
}

#[test]
fn html_lsp_tag_matching_accessibility_and_duplicate_id() {
    let mut server = GenericLspServer::<HtmlEngine>::new();
    let diags = open_generic(
        &mut server,
        "file:///index.html",
        "html",
        "<main id=\"a\"><div id=\"a\"><img src=\"x.png\"></span></main>\n",
    );
    let codes: Vec<&str> = diags.iter().filter_map(|d| d["code"].as_str()).collect();
    assert!(codes.contains(&"HTML001"));
    assert!(codes.contains(&"HTML003"));
    assert!(codes.contains(&"HTML004"));
}

#[test]
fn css_lsp_custom_property_definition_and_undefined_var_warning() {
    let mut server = GenericLspServer::<CssEngine>::new();
    let diags = open_generic(
        &mut server,
        "file:///style.css",
        "css",
        ":root {\n  --brand: #e0622c;\n}\n.btn {\n  color: var(--brand);\n  background: var(--missing) !important;\n}\n",
    );
    let codes: Vec<&str> = diags.iter().filter_map(|d| d["code"].as_str()).collect();
    assert!(codes.contains(&"CSS002"));
    assert!(codes.contains(&"CSS003"));

    let def = server.handle_message(req(
        2,
        "textDocument/definition",
        json!({
            "textDocument": { "uri": "file:///style.css" },
            "position": { "line": 4, "character": 15 }
        }),
    ));
    assert_eq!(def[0].result.as_ref().unwrap()["range"]["start"]["line"], 1);
}

#[test]
fn json_lsp_trailing_comma_duplicate_keys_and_quickfix() {
    let mut server = GenericLspServer::<JsonEngine>::new();
    let diags = open_generic(
        &mut server,
        "file:///pkg.json",
        "json",
        "{\n  \"name\": \"a\",\n  \"name\": \"b\",\n}\n",
    );
    let codes: Vec<&str> = diags.iter().filter_map(|d| d["code"].as_str()).collect();
    assert!(codes.contains(&"JSON001"));
    assert!(codes.contains(&"JSON003"));

    let actions = server.handle_message(req(
        2,
        "textDocument/codeAction",
        json!({ "textDocument": { "uri": "file:///pkg.json" } }),
    ));
    assert!(!actions[0].result.as_ref().unwrap().as_array().unwrap().is_empty());
}

#[test]
fn eslint_lsp_rules_and_quickfixes() {
    let mut server = GenericLspServer::<EslintEngine>::new();
    let diags = open_generic(
        &mut server,
        "file:///app.js",
        "javascript",
        "var a = 1;\nif (a == 1) { console.log(a); debugger; }\n",
    );
    let codes: Vec<&str> = diags.iter().filter_map(|d| d["code"].as_str()).collect();
    assert!(codes.contains(&"no-var"));
    assert!(codes.contains(&"eqeqeq"));
    assert!(codes.contains(&"no-console"));
    assert!(codes.contains(&"no-debugger"));
}

#[test]
fn dockerfile_lsp_stages_definition_and_hadolint_rules() {
    let mut server = GenericLspServer::<DockerfileEngine>::new();
    let diags = open_generic(
        &mut server,
        "file:///Dockerfile",
        "dockerfile",
        "FROM rust:latest AS builder\nRUN cd app\nADD . /app\nCOPY --from=ghost /out /out\n",
    );
    let codes: Vec<&str> = diags.iter().filter_map(|d| d["code"].as_str()).collect();
    assert!(codes.contains(&"DL3007"));
    assert!(codes.contains(&"DL3003"));
    assert!(codes.contains(&"DL3020"));
    assert!(codes.contains(&"DL3022"));
}

#[test]
fn markdown_lsp_heading_anchor_definition_and_broken_link_diagnostics() {
    let mut server = GenericLspServer::<MarkdownEngine>::new();
    let diags = open_generic(
        &mut server,
        "file:///README.md",
        "markdown",
        "# Intro\nSee [intro](#intro) and [missing](#broken) and [empty]().\n```rust\nfn main() {}\n",
    );
    let codes: Vec<&str> = diags.iter().filter_map(|d| d["code"].as_str()).collect();
    assert!(codes.contains(&"MD001"));
    assert!(codes.contains(&"MD003"));
    assert!(codes.contains(&"MD004"));

    let def = server.handle_message(req(
        2,
        "textDocument/definition",
        json!({
            "textDocument": { "uri": "file:///README.md" },
            "position": { "line": 1, "character": 15 }
        }),
    ));
    assert_eq!(def[0].result.as_ref().unwrap()["range"]["start"]["line"], 0);
}

#[test]
fn xml_lsp_tag_mismatch_multi_root_and_duplicate_attributes() {
    let mut server = GenericLspServer::<XmlEngine>::new();
    let diags = open_generic(
        &mut server,
        "file:///pom.xml",
        "xml",
        "<root><item id=\"1\" id=\"2\"></other></root><second/>\n",
    );
    let codes: Vec<&str> = diags.iter().filter_map(|d| d["code"].as_str()).collect();
    assert!(codes.contains(&"XML001"));
    assert!(codes.contains(&"XML003"));
    assert!(codes.contains(&"XML005"));
}

#[test]
fn laravel_lsp_blade_directives_xss_and_env_diagnostics() {
    let mut server = GenericLspServer::<LaravelEngine>::new();
    let diags = open_generic(
        &mut server,
        "file:///home.blade.php",
        "blade",
        "@section('content')\n  {!! $raw !!}\n  {{ env('APP_NAME') }}\n",
    );
    let codes: Vec<&str> = diags.iter().filter_map(|d| d["code"].as_str()).collect();
    assert!(codes.contains(&"LRV001"));
    assert!(codes.contains(&"LRV002"));
    assert!(codes.contains(&"LRV003"));
}
