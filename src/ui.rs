//! Interactive Desktop LSP Studio built with egui/eframe.
//! Connects directly to the real in-process Rust `LspServer` via JSON-RPC 2.0 messages.

use std::path::PathBuf;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};

use animateicons::egui::{AnimatedIcon, Icon, Trigger};
use eframe::egui::{self, Color32, CursorIcon, FontId, Frame, Margin, RichText, ScrollArea, Stroke, TextEdit, Vec2};
use serde_json::json;

use crate::brand_icon::{
    install_wayland_desktop_icon, paint_brand_mark, RUST_ACCENT_BORDER, RUST_CARD_FILL,
    RUST_ORANGE, RUST_SIDEBAR, RUST_SIDEBAR_ACTIVE,
};
use crate::highlight::{
    highlight_bash, highlight_css, highlight_dockerfile, highlight_html, highlight_json,
    highlight_laravel, highlight_markdown, highlight_sql, highlight_typescript, highlight_yaml,
};
use crate::i18n::Lang;
use lsp_core::engines::{
    bash::BashEngine, css::CssEngine, dockerfile::DockerfileEngine, eslint::EslintEngine,
    html::HtmlEngine, json::JsonEngine, laravel::LaravelEngine, markdown::MarkdownEngine,
    sql::SqlEngine, tailwind::TailwindEngine, xml::XmlEngine, EngineAnalysis, LanguageEngine,
};
use lsp_core::lsp::protocol::{DiagnosticSeverity, JsonRpcMessage};
use lsp_core::lsp::server::LspServer;
use lsp_core::yaml::server::YamlLspServer;

const DEMO_URI: &str = "file:///workspace/demo.ts";
const DEMO_YAML_URI: &str = "file:///workspace/docker-compose.yaml";

const SAMPLE_YAML: &str = r#"# yaml-language-server: $schema=https://json.schemastore.org/docker-compose.json
# Configuración de ejemplo para probar yaml-lsp-rust
version: "3.9"

x-defaults: &base_env
  restart: always
  logging:
    driver: json-file

services:
  api:
    <<: *base_env
    image: rust-lsp-api:1.0
    ports:
      - "8080:8080"
    replicas: 2
    enabled: true
  worker:
    <<: *base_env
    image: rust-worker:1.0
    # Prueba a escribir `port:9000` o una clave repetida para ver diagnósticos
    timeout: 30
"#;

const SAMPLE_API: &str = r#"/**
 * Servicio de usuarios escrito en TypeScript.
 * Prueba Hover, Diagnósticos y Símbolos en tiempo real.
 */
export interface Usuario {
  id: number;
  nombre: string;
  activo: boolean;
}

export type RolUsuario = "admin" | "editor" | "lector";

export enum EstadoCuenta {
  Activa,
  Pendiente,
  Suspendida,
}

/** Busca un usuario por su identificador numérico */
export async function buscarUsuario(id: number, rol: RolUsuario): Promise<Usuario> {
  const etiqueta = "usuario_activo";
  const intentos = 3;
  const sinUsar = "esto dispara un aviso TS6133";
  return { id, nombre: `${etiqueta}_${rol}_${intentos}`, activo: true };
}

export class GestorUsuarios {
  obtenerResumen(u: Usuario): string {
    return `${u.nombre} (#${u.id})`;
  }
}
"#;

const SAMPLE_ERRORS: &str = r#"// Ejemplo con errores y sugerencias rápidas (Quick-Fix)
export function procesarDatos(entrada: any): string {
  const contador = 10;
  const temporal = "nunca se lee";
  const resultado = entrada;
  return String(resultado);
}

const duplicado = 1;
const duplicado = 2;

export function bloqueIncompleto(x: number) {
  if (x > 0) {
    return "positivo";
"#;

const SAMPLE_GENERICS: &str = r#"/** Repositorio genérico en memoria */
export interface Repositorio<T> {
  guardar(item: T): void;
  listar(): T[];
}

export class CacheMemoria<T> {
  agregar(clave: string, valor: T): boolean {
    const limite = 100;
    return clave.length < limite;
  }

  limpiar(): void {
    const vacio = true;
    if (vacio) {
      return;
    }
  }
}
"#;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ActiveTab {
    Start,
    TypeScript,
    Yaml,
    Tailwind,
    Sql,
    Bash,
    Html,
    Css,
    Json,
    Eslint,
    Dockerfile,
    Markdown,
    Xml,
    Laravel,
    PhoxiteRef,
    TaploRef,
    WireMonitor,
    Blueprint,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SettingsTab {
    General,
    About,
    Licenses,
    References,
}

pub struct LspStudioApp {
    lang: Lang,
    ui_scale: f32,
    show_settings: bool,
    settings_tab: SettingsTab,
    wayland_install_msg: Option<String>,
    server: LspServer,
    yaml_server: YamlLspServer,
    yaml_code: String,
    yaml_version: i32,
    yaml_hover_preview: String,
    suite_codes: Vec<String>,
    suite_analyses: Vec<EngineAnalysis>,
    code: String,
    doc_version: i32,
    req_id: i64,
    active_tab: ActiveTab,
    selected_sample: usize,
    selected_symbol_idx: Option<usize>,
    hover_preview: String,
    references_count: usize,
    completion_query: String,
    completion_results: Vec<(String, String)>,
    selected_wire_seq: Option<usize>,
    status_banner: String,
    // Screenshot automation state
    screenshot_path: Option<PathBuf>,
    frame_count: u32,
    screenshot_requested: bool,
    screenshot_saved: Arc<AtomicBool>,
}

impl LspStudioApp {
    pub fn new(cc: &eframe::CreationContext<'_>, screenshot_path: Option<PathBuf>) -> Self {
        configure_theme(&cc.egui_ctx);

        let server = LspServer::new(3);
        let mut yaml_server = YamlLspServer::new();
        yaml_server.handle_message(JsonRpcMessage {
            jsonrpc: "2.0".to_string(),
            id: Some(json!(1)),
            method: Some("initialize".to_string()),
            params: Some(json!({})),
            result: None,
            error: None,
        });
        yaml_server.handle_message(JsonRpcMessage::notification(
            "textDocument/didOpen",
            json!({
                "textDocument": {
                    "uri": DEMO_YAML_URI,
                    "languageId": "yaml",
                    "version": 1,
                    "text": SAMPLE_YAML
                }
            }),
        ));
        let suite_codes: Vec<String> = (0..11).map(|i| suite_sample(i).to_string()).collect();
        let suite_analyses: Vec<EngineAnalysis> = (0..11)
            .map(|i| analyze_suite(i, &suite_codes[i]))
            .collect();
        let mut app = Self {
            lang: Lang::Es,
            ui_scale: 1.15,
            show_settings: false,
            settings_tab: SettingsTab::General,
            wayland_install_msg: None,
            server,
            yaml_server,
            yaml_code: SAMPLE_YAML.to_string(),
            yaml_version: 1,
            yaml_hover_preview: String::new(),
            suite_codes,
            suite_analyses,
            code: SAMPLE_API.to_string(),
            doc_version: 1,
            req_id: 1,
            active_tab: ActiveTab::Start,
            selected_sample: 0,
            selected_symbol_idx: Some(3),
            hover_preview: String::new(),
            references_count: 0,
            completion_query: "bu".to_string(),
            completion_results: Vec::new(),
            selected_wire_seq: None,
            status_banner: Lang::Es.status_ready().to_string(),
            screenshot_path,
            frame_count: 0,
            screenshot_requested: false,
            screenshot_saved: Arc::new(AtomicBool::new(false)),
        };

        // Run real LSP initialize + initialized + didOpen handshake
        app.send_request("initialize", json!({ "processId": null, "rootUri": "file:///workspace" }));
        app.send_notification("initialized", json!({}));
        app.send_notification(
            "textDocument/didOpen",
            json!({
                "textDocument": {
                    "uri": DEMO_URI,
                    "languageId": "typescript",
                    "version": app.doc_version,
                    "text": app.code
                }
            }),
        );
        app.inspect_symbol_by_index(3);
        app.run_completion_query();
        app.selected_wire_seq = app.server.wire_log.last().map(|w| w.seq);
        app
    }

    fn next_id(&mut self) -> i64 {
        let id = self.req_id;
        self.req_id += 1;
        id
    }

    fn send_request(&mut self, method: &str, params: serde_json::Value) -> Vec<JsonRpcMessage> {
        let id = self.next_id();
        self.server.handle_message(JsonRpcMessage {
            jsonrpc: "2.0".to_string(),
            id: Some(json!(id)),
            method: Some(method.to_string()),
            params: Some(params),
            result: None,
            error: None,
        })
    }

    fn send_notification(&mut self, method: &str, params: serde_json::Value) -> Vec<JsonRpcMessage> {
        self.server
            .handle_message(JsonRpcMessage::notification(method, params))
    }

    fn sync_document(&mut self) {
        self.doc_version += 1;
        self.send_notification(
            "textDocument/didChange",
            json!({
                "textDocument": { "uri": DEMO_URI, "version": self.doc_version },
                "contentChanges": [{ "text": self.code }]
            }),
        );
        self.run_completion_query();
    }

    fn load_sample(&mut self, idx: usize) {
        self.selected_sample = idx;
        self.code = match idx {
            0 => SAMPLE_API.to_string(),
            1 => SAMPLE_ERRORS.to_string(),
            _ => SAMPLE_GENERICS.to_string(),
        };
        self.sync_document();
        self.inspect_symbol_by_index(0);
        self.status_banner = format!("Ejemplo #{} sincronizado vía textDocument/didChange", idx + 1);
    }

    fn inspect_symbol_by_index(&mut self, idx: usize) {
        let pos_opt = self
            .server
            .documents
            .get(DEMO_URI)
            .and_then(|d| d.analysis.symbols.get(idx))
            .map(|s| s.selection_range.start);

        let Some(pos) = pos_opt else {
            self.hover_preview.clear();
            self.references_count = 0;
            return;
        };

        self.selected_symbol_idx = Some(idx);
        let hover_resps = self.send_request(
            "textDocument/hover",
            json!({
                "textDocument": { "uri": DEMO_URI },
                "position": pos
            }),
        );
        self.hover_preview = hover_resps
            .first()
            .and_then(|r| r.result.as_ref())
            .and_then(|v| v.get("contents"))
            .and_then(|c| c.get("value"))
            .and_then(|s| s.as_str())
            .unwrap_or("Sin información de Hover")
            .to_string();

        let ref_resps = self.send_request(
            "textDocument/references",
            json!({
                "textDocument": { "uri": DEMO_URI },
                "position": pos
            }),
        );
        self.references_count = ref_resps
            .first()
            .and_then(|r| r.result.as_ref())
            .and_then(|v| v.as_array())
            .map(|a| a.len())
            .unwrap_or(0);
    }

    fn run_completion_query(&mut self) {
        let query = self.completion_query.to_lowercase();
        let mut results = Vec::new();
        if let Some(doc) = self.server.documents.get(DEMO_URI) {
            for sym in &doc.analysis.symbols {
                if query.is_empty() || sym.name.to_lowercase().contains(&query) {
                    results.push((sym.name.clone(), sym.detail.clone()));
                }
            }
        }
        self.completion_results = results;
    }

    fn format_document(&mut self) {
        let resps = self.send_request(
            "textDocument/formatting",
            json!({
                "textDocument": { "uri": DEMO_URI },
                "options": { "tabSize": 2, "insertSpaces": true }
            }),
        );
        if let Some(new_text) = resps
            .first()
            .and_then(|r| r.result.as_ref())
            .and_then(|v| v.as_array())
            .and_then(|arr| arr.first())
            .and_then(|edit| edit.get("newText"))
            .and_then(|s| s.as_str())
        {
            self.code = new_text.to_string();
            self.sync_document();
            self.status_banner = "Documento formateado vía textDocument/formatting".to_string();
        }
    }

    fn apply_quick_fix(&mut self, code: &str, line: u32, col: u32) {
        let mut lines: Vec<String> = self.code.lines().map(String::from).collect();
        if let Some(line_str) = lines.get_mut(line as usize) {
            if code == "TS7006" {
                *line_str = line_str.replacen(": any", ": unknown", 1);
            } else if code == "TS6133" {
                let idx = col as usize;
                if idx <= line_str.len() && line_str.is_char_boundary(idx) {
                    line_str.insert(idx, '_');
                }
            }
        }
        self.code = lines.join("\n");
        self.code.push('\n');
        self.sync_document();
        self.status_banner = format!("Solución rápida aplicada para {}", code);
    }

    fn handle_screenshot_lifecycle(&mut self, ctx: &egui::Context) {
        let Some(ref target_path) = self.screenshot_path else {
            return;
        };

        // Keep rendering continuously while unfocused
        ctx.request_repaint();
        self.frame_count += 1;

        if self.screenshot_saved.load(Ordering::Relaxed) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }

        if self.frame_count == 118 && !self.screenshot_requested {
            self.screenshot_requested = true;
            let path = target_path.clone();
            let saved = Arc::clone(&self.screenshot_saved);
            let ctx_clone = ctx.clone();
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(
                egui::ScreenshotCallback::new(move |color_img: Arc<egui::ColorImage>| {
                    if let Some(parent) = path.parent() {
                        if !parent.as_os_str().is_empty() {
                            let _ = std::fs::create_dir_all(parent);
                        }
                    }
                    let w = color_img.width() as u32;
                    let h = color_img.height() as u32;
                    let rgba: Vec<u8> = color_img
                        .pixels()
                        .iter()
                        .flat_map(|c| [c.r(), c.g(), c.b(), c.a()])
                        .collect();
                    if let Some(buf) = image::RgbaImage::from_raw(w, h, rgba) {
                        let _ = buf.save(&path);
                    }
                    saved.store(true, Ordering::Relaxed);
                    ctx_clone.send_viewport_cmd(egui::ViewportCommand::Close);
                }),
            ));
        } else if self.frame_count >= 240 {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}

impl eframe::App for LspStudioApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        ctx.set_zoom_factor(self.ui_scale);
        self.handle_screenshot_lifecycle(&ctx);

        // Global top bar (clean chrome — per-LSP stats live inside each LSP's own workspace)
        let is_maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        egui::Panel::top("top_header")
            .frame(
                Frame::NONE
                    .fill(Color32::from_rgb(24, 24, 24))
                    .inner_margin(Margin::symmetric(14, 7))
                    .stroke(Stroke::new(1.0_f32, Color32::from_rgb(44, 44, 44))),
            )
            .show(ui, |ui| {
                // Register drag & double-click BEFORE rendering buttons so buttons always receive clicks first
                let drag_rect = ui.max_rect();
                let title_bar_sense = ui.interact(
                    drag_rect,
                    ui.scope_id().with("title_bar_drag"),
                    egui::Sense::click_and_drag(),
                );
                if title_bar_sense.double_clicked() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!is_maximized));
                } else if title_bar_sense.drag_started_by(egui::PointerButton::Primary) {
                    ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                }

                ui.horizontal(|ui| {
                    paint_brand_mark(ui, 22.0);
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new("FerriLSP")
                            .size(15.0)
                            .strong()
                            .color(Color32::from_rgb(245, 240, 236)),
                    );
                    ui.label(
                        RichText::new("0.1.2")
                            .size(11.5)
                            .color(Color32::from_rgb(138, 132, 128)),
                    );
                    ui.add_space(6.0);

                    // Terracotta Home button (matches FerriSlicer's orange home button)
                    let home_active = self.active_tab == ActiveTab::Start;
                    let home_resp = Frame::NONE
                        .fill(if home_active {
                            RUST_ORANGE
                        } else {
                            Color32::from_rgb(38, 38, 38)
                        })
                        .corner_radius(5.0)
                        .inner_margin(Margin::symmetric(6, 4))
                        .show(ui, |ui| {
                            ui.add(
                                AnimatedIcon::new(Icon::LuHouse)
                                    .size(16.0)
                                    .color(Color32::from_rgb(252, 246, 240)),
                            );
                        })
                        .response
                        .interact(egui::Sense::click())
                        .on_hover_cursor(CursorIcon::PointingHand);
                    if home_resp.clicked() {
                        self.active_tab = ActiveTab::Start;
                    }

                    ui.add_space(8.0);
                    Frame::NONE
                        .fill(Color32::from_rgb(34, 34, 34))
                        .corner_radius(5.0)
                        .inner_margin(Margin::symmetric(10, 4))
                        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(52, 52, 52)))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(tab_display_name(self.active_tab, self.lang))
                                    .size(12.0)
                                    .color(Color32::from_rgb(225, 220, 215)),
                            );
                        });

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        // Animated window controls: Close (red hover bg), Maximize/Restore, Minimize
                        if animated_close_button(ui, "main_close_btn") {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                        ui.add_space(6.0);
                        let max_icon = if is_maximized {
                            Icon::LuMinimize2
                        } else {
                            Icon::LuMaximize2
                        };
                        if ui
                            .add(
                                AnimatedIcon::new(max_icon)
                                    .size(15.0)
                                    .color(Color32::from_rgb(185, 180, 175))
                                    .hover_color(Color32::WHITE),
                            )
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .clicked()
                        {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!is_maximized));
                        }
                        ui.add_space(6.0);
                        if ui
                            .add(
                                AnimatedIcon::new(Icon::LuMinus)
                                    .size(16.0)
                                    .color(Color32::from_rgb(185, 180, 175))
                                    .hover_color(Color32::WHITE),
                            )
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .clicked()
                        {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                        }

                        ui.add_space(10.0);
                        for choice in [Lang::Ca, Lang::En, Lang::Es] {
                            let selected = self.lang == choice;
                            let btn = egui::Button::new(
                                RichText::new(choice.code())
                                    .size(11.0)
                                    .strong()
                                    .color(if selected {
                                        Color32::WHITE
                                    } else {
                                        Color32::from_rgb(175, 170, 166)
                                    }),
                            )
                            .fill(if selected {
                                RUST_ORANGE
                            } else {
                                Color32::from_rgb(34, 34, 34)
                            })
                            .corner_radius(4.0);
                            if ui
                                .add(btn)
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .clicked()
                            {
                                self.lang = choice;
                                self.status_banner = choice.status_ready().to_string();
                            }
                        }

                        ui.add_space(6.0);
                        if ui
                            .add(
                                AnimatedIcon::new(Icon::LuSettings)
                                    .size(18.0)
                                    .color(Color32::from_rgb(205, 200, 195))
                                    .hover_color(RUST_ORANGE),
                            )
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .clicked()
                        {
                            self.show_settings = !self.show_settings;
                        }
                        if ui
                            .add(
                                AnimatedIcon::new(Icon::LuBookOpen)
                                    .size(18.0)
                                    .color(Color32::from_rgb(205, 200, 195))
                                    .hover_color(RUST_ORANGE),
                            )
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .clicked()
                        {
                            self.active_tab = ActiveTab::Blueprint;
                        }
                        if ui
                            .add(
                                AnimatedIcon::new(Icon::LuActivity)
                                    .size(18.0)
                                    .color(Color32::from_rgb(205, 200, 195))
                                    .hover_color(RUST_ORANGE),
                            )
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .clicked()
                        {
                            self.active_tab = ActiveTab::WireMonitor;
                        }
                    });
                });
            });

        // Left sidebar: Warm Rust Terracotta (matching FerriSlicer reference)
        egui::Panel::left("lsp_sidebar")
            .resizable(false)
            .exact_size(232.0)
            .frame(
                Frame::NONE
                    .fill(RUST_SIDEBAR)
                    .inner_margin(Margin::symmetric(12, 12))
                    .stroke(Stroke::new(1.0_f32, Color32::from_rgb(156, 68, 32))),
            )
            .show(ui, |ui| {
                ScrollArea::vertical().show(ui, |ui| {
                    sidebar_item(
                        ui,
                        &mut self.active_tab,
                        ActiveTab::Start,
                        self.lang.tr("Inicio", "Start", "Inici"),
                        "",
                        Icon::LuHouse,
                    );
                    ui.add_space(8.0);
                    sidebar_divider(ui);
                    ui.add_space(6.0);

                    ui.label(
                        RichText::new(self.lang.sidebar_servers())
                            .size(10.5)
                            .strong()
                            .color(Color32::from_rgb(242, 194, 168)),
                    );
                    ui.add_space(5.0);
                    let lsp_items = [
                        (ActiveTab::TypeScript, "TypeScript", "TS", Icon::LuFileCode),
                        (ActiveTab::Yaml, "YAML", "YML", Icon::LuLayers),
                        (ActiveTab::Tailwind, "Tailwind CSS", "TW", Icon::LuWind),
                        (ActiveTab::Sql, "SQL", "SQL", Icon::LuDatabase),
                        (ActiveTab::Bash, "Bash / Shell", "SH", Icon::LuTerminal),
                        (ActiveTab::Html, "HTML", "HTM", Icon::LuGlobe),
                        (ActiveTab::Css, "CSS", "CSS", Icon::LuPalette),
                        (ActiveTab::Json, "JSON", "JSN", Icon::LuCode),
                        (ActiveTab::Eslint, "ESLint", "ESL", Icon::LuShieldCheck),
                        (ActiveTab::Dockerfile, "Dockerfile", "DOC", Icon::LuBox),
                        (ActiveTab::Markdown, "Markdown", "MD", Icon::LuFileText),
                        (ActiveTab::Xml, "XML", "XML", Icon::LuCodeXml),
                        (ActiveTab::Laravel, "Laravel / Blade", "LRV", Icon::LuFlame),
                    ];
                    for (tab, name, short, icon) in lsp_items {
                        sidebar_item(ui, &mut self.active_tab, tab, name, short, icon);
                        ui.add_space(2.0);
                    }

                    ui.add_space(8.0);
                    sidebar_divider(ui);
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(self.lang.sidebar_external())
                            .size(10.5)
                            .strong()
                            .color(Color32::from_rgb(242, 194, 168)),
                    );
                    ui.add_space(5.0);
                    sidebar_item(
                        ui,
                        &mut self.active_tab,
                        ActiveTab::PhoxiteRef,
                        "PHP (Phoxite)",
                        "PHP",
                        Icon::LuServer,
                    );
                    ui.add_space(2.0);
                    sidebar_item(
                        ui,
                        &mut self.active_tab,
                        ActiveTab::TaploRef,
                        "TOML (Taplo)",
                        "TOML",
                        Icon::LuServer,
                    );

                    ui.add_space(8.0);
                    sidebar_divider(ui);
                    ui.add_space(6.0);
                    sidebar_item(
                        ui,
                        &mut self.active_tab,
                        ActiveTab::WireMonitor,
                        &self.lang.tab_wire_monitor(self.server.wire_log.len()),
                        "",
                        Icon::LuActivity,
                    );
                    ui.add_space(2.0);
                    sidebar_item(
                        ui,
                        &mut self.active_tab,
                        ActiveTab::Blueprint,
                        self.lang.tab_blueprint(),
                        "",
                        Icon::LuBookOpen,
                    );
                    ui.add_space(2.0);
                    if sidebar_action_item(
                        ui,
                        self.lang.tr("Configuración", "Settings", "Configuració"),
                        "",
                        Icon::LuSettings,
                    ) {
                        self.settings_tab = SettingsTab::General;
                        self.show_settings = true;
                    }
                    ui.add_space(2.0);
                    if sidebar_action_item(
                        ui,
                        self.lang.tr("Acerca de FerriLSP", "About FerriLSP", "Quant a FerriLSP"),
                        "",
                        Icon::LuSparkles,
                    ) {
                        self.settings_tab = SettingsTab::About;
                        self.show_settings = true;
                    }
                });
            });

        // Bottom status bar (charcoal matching FerriSlicer)
        egui::Panel::bottom("status_bar")
            .frame(
                Frame::NONE
                    .fill(Color32::from_rgb(24, 24, 24))
                    .inner_margin(Margin::symmetric(16, 6))
                    .stroke(Stroke::new(1.0_f32, Color32::from_rgb(44, 44, 44))),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(10.0), egui::Sense::hover());
                    ui.painter()
                        .circle_filled(rect.center(), 4.0, Color32::from_rgb(82, 214, 146));
                    ui.label(
                        RichText::new(&self.status_banner)
                            .size(11.5)
                            .color(Color32::from_rgb(185, 180, 175)),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new("FerriLSP 0.1.2  •  13 Rust LSPs  •  --stdio")
                                .size(11.0)
                                .color(Color32::from_rgb(138, 132, 128)),
                        );
                    });
                });
            });

        // Main content (deep charcoal canvas matching FerriSlicer)
        egui::CentralPanel::default()
            .frame(
                Frame::NONE
                    .fill(Color32::from_rgb(20, 20, 20))
                    .inner_margin(Margin::same(18)),
            )
            .show(ui, |ui| match self.active_tab {
                ActiveTab::Start => self.render_start_page(ui),
                ActiveTab::TypeScript => self.render_playground(ui),
                ActiveTab::Yaml => self.render_yaml_playground(ui),
                ActiveTab::Tailwind => self.render_engine_space(ui, 0),
                ActiveTab::Sql => self.render_engine_space(ui, 1),
                ActiveTab::Bash => self.render_engine_space(ui, 2),
                ActiveTab::Html => self.render_engine_space(ui, 3),
                ActiveTab::Css => self.render_engine_space(ui, 4),
                ActiveTab::Json => self.render_engine_space(ui, 5),
                ActiveTab::Eslint => self.render_engine_space(ui, 6),
                ActiveTab::Dockerfile => self.render_engine_space(ui, 7),
                ActiveTab::Markdown => self.render_engine_space(ui, 8),
                ActiveTab::Xml => self.render_engine_space(ui, 9),
                ActiveTab::Laravel => self.render_engine_space(ui, 10),
                ActiveTab::PhoxiteRef => self.render_external_readme(
                    ui,
                    "https://github.com/samehelhawary/phoxite",
                    include_str!("phoxite_readme.md"),
                ),
                ActiveTab::TaploRef => self.render_external_readme(
                    ui,
                    "https://github.com/tamasfe/taplo",
                    include_str!("taplo_readme.md"),
                ),
                ActiveTab::WireMonitor => self.render_wire_monitor(ui),
                ActiveTab::Blueprint => self.render_blueprint(ui),
            });

        if self.show_settings {
            self.render_settings_window(&ctx);
        }
    }
}

impl LspStudioApp {
    fn render_start_page(&mut self, ui: &mut egui::Ui) {
        ScrollArea::vertical().show(ui, |ui| {
            ui.label(
                RichText::new(self.lang.tr("Inicio", "Start", "Inici"))
                    .size(28.0)
                    .strong()
                    .color(Color32::from_rgb(245, 240, 236)),
            );
            ui.add_space(2.0);
            ui.label(
                RichText::new(self.lang.app_subtitle())
                    .size(13.0)
                    .color(Color32::from_rgb(142, 136, 130)),
            );
            ui.add_space(16.0);

            ui.label(
                RichText::new(self.lang.tr("Acceso rápido", "Quick Start", "Accés ràpid"))
                    .size(12.5)
                    .strong()
                    .color(Color32::from_rgb(185, 180, 175)),
            );
            ui.add_space(8.0);

            // 4 FerriSlicer-style action cards (first card featured in warm Rust Terracotta)
            let quick_cards = [
                (
                    ActiveTab::TypeScript,
                    Icon::LuFileCode,
                    "TypeScript LSP",
                    self.lang.tr("Editor en vivo • 568 KB", "Live editor • 568 KB", "Editor en viu • 568 KB"),
                    true,
                ),
                (
                    ActiveTab::Yaml,
                    Icon::LuLayers,
                    "YAML LSP",
                    self.lang.tr("Anclas, alias y $schema • 525 KB", "Anchors, aliases & $schema • 525 KB", "Àncores, àlies i $schema • 525 KB"),
                    false,
                ),
                (
                    ActiveTab::WireMonitor,
                    Icon::LuActivity,
                    self.lang.tr("Monitor JSON-RPC", "JSON-RPC Monitor", "Monitor JSON-RPC"),
                    self.lang.tr("Paquetes LSP en tiempo real", "Real-time LSP packets", "Paquets LSP en temps real"),
                    false,
                ),
                (
                    ActiveTab::Blueprint,
                    Icon::LuBookOpen,
                    self.lang.tab_blueprint(),
                    self.lang.tr("Guía de las 5 capas en Rust", "5-layer Rust architecture guide", "Guia de les 5 capes en Rust"),
                    false,
                ),
            ];

            ui.columns(4, |cols| {
                for (i, (tab, icon, title, sub, featured)) in quick_cards.into_iter().enumerate() {
                    let card_id = cols[i].scope_id().with(("quick_card", i));
                    let prev_hovered = cols[i].ctx().data(|d| d.get_temp::<bool>(card_id).unwrap_or(false));
                    let fill = if featured {
                        RUST_CARD_FILL
                    } else if prev_hovered {
                        Color32::from_rgb(36, 36, 36)
                    } else {
                        Color32::from_rgb(28, 28, 28)
                    };
                    let stroke = if featured {
                        Stroke::new(1.2_f32, RUST_ACCENT_BORDER)
                    } else if prev_hovered {
                        Stroke::new(1.0_f32, RUST_ORANGE)
                    } else {
                        Stroke::new(1.0_f32, Color32::from_rgb(48, 48, 48))
                    };
                    let resp = Frame::NONE
                        .fill(fill)
                        .corner_radius(8.0)
                        .inner_margin(Margin::symmetric(14, 14))
                        .stroke(stroke)
                        .show(&mut cols[i], |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                ui.add(
                                    AnimatedIcon::new(icon)
                                        .size(24.0)
                                        .trigger(Trigger::Active(prev_hovered))
                                        .sense(egui::Sense::hover())
                                        .color(if featured || prev_hovered {
                                            Color32::from_rgb(255, 168, 120)
                                        } else {
                                            Color32::from_rgb(215, 210, 205)
                                        }),
                                );
                                ui.add_space(6.0);
                                ui.vertical(|ui| {
                                    ui.label(
                                        RichText::new(title)
                                            .strong()
                                            .size(14.0)
                                            .color(if featured {
                                                Color32::from_rgb(255, 184, 142)
                                            } else {
                                                Color32::from_rgb(240, 236, 232)
                                            }),
                                    );
                                    ui.label(
                                        RichText::new(sub)
                                            .size(11.5)
                                            .color(Color32::from_rgb(162, 155, 148)),
                                    );
                                });
                            });
                        })
                        .response
                        .interact(egui::Sense::click())
                        .on_hover_cursor(CursorIcon::PointingHand);
                    let is_hov = resp.hovered();
                    cols[i].ctx().data_mut(|d| d.insert_temp(card_id, is_hov));
                    if resp.clicked() {
                        self.active_tab = tab;
                    }
                }
            });

            ui.add_space(20.0);

            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(self.lang.tr(
                        "Servidores LSP compilados en Rust (haz clic para probar)",
                        "Compiled Rust LSP Servers (click any row to open)",
                        "Servidors LSP compilats en Rust (fes clic per provar)",
                    ))
                    .size(12.5)
                    .strong()
                    .color(Color32::from_rgb(185, 180, 175)),
                );
            });
            ui.add_space(8.0);

            // FerriSlicer-style clean dark table list of all 13 Rust LSPs + Phoxite
            let rows = [
                (ActiveTab::TypeScript, Icon::LuFileCode, "ts-lsp-rust", "app/target/release/ts-lsp-rust --stdio", "568 KB", "TS", true),
                (ActiveTab::Yaml, Icon::LuLayers, "yaml-lsp-rust", "app/target/release/yaml-lsp-rust --stdio", "525 KB", "YAML", false),
                (ActiveTab::Tailwind, Icon::LuWind, "tailwind-lsp-rust", "app/target/release/tailwind-lsp-rust --stdio", "527 KB", "TW", true),
                (ActiveTab::Sql, Icon::LuDatabase, "sql-lsp-rust", "app/target/release/sql-lsp-rust --stdio", "479 KB", "SQL", false),
                (ActiveTab::Bash, Icon::LuTerminal, "bash-lsp-rust", "app/target/release/bash-lsp-rust --stdio", "476 KB", "SH", true),
                (ActiveTab::Html, Icon::LuGlobe, "html-lsp-rust", "app/target/release/html-lsp-rust --stdio", "486 KB", "HTML", true),
                (ActiveTab::Css, Icon::LuPalette, "css-lsp-rust", "app/target/release/css-lsp-rust --stdio", "489 KB", "CSS", false),
                (ActiveTab::Json, Icon::LuCode, "json-lsp-rust", "app/target/release/json-lsp-rust --stdio", "482 KB", "JSON", true),
                (ActiveTab::Eslint, Icon::LuShieldCheck, "eslint-lsp-rust", "app/target/release/eslint-lsp-rust --stdio", "463 KB", "ESL", false),
                (ActiveTab::Dockerfile, Icon::LuBox, "dockerfile-lsp-rust", "app/target/release/dockerfile-lsp-rust --stdio", "486 KB", "DOC", true),
                (ActiveTab::Markdown, Icon::LuFileText, "markdown-lsp-rust", "app/target/release/markdown-lsp-rust --stdio", "485 KB", "MD", false),
                (ActiveTab::Xml, Icon::LuCodeXml, "xml-lsp-rust", "app/target/release/xml-lsp-rust --stdio", "476 KB", "XML", true),
                (ActiveTab::Laravel, Icon::LuFlame, "laravel-lsp-rust", "app/target/release/laravel-lsp-rust --stdio", "473 KB", "LRV", false),
                (ActiveTab::PhoxiteRef, Icon::LuServer, "phoxite (GitHub)", "https://github.com/samehelhawary/phoxite", "Rust", "PHP", false),
                (ActiveTab::TaploRef, Icon::LuServer, "taplo (GitHub)", "https://github.com/tamasfe/taplo", "Rust", "TOML", true),
            ];

            Frame::NONE
                .fill(Color32::from_rgb(24, 24, 24))
                .corner_radius(8.0)
                .inner_margin(Margin::symmetric(12, 6))
                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(44, 44, 44)))
                .show(ui, |ui| {
                    for (idx, (tab, icon, name, cmd, size, tag, is_orange)) in rows.into_iter().enumerate() {
                        if idx > 0 {
                            let rect = ui.available_rect_before_wrap();
                            ui.painter().line_segment(
                                [
                                    egui::pos2(rect.left(), rect.top()),
                                    egui::pos2(rect.right(), rect.top()),
                                ],
                                Stroke::new(1.0_f32, Color32::from_rgb(36, 36, 36)),
                            );
                        }
                        let row_id = ui.scope_id().with(("start_row", idx));
                        let prev_hov = ui.ctx().data(|d| d.get_temp::<bool>(row_id).unwrap_or(false));
                        let row_resp = Frame::NONE
                            .fill(if prev_hov {
                                Color32::from_rgb(34, 34, 34)
                            } else {
                                Color32::TRANSPARENT
                            })
                            .corner_radius(5.0)
                            .inner_margin(Margin::symmetric(6, 7))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    ui.add(
                                        AnimatedIcon::new(icon)
                                            .size(17.0)
                                            .trigger(Trigger::Active(prev_hov))
                                            .sense(egui::Sense::hover())
                                            .color(if prev_hov {
                                                RUST_ORANGE
                                            } else {
                                                Color32::from_rgb(175, 168, 162)
                                            }),
                                    );
                                    ui.add_space(6.0);
                                    ui.add_sized(
                                        Vec2::new(175.0, 18.0),
                                        egui::Label::new(
                                            RichText::new(name)
                                                .size(13.0)
                                                .strong()
                                                .color(Color32::from_rgb(238, 234, 230)),
                                        )
                                        .selectable(false),
                                    );
                                    ui.label(
                                        RichText::new(cmd)
                                            .monospace()
                                            .size(11.5)
                                            .color(Color32::from_rgb(130, 125, 120)),
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            let dot_color = if is_orange {
                                                RUST_ORANGE
                                            } else {
                                                Color32::from_rgb(82, 214, 146)
                                            };
                                            ui.add_sized(
                                                Vec2::new(44.0, 16.0),
                                                egui::Label::new(
                                                    RichText::new(tag)
                                                        .size(11.5)
                                                        .strong()
                                                        .color(Color32::from_rgb(185, 180, 175)),
                                                )
                                                .selectable(false),
                                            );
                                            let (dot_r, _) = ui.allocate_exact_size(
                                                Vec2::splat(8.0),
                                                egui::Sense::hover(),
                                            );
                                            ui.painter().circle_filled(dot_r.center(), 3.2, dot_color);
                                            ui.add_space(14.0);
                                            ui.label(
                                                RichText::new(size)
                                                    .size(11.5)
                                                    .color(Color32::from_rgb(138, 132, 126)),
                                            );
                                        },
                                    );
                                });
                            })
                            .response
                            .interact(egui::Sense::click())
                            .on_hover_cursor(CursorIcon::PointingHand);
                        let is_hov = row_resp.hovered();
                        ui.ctx().data_mut(|d| d.insert_temp(row_id, is_hov));
                        if row_resp.clicked() {
                            self.active_tab = tab;
                        }
                    }
                });
        });
    }

    fn render_settings_window(&mut self, ctx: &egui::Context) {
        let mut open = self.show_settings;
        let title = self
            .lang
            .tr("Configuración — FerriLSP", "Settings — FerriLSP", "Configuració — FerriLSP");

        egui::Window::new(title)
            .title_bar(false)
            .collapsible(false)
            .resizable(true)
            .default_width(640.0)
            .default_height(480.0)
            .min_width(540.0)
            .min_height(400.0)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .frame(
                Frame::NONE
                    .fill(Color32::from_rgb(24, 24, 24))
                    .corner_radius(10.0)
                    .inner_margin(Margin::same(16))
                    .stroke(Stroke::new(1.2_f32, RUST_ACCENT_BORDER)),
            )
            .show(ctx, |ui| {
                // Custom modal header with animated red-hover Close button
                ui.horizontal(|ui| {
                    paint_brand_mark(ui, 20.0);
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(title)
                            .strong()
                            .size(15.0)
                            .color(Color32::from_rgb(245, 240, 236)),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if animated_close_button(ui, "settings_close_btn") {
                            open = false;
                        }
                    });
                });
                ui.add_space(10.0);

                // 4 spacious Settings tabs: General | About | Licenses | References
                ui.horizontal(|ui| {
                    let tabs = [
                        (
                            SettingsTab::General,
                            self.lang.tr("General", "General", "General"),
                        ),
                        (
                            SettingsTab::About,
                            self.lang.tr("Acerca de", "About", "Quant a"),
                        ),
                        (
                            SettingsTab::Licenses,
                            self.lang.tr("Licencias", "Licenses", "Llicències"),
                        ),
                        (
                            SettingsTab::References,
                            self.lang.tr("Referencias", "References", "Referències"),
                        ),
                    ];
                    for (t, label) in tabs {
                        let sel = self.settings_tab == t;
                        let btn = egui::Button::new(
                            RichText::new(label)
                                .size(13.0)
                                .strong()
                                .color(if sel { Color32::WHITE } else { Color32::from_rgb(185, 180, 175) }),
                        )
                        .fill(if sel { RUST_ORANGE } else { Color32::from_rgb(36, 36, 36) })
                        .corner_radius(6.0);
                        if ui.add(btn).on_hover_cursor(CursorIcon::PointingHand).clicked() {
                            self.settings_tab = t;
                        }
                    }
                });
                ui.add_space(10.0);
                ui.separator();
                ui.add_space(10.0);

                match self.settings_tab {
                    SettingsTab::General => {
                        // 1. UI & Font Scale
                        ui.label(
                            RichText::new(self.lang.tr(
                                "Tamaño de letra e interfaz",
                                "Font & Interface Size",
                                "Mida de lletra i interfície",
                            ))
                            .strong()
                            .size(14.0)
                            .color(Color32::from_rgb(245, 240, 236)),
                        );
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::Slider::new(&mut self.ui_scale, 0.90..=1.50)
                                    .step_by(0.05)
                                    .custom_formatter(|v, _| format!("{}%", (v * 100.0).round() as i32)),
                            );
                            for (lbl, val) in [("100%", 1.00_f32), ("115%", 1.15), ("130%", 1.30), ("145%", 1.45)] {
                                if ui
                                    .selectable_label((self.ui_scale - val).abs() < 0.02, lbl)
                                    .on_hover_cursor(CursorIcon::PointingHand)
                                    .clicked()
                                {
                                    self.ui_scale = val;
                                }
                            }
                        });

                        ui.add_space(16.0);

                        // 2. Language
                        ui.label(
                            RichText::new(self.lang.tr("Idioma", "Language", "Idioma"))
                                .strong()
                                .size(14.0)
                                .color(Color32::from_rgb(245, 240, 236)),
                        );
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            for (choice, name) in [
                                (Lang::Es, "Castellano (ES)"),
                                (Lang::En, "English (EN)"),
                                (Lang::Ca, "Català (CA)"),
                            ] {
                                let sel = self.lang == choice;
                                let btn = egui::Button::new(
                                    RichText::new(name)
                                        .size(13.0)
                                        .color(if sel { Color32::WHITE } else { Color32::from_rgb(200, 195, 190) }),
                                )
                                .fill(if sel { RUST_ORANGE } else { Color32::from_rgb(36, 36, 36) })
                                .corner_radius(6.0);
                                if ui.add(btn).on_hover_cursor(CursorIcon::PointingHand).clicked() {
                                    self.lang = choice;
                                    self.status_banner = choice.status_ready().to_string();
                                }
                            }
                        });

                        ui.add_space(16.0);

                        // 3. Wayland desktop icon installer
                        ui.label(
                            RichText::new(self.lang.tr(
                                "Icono en Wayland (Linux)",
                                "Wayland App Icon (Linux)",
                                "Icona a Wayland (Linux)",
                            ))
                            .strong()
                            .size(14.0)
                            .color(Color32::from_rgb(245, 240, 236)),
                        );
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(self.lang.tr(
                                "Wayland busca un archivo .desktop con app_id 'ferrilsp' para mostrar el icono en la barra de tareas. Pulsa el botón para instalarlo automáticamente en tu usuario:",
                                "Wayland matches a .desktop file with app_id 'ferrilsp' to show the taskbar icon. Click below to install it automatically for your user:",
                                "Wayland busca un fitxer .desktop amb app_id 'ferrilsp' per mostrar la icona a la barra de tasques. Prem el botó per instal·lar-lo automàticament:",
                            ))
                            .size(12.0)
                            .color(Color32::from_rgb(165, 160, 155)),
                        );
                        ui.add_space(6.0);
                        let install_btn = egui::Button::new(
                            RichText::new(self.lang.tr(
                                "Instalar icono y lanzador de FerriLSP",
                                "Install FerriLSP Icon & Desktop Entry",
                                "Instal·lar icona i llançador de FerriLSP",
                            ))
                            .strong()
                            .color(Color32::WHITE),
                        )
                        .fill(RUST_ORANGE)
                        .corner_radius(6.0);
                        if ui
                            .add(install_btn)
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .clicked()
                        {
                            match install_wayland_desktop_icon() {
                                Ok(path) => {
                                    self.wayland_install_msg = Some(format!("✓ {}", path));
                                }
                                Err(err) => {
                                    self.wayland_install_msg = Some(format!("Error: {}", err));
                                }
                            }
                        }
                        if let Some(ref msg) = self.wayland_install_msg {
                            ui.add_space(4.0);
                            ui.label(
                                RichText::new(msg)
                                    .monospace()
                                    .size(11.5)
                                    .color(Color32::from_rgb(82, 214, 146)),
                            );
                        }
                    }
                    SettingsTab::About => {
                        Frame::NONE
                            .fill(Color32::from_rgb(18, 18, 18))
                            .corner_radius(8.0)
                            .inner_margin(Margin::same(16))
                            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(42, 42, 42)))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    paint_brand_mark(ui, 48.0);
                                    ui.add_space(12.0);
                                    ui.vertical(|ui| {
                                        ui.label(
                                            RichText::new("FerriLSP  v0.1.2")
                                                .strong()
                                                .size(20.0)
                                                .color(Color32::from_rgb(248, 244, 240)),
                                        );
                                        ui.label(
                                            RichText::new(self.lang.tr(
                                                "Suite de 13 servidores LSP independientes en 100% Safe Rust + Laboratorio visual",
                                                "Suite of 13 standalone LSP servers in 100% Safe Rust + Visual Studio",
                                                "Suite de 13 servidors LSP independents en 100% Safe Rust + Laboratori visual",
                                            ))
                                            .size(13.0)
                                            .color(Color32::from_rgb(185, 180, 175)),
                                        );
                                        ui.add_space(4.0);
                                        ui.label(
                                            RichText::new(self.lang.tr(
                                                "Licencia: MIT OR Apache-2.0  •  100% Rust seguro en memoria  •  LSP 3.18",
                                                "License: MIT OR Apache-2.0  •  100% Memory-Safe Rust  •  LSP 3.18",
                                                "Llicència: MIT OR Apache-2.0  •  100% Rust segur en memòria  •  LSP 3.18",
                                            ))
                                            .size(12.0)
                                            .color(RUST_ORANGE),
                                        );
                                    });
                                });
                            });
                        ui.add_space(12.0);
                        ui.label(
                            RichText::new(self.lang.tr(
                                "Cada servidor LSP se compila en su propio binario nativo (~480 KB) sin dependencias de Node.js, JVM ni Python, listo para usarse por --stdio en Openidea, Neovim, Helix, Zed y VS Code.",
                                "Each LSP server compiles into its own native binary (~480 KB) with zero Node.js, JVM, or Python dependencies, ready to run over --stdio in Openidea, Neovim, Helix, Zed, and VS Code.",
                                "Cada servidor LSP es compila en el seu propi binari natiu (~480 KB) sense dependències de Node.js, JVM ni Python, llest per usar-se via --stdio a Openidea, Neovim, Helix, Zed i VS Code.",
                            ))
                            .size(13.0)
                            .color(Color32::from_rgb(200, 195, 190)),
                        );
                    }
                    SettingsTab::Licenses => {
                        ui.label(
                            RichText::new(self.lang.tr(
                                "Dependencias de Rust y Licencias",
                                "Rust Dependencies & Licenses",
                                "Dependències de Rust i Llicències",
                            ))
                            .strong()
                            .size(14.0)
                            .color(Color32::from_rgb(240, 236, 232)),
                        );
                        ui.add_space(6.0);

                        let deps = [
                            ("eframe", "0.38.1", "MIT OR Apache-2.0", "Native desktop app framework"),
                            ("egui", "0.38.1", "MIT OR Apache-2.0", "Immediate-mode GUI library"),
                            ("animateicons", "0.1.2", "MIT", "Animated vector icons (1,500 icons)"),
                            ("animateicons-egui", "0.1.2", "MIT", "egui widget & renderer for AnimateIcons"),
                            ("animateicons-core", "0.1.2", "MIT", "Framework-agnostic vector animation engine"),
                            ("serde", "1.0", "MIT OR Apache-2.0", "Serialization / deserialization framework"),
                            ("serde_json", "1.0", "MIT OR Apache-2.0", "JSON-RPC 2.0 & LSP message parser"),
                            ("image", "0.25", "MIT OR Apache-2.0", "PNG encoding for icons & screenshots"),
                            ("thiserror", "2.0", "MIT OR Apache-2.0", "Structured error types"),
                            ("kurbo", "0.13", "Apache-2.0 OR MIT", "2D Bézier vector curve geometry"),
                            ("winit", "0.30", "Apache-2.0", "Cross-platform windowing (Wayland/X11)"),
                            ("glow", "0.17", "MIT OR Apache-2.0", "OpenGL rendering backend"),
                            ("accesskit", "0.25", "Apache-2.0 OR MIT", "OS accessibility integration"),
                        ];

                        ScrollArea::vertical()
                            .id_salt("about_deps_scroll")
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                Frame::NONE
                                    .fill(Color32::from_rgb(18, 18, 18))
                                    .corner_radius(6.0)
                                    .inner_margin(Margin::same(12))
                                    .stroke(Stroke::new(1.0_f32, Color32::from_rgb(42, 42, 42)))
                                    .show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        egui::Grid::new("about_deps_grid")
                                            .num_columns(3)
                                            .striped(true)
                                            .min_col_width(140.0)
                                            .spacing([18.0, 7.0])
                                            .show(ui, |ui| {
                                                ui.label(
                                                    RichText::new("Crate")
                                                        .strong()
                                                        .size(12.0)
                                                        .color(Color32::from_rgb(175, 170, 165)),
                                                );
                                                ui.label(
                                                    RichText::new(self.lang.tr("Licencia", "License", "Llicència"))
                                                        .strong()
                                                        .size(12.0)
                                                        .color(Color32::from_rgb(175, 170, 165)),
                                                );
                                                ui.label(
                                                    RichText::new(self.lang.tr("Descripción", "Description", "Descripció"))
                                                        .strong()
                                                        .size(12.0)
                                                        .color(Color32::from_rgb(175, 170, 165)),
                                                );
                                                ui.end_row();

                                                for (name, ver, lic, desc) in deps {
                                                    ui.label(
                                                        RichText::new(format!("{} {}", name, ver))
                                                            .monospace()
                                                            .strong()
                                                            .size(11.5)
                                                            .color(Color32::from_rgb(235, 230, 225)),
                                                    );
                                                    ui.label(
                                                        RichText::new(lic)
                                                            .size(11.5)
                                                            .color(Color32::from_rgb(82, 214, 146)),
                                                    );
                                                    ui.label(
                                                        RichText::new(desc)
                                                            .size(11.5)
                                                            .color(Color32::from_rgb(160, 155, 150)),
                                                    );
                                                    ui.end_row();
                                                }
                                            });
                                    });
                            });
                    }
                    SettingsTab::References => {
                        ui.label(
                            RichText::new(self.lang.tr(
                                "Repositorios LSP de referencia (proyectos originales)",
                                "Reference LSP Repositories (upstream originals)",
                                "Repositoris LSP de referència (projectes originals)",
                            ))
                            .strong()
                            .size(14.0)
                            .color(Color32::from_rgb(240, 236, 232)),
                        );
                        ui.add_space(6.0);

                        let ref_repos = [
                            ("TypeScript", "typescript-language-server", "https://github.com/typescript-language-server/typescript-language-server"),
                            ("YAML", "redhat-developer/yaml-language-server", "https://github.com/redhat-developer/yaml-language-server"),
                            ("Tailwind CSS", "tailwindlabs/tailwindcss-intellisense", "https://github.com/tailwindlabs/tailwindcss-intellisense"),
                            ("SQL", "sqls-server/sqls", "https://github.com/sqls-server/sqls"),
                            ("Bash / Shell", "bash-lsp/bash-language-server", "https://github.com/bash-lsp/bash-language-server"),
                            ("HTML/CSS/JSON/ESLint", "hrsh7th/vscode-langservers-extracted", "https://github.com/hrsh7th/vscode-langservers-extracted"),
                            ("Dockerfile", "rcjsuen/dockerfile-language-server-nodejs", "https://github.com/rcjsuen/dockerfile-language-server-nodejs"),
                            ("Markdown", "artempyanykh/marksman", "https://github.com/artempyanykh/marksman"),
                            ("XML", "eclipse-lemminx/lemminx", "https://github.com/eclipse-lemminx/lemminx"),
                            ("Laravel / Blade", "laravel/lsp", "https://github.com/laravel/lsp"),
                            ("PHP (Externo Rust)", "samehelhawary/phoxite", "https://github.com/samehelhawary/phoxite"),
                            ("TOML (Externo Rust)", "tamasfe/taplo", "https://github.com/tamasfe/taplo"),
                        ];

                        ScrollArea::vertical()
                            .id_salt("about_repos_scroll")
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                Frame::NONE
                                    .fill(Color32::from_rgb(18, 18, 18))
                                    .corner_radius(6.0)
                                    .inner_margin(Margin::same(12))
                                    .stroke(Stroke::new(1.0_f32, Color32::from_rgb(42, 42, 42)))
                                    .show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        egui::Grid::new("about_repos_grid")
                                            .num_columns(2)
                                            .striped(true)
                                            .min_col_width(180.0)
                                            .spacing([20.0, 7.0])
                                            .show(ui, |ui| {
                                                ui.label(
                                                    RichText::new(self.lang.tr("Lenguaje", "Language", "Llenguatge"))
                                                        .strong()
                                                        .size(12.0)
                                                        .color(Color32::from_rgb(175, 170, 165)),
                                                );
                                                ui.label(
                                                    RichText::new(self.lang.tr("Repositorio", "Repository", "Repositori"))
                                                        .strong()
                                                        .size(12.0)
                                                        .color(Color32::from_rgb(175, 170, 165)),
                                                );
                                                ui.end_row();

                                                for (lang_lbl, repo_name, url) in ref_repos {
                                                    ui.label(
                                                        RichText::new(lang_lbl)
                                                            .strong()
                                                            .size(12.0)
                                                            .color(Color32::from_rgb(235, 230, 225)),
                                                    );
                                                    ui.hyperlink_to(
                                                        RichText::new(repo_name)
                                                            .monospace()
                                                            .size(12.0)
                                                            .color(Color32::from_rgb(96, 185, 250)),
                                                        url,
                                                    );
                                                    ui.end_row();
                                                }
                                            });
                                    });
                            });
                    }
                }
            });
        self.show_settings = open;
    }

    fn render_playground(&mut self, ui: &mut egui::Ui) {
        let (parse_us, sym_count, diag_count, err_count) =
            if let Some(doc) = self.server.documents.get(DEMO_URI) {
                let errs = doc
                    .analysis
                    .diagnostics
                    .iter()
                    .filter(|d| d.severity == Some(DiagnosticSeverity::Error as u32))
                    .count();
                (
                    doc.analysis.parse_time_us,
                    doc.analysis.symbols.len(),
                    doc.analysis.diagnostics.len(),
                    errs,
                )
            } else {
                (0, 0, 0, 0)
            };
        render_lsp_stats_bar(
            ui,
            self.lang,
            "TypeScript LSP",
            "ts-lsp-rust",
            parse_us,
            sym_count,
            diag_count,
            err_count,
        );
        ui.add_space(10.0);

        ui.columns(2, |cols| {
            // LEFT COLUMN: Interactive TypeScript Editor
            let left = &mut cols[0];
            card_frame().show(left, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(self.lang.ts_editor_title())
                            .strong()
                            .size(14.0)
                            .color(Color32::from_rgb(226, 232, 240)),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button(self.lang.btn_format()).clicked() {
                            self.format_document();
                        }
                        if ui
                            .selectable_label(self.selected_sample == 2, self.lang.sample_generics())
                            .clicked()
                        {
                            self.load_sample(2);
                        }
                        if ui
                            .selectable_label(self.selected_sample == 1, self.lang.sample_errors())
                            .clicked()
                        {
                            self.load_sample(1);
                        }
                        if ui
                            .selectable_label(self.selected_sample == 0, self.lang.sample_api())
                            .clicked()
                        {
                            self.load_sample(0);
                        }
                    });
                });
                ui.add_space(6.0);
                ui.separator();
                ui.add_space(6.0);

                let mut layouter = |ui: &egui::Ui, buf: &dyn egui::TextBuffer, wrap_width: f32| {
                    let mut job = highlight_typescript(buf.as_str());
                    job.wrap.max_width = wrap_width;
                    ui.painter().layout_job(job)
                };

                ScrollArea::vertical()
                    .id_salt("editor_scroll")
                    .max_height(ui.available_height() - 10.0)
                    .show(ui, |ui| {
                        let resp = ui.add_sized(
                            Vec2::new(ui.available_width(), ui.available_height().max(460.0)),
                            TextEdit::multiline(&mut self.code)
                                .font(FontId::monospace(13.0))
                                .code_editor()
                                .lock_focus(true)
                                .layouter(&mut layouter),
                        );
                        if resp.changed() {
                            self.sync_document();
                            self.status_banner = format!(
                                "Sincronizado v{} — análisis en tiempo real completado",
                                self.doc_version
                            );
                        }
                    });
            });

            // RIGHT COLUMN: Live LSP Inspector (Diagnostics, Symbols, Hover, Completions)
            let right = &mut cols[1];
            ScrollArea::vertical()
                .id_salt("inspector_scroll")
                .show(right, |ui| {
                    // 1. Diagnostics Card
                    card_frame().show(ui, |ui| {
                        ui.label(
                            RichText::new(self.lang.ts_diags_title())
                                .strong()
                                .size(14.0)
                                .color(Color32::from_rgb(248, 250, 252)),
                        );
                        ui.add_space(6.0);
                        let diags: Vec<_> = self
                            .server
                            .documents
                            .get(DEMO_URI)
                            .map(|d| d.analysis.diagnostics.clone())
                            .unwrap_or_default();

                        if diags.is_empty() {
                            ui.label(
                                RichText::new(self.lang.no_errors_msg())
                                    .color(Color32::from_rgb(52, 211, 153)),
                            );
                        } else {
                            let mut pending_fix: Option<(String, u32, u32)> = None;
                            for diag in &diags {
                                let (label, bg, fg) = match diag.severity {
                                    Some(1) => (
                                        self.lang.sev_error(),
                                        Color32::from_rgb(127, 29, 29),
                                        Color32::from_rgb(254, 202, 202),
                                    ),
                                    Some(2) => (
                                        self.lang.sev_warn(),
                                        Color32::from_rgb(120, 53, 15),
                                        Color32::from_rgb(253, 230, 138),
                                    ),
                                    _ => (
                                        self.lang.sev_hint(),
                                        Color32::from_rgb(30, 58, 138),
                                        Color32::from_rgb(191, 219, 254),
                                    ),
                                };
                                ui.horizontal_wrapped(|ui| {
                                    badge(ui, label, bg, fg);
                                    if let Some(ref code) = diag.code {
                                        ui.label(
                                            RichText::new(format!(
                                                "[{}] L{}:{}",
                                                code,
                                                diag.range.start.line + 1,
                                                diag.range.start.character + 1
                                            ))
                                            .monospace()
                                            .size(11.5)
                                            .color(Color32::from_rgb(148, 163, 184)),
                                        );
                                    }
                                    ui.label(
                                        RichText::new(&diag.message)
                                            .size(12.5)
                                            .color(Color32::from_rgb(226, 232, 240)),
                                    );
                                    if matches!(diag.code.as_deref(), Some("TS7006") | Some("TS6133"))
                                    {
                                        if ui.small_button("Quick-Fix").clicked() {
                                            if let Some(ref code) = diag.code {
                                                pending_fix = Some((
                                                    code.clone(),
                                                    diag.range.start.line,
                                                    diag.range.start.character,
                                                ));
                                            }
                                        }
                                    }
                                });
                                ui.add_space(4.0);
                            }
                            if let Some((code, line, col)) = pending_fix {
                                self.apply_quick_fix(&code, line, col);
                            }
                        }
                    });

                    ui.add_space(10.0);

                    // 2. Symbols + Live Hover Card
                    card_frame().show(ui, |ui| {
                        ui.label(
                            RichText::new(self.lang.ts_symbols_title())
                                .strong()
                                .size(14.0)
                                .color(Color32::from_rgb(248, 250, 252)),
                        );
                        ui.add_space(6.0);

                        let syms: Vec<_> = self
                            .server
                            .documents
                            .get(DEMO_URI)
                            .map(|d| {
                                d.analysis
                                    .symbols
                                    .iter()
                                    .map(|s| {
                                        (
                                            s.name.clone(),
                                            s.kind.label(),
                                            s.detail.clone(),
                                            s.selection_range.start.line + 1,
                                        )
                                    })
                                    .collect::<Vec<_>>()
                            })
                            .unwrap_or_default();

                        let mut clicked_idx = None;
                        for (idx, (name, kind_lbl, detail, line_no)) in syms.iter().enumerate() {
                            let is_sel = self.selected_symbol_idx == Some(idx);
                            ui.horizontal(|ui| {
                                badge(
                                    ui,
                                    kind_lbl,
                                    Color32::from_rgb(49, 46, 129),
                                    Color32::from_rgb(199, 210, 254),
                                );
                                if ui
                                    .selectable_label(
                                        is_sel,
                                        RichText::new(name)
                                            .monospace()
                                            .strong()
                                            .color(Color32::from_rgb(226, 232, 240)),
                                    )
                                    .clicked()
                                {
                                    clicked_idx = Some(idx);
                                }
                                ui.label(
                                    RichText::new(format!("L{}", line_no))
                                        .size(11.0)
                                        .color(Color32::from_rgb(100, 116, 139)),
                                );
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(detail)
                                            .monospace()
                                            .size(11.5)
                                            .color(Color32::from_rgb(148, 163, 184)),
                                    )
                                    .truncate(),
                                );
                            });
                        }
                        if let Some(idx) = clicked_idx {
                            self.inspect_symbol_by_index(idx);
                        }

                        if !self.hover_preview.is_empty() {
                            ui.add_space(8.0);
                            Frame::NONE
                                .fill(Color32::from_rgb(15, 23, 42))
                                .corner_radius(6.0)
                                .inner_margin(Margin::same(10))
                                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(56, 189, 248)))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            RichText::new(self.lang.hover_response_title())
                                                .strong()
                                                .size(12.0)
                                                .color(Color32::from_rgb(56, 189, 248)),
                                        );
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                ui.label(
                                                    RichText::new(
                                                        self.lang.references_label(self.references_count),
                                                    )
                                                    .size(11.5)
                                                    .color(Color32::from_rgb(167, 139, 250)),
                                                );
                                            },
                                        );
                                    });
                                    ui.add_space(4.0);
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(&self.hover_preview)
                                                .monospace()
                                                .size(12.0)
                                                .color(Color32::from_rgb(226, 232, 240)),
                                        )
                                        .wrap(),
                                    );
                                });
                        }
                    });

                    ui.add_space(10.0);

                    // 3. Autocompletion & Inlay Hints Card
                    card_frame().show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(self.lang.completions_title())
                                    .strong()
                                    .size(14.0)
                                    .color(Color32::from_rgb(248, 250, 252)),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let resp = ui.add(
                                    TextEdit::singleline(&mut self.completion_query)
                                        .desired_width(120.0)
                                        .hint_text(self.lang.filter_symbol_hint()),
                                );
                                if resp.changed() {
                                    self.run_completion_query();
                                }
                            });
                        });
                        ui.add_space(6.0);
                        for (name, detail) in self.completion_results.iter().take(6) {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(format!("▸ {}", name))
                                        .monospace()
                                        .color(Color32::from_rgb(52, 211, 153)),
                                );
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(detail)
                                            .size(11.5)
                                            .color(Color32::from_rgb(148, 163, 184)),
                                    )
                                    .truncate(),
                                );
                            });
                        }

                        if let Some(doc) = self.server.documents.get(DEMO_URI) {
                            if !doc.analysis.inlay_hints.is_empty() {
                                ui.add_space(6.0);
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(
                                        RichText::new(self.lang.inferred_types_label())
                                            .size(12.0)
                                            .strong()
                                            .color(Color32::from_rgb(148, 163, 184)),
                                    );
                                    for hint in doc.analysis.inlay_hints.iter().take(6) {
                                        badge(
                                            ui,
                                            &format!("L{} {}", hint.position.line + 1, hint.label),
                                            Color32::from_rgb(30, 41, 59),
                                            Color32::from_rgb(125, 211, 252),
                                        );
                                    }
                                });
                            }
                        }
                    });

                    ui.add_space(10.0);

                    // 4. Openidea Configuration Card for TypeScript LSP
                    card_frame().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(
                            RichText::new(self.lang.openidea_config_title())
                                .strong()
                                .size(13.5)
                                .color(Color32::from_rgb(134, 239, 172)),
                        );
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(self.lang.openidea_fields("ts-lsp-rust", "typescript"))
                                .monospace()
                                .size(11.5)
                                .color(Color32::from_rgb(203, 213, 225)),
                        );
                    });
                });
        });
    }

    fn render_yaml_playground(&mut self, ui: &mut egui::Ui) {
        let (parse_us, sym_count, diag_count, err_count) =
            if let Some(doc) = self.yaml_server.documents.get(DEMO_YAML_URI) {
                let errs = doc
                    .analysis
                    .diagnostics
                    .iter()
                    .filter(|d| d.severity == Some(DiagnosticSeverity::Error as u32))
                    .count();
                (
                    doc.analysis.parse_time_us,
                    doc.analysis.symbols.len(),
                    doc.analysis.diagnostics.len(),
                    errs,
                )
            } else {
                (0, 0, 0, 0)
            };
        render_lsp_stats_bar(
            ui,
            self.lang,
            "YAML LSP",
            "yaml-lsp-rust",
            parse_us,
            sym_count,
            diag_count,
            err_count,
        );
        ui.add_space(10.0);

        ui.columns(2, |cols| {
            // LEFT: YAML live editor
            card_frame().show(&mut cols[0], |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(self.lang.yaml_editor_title())
                            .strong()
                            .size(14.0)
                            .color(Color32::from_rgb(226, 232, 240)),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button(self.lang.btn_format_yaml()).clicked() {
                            let req_id = self.next_id();
                            let resps = self.yaml_server.handle_message(JsonRpcMessage {
                                jsonrpc: "2.0".to_string(),
                                id: Some(json!(req_id)),
                                method: Some("textDocument/formatting".to_string()),
                                params: Some(json!({
                                    "textDocument": { "uri": DEMO_YAML_URI },
                                    "options": { "tabSize": 2 }
                                })),
                                result: None,
                                error: None,
                            });
                            if let Some(new_text) = resps
                                .first()
                                .and_then(|r| r.result.as_ref())
                                .and_then(|v| v.as_array())
                                .and_then(|a| a.first())
                                .and_then(|e| e.get("newText"))
                                .and_then(|s| s.as_str())
                            {
                                self.yaml_code = new_text.to_string();
                                self.yaml_version += 1;
                                self.yaml_server.handle_message(JsonRpcMessage::notification(
                                    "textDocument/didChange",
                                    json!({
                                        "textDocument": { "uri": DEMO_YAML_URI, "version": self.yaml_version },
                                        "contentChanges": [{ "text": self.yaml_code }]
                                    }),
                                ));
                                self.status_banner = "YAML formateado vía yaml-lsp-rust".to_string();
                            }
                        }
                    });
                });
                ui.add_space(6.0);
                ui.separator();
                ui.add_space(6.0);

                let mut yaml_layouter = |ui: &egui::Ui, buf: &dyn egui::TextBuffer, wrap_width: f32| {
                    let mut job = highlight_yaml(buf.as_str());
                    job.wrap.max_width = wrap_width;
                    ui.painter().layout_job(job)
                };

                ScrollArea::vertical()
                    .id_salt("yaml_editor_scroll")
                    .max_height(ui.available_height() - 10.0)
                    .show(ui, |ui| {
                        let resp = ui.add_sized(
                            Vec2::new(ui.available_width(), ui.available_height().max(460.0)),
                            TextEdit::multiline(&mut self.yaml_code)
                                .font(FontId::monospace(13.0))
                                .code_editor()
                                .lock_focus(true)
                                .layouter(&mut yaml_layouter),
                        );
                        if resp.changed() {
                            self.yaml_version += 1;
                            self.yaml_server.handle_message(JsonRpcMessage::notification(
                                "textDocument/didChange",
                                json!({
                                    "textDocument": { "uri": DEMO_YAML_URI, "version": self.yaml_version },
                                    "contentChanges": [{ "text": self.yaml_code }]
                                }),
                            ));
                            self.status_banner = format!("YAML sincronizado v{}", self.yaml_version);
                        }
                    });
            });

            // RIGHT: YAML Diagnostics, Symbols, Anchors & Openidea config
            ScrollArea::vertical()
                .id_salt("yaml_inspector_scroll")
                .show(&mut cols[1], |ui| {
                    card_frame().show(ui, |ui| {
                        ui.label(
                            RichText::new(self.lang.yaml_diags_title())
                                .strong()
                                .size(14.0)
                                .color(Color32::from_rgb(248, 250, 252)),
                        );
                        ui.add_space(6.0);
                        let (diags, parse_us, schema_url) = self
                            .yaml_server
                            .documents
                            .get(DEMO_YAML_URI)
                            .map(|d| {
                                (
                                    d.analysis.diagnostics.clone(),
                                    d.analysis.parse_time_us,
                                    d.analysis.schema_url.clone(),
                                )
                            })
                            .unwrap_or_default();

                        if let Some(schema) = schema_url {
                            ui.label(
                                RichText::new(self.lang.yaml_schema_detected(&schema))
                                    .size(11.5)
                                    .color(Color32::from_rgb(56, 189, 248)),
                            );
                            ui.add_space(4.0);
                        }

                        if diags.is_empty() {
                            ui.label(
                                RichText::new(self.lang.yaml_valid_msg(parse_us))
                                    .color(Color32::from_rgb(52, 211, 153)),
                            );
                        } else {
                            for diag in &diags {
                                ui.horizontal_wrapped(|ui| {
                                    badge(
                                        ui,
                                        diag.code.as_deref().unwrap_or("YAML"),
                                        Color32::from_rgb(127, 29, 29),
                                        Color32::from_rgb(254, 202, 202),
                                    );
                                    ui.label(
                                        RichText::new(format!(
                                            "L{}:{} {}",
                                            diag.range.start.line + 1,
                                            diag.range.start.character + 1,
                                            diag.message
                                        ))
                                        .size(12.0)
                                        .color(Color32::from_rgb(226, 232, 240)),
                                    );
                                });
                            }
                        }
                    });

                    ui.add_space(10.0);

                    card_frame().show(ui, |ui| {
                        ui.label(
                            RichText::new(self.lang.yaml_symbols_title())
                                .strong()
                                .size(14.0)
                                .color(Color32::from_rgb(248, 250, 252)),
                        );
                        ui.add_space(6.0);
                        let syms: Vec<_> = self
                            .yaml_server
                            .documents
                            .get(DEMO_YAML_URI)
                            .map(|d| {
                                d.analysis
                                    .symbols
                                    .iter()
                                    .map(|s| {
                                        (
                                            s.full_path.clone(),
                                            s.value_type.clone(),
                                            s.value_preview.clone(),
                                            s.selection_range.start,
                                        )
                                    })
                                    .collect::<Vec<_>>()
                            })
                            .unwrap_or_default();

                        let mut hover_pos = None;
                        for (path, vtype, preview, pos) in &syms {
                            ui.horizontal(|ui| {
                                badge(
                                    ui,
                                    vtype,
                                    Color32::from_rgb(30, 58, 138),
                                    Color32::from_rgb(191, 219, 254),
                                );
                                if ui
                                    .selectable_label(
                                        false,
                                        RichText::new(path)
                                            .monospace()
                                            .strong()
                                            .color(Color32::from_rgb(226, 232, 240)),
                                    )
                                    .clicked()
                                {
                                    hover_pos = Some(*pos);
                                }
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(preview)
                                            .monospace()
                                            .size(11.5)
                                            .color(Color32::from_rgb(148, 163, 184)),
                                    )
                                    .truncate(),
                                );
                            });
                        }
                        if let Some(pos) = hover_pos {
                            let req_id = self.next_id();
                            let resps = self.yaml_server.handle_message(JsonRpcMessage {
                                jsonrpc: "2.0".to_string(),
                                id: Some(json!(req_id)),
                                method: Some("textDocument/hover".to_string()),
                                params: Some(json!({
                                    "textDocument": { "uri": DEMO_YAML_URI },
                                    "position": pos
                                })),
                                result: None,
                                error: None,
                            });
                            self.yaml_hover_preview = resps
                                .first()
                                .and_then(|r| r.result.as_ref())
                                .and_then(|v| v.get("contents"))
                                .and_then(|c| c.get("value"))
                                .and_then(|s| s.as_str())
                                .unwrap_or_default()
                                .to_string();
                        }
                        if !self.yaml_hover_preview.is_empty() {
                            ui.add_space(6.0);
                            Frame::NONE
                                .fill(Color32::from_rgb(15, 23, 42))
                                .corner_radius(6.0)
                                .inner_margin(Margin::same(8))
                                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(56, 189, 248)))
                                .show(ui, |ui| {
                                    ui.label(
                                        RichText::new(&self.yaml_hover_preview)
                                            .monospace()
                                            .size(12.0)
                                            .color(Color32::from_rgb(226, 232, 240)),
                                    );
                                });
                        }
                    });

                    ui.add_space(10.0);

                    card_frame().show(ui, |ui| {
                        ui.label(
                            RichText::new(self.lang.openidea_config_title())
                                .strong()
                                .size(13.5)
                                .color(Color32::from_rgb(134, 239, 172)),
                        );
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(self.lang.openidea_fields("yaml-lsp-rust", "yaml"))
                                .monospace()
                                .size(11.5)
                                .color(Color32::from_rgb(203, 213, 225)),
                        );
                    });
                });
        });
    }

    fn render_engine_space(&mut self, ui: &mut egui::Ui, idx: usize) {
        let langs = [
            ("Tailwind CSS", "tailwind-lsp-rust", "tailwindcss", "card.tsx"),
            ("SQL", "sql-lsp-rust", "sql", "schema.sql"),
            ("Bash / Shell", "bash-lsp-rust", "bash", "deploy.sh"),
            ("HTML", "html-lsp-rust", "html", "index.html"),
            ("CSS", "css-lsp-rust", "css", "styles.css"),
            ("JSON", "json-lsp-rust", "json", "package.json"),
            ("ESLint", "eslint-lsp-rust", "javascript / typescript", "app.js"),
            ("Dockerfile", "dockerfile-lsp-rust", "dockerfile", "Dockerfile"),
            ("Markdown", "markdown-lsp-rust", "markdown", "README.md"),
            ("XML", "xml-lsp-rust", "xml", "pom.xml"),
            ("Laravel / Blade", "laravel-lsp-rust", "blade / php", "home.blade.php"),
        ];

        let (label, bin_name, lang_id, file_name) = langs[idx];

        let err_count = self.suite_analyses[idx]
            .diagnostics
            .iter()
            .filter(|d| d.severity == Some(DiagnosticSeverity::Error as u32))
            .count();
        render_lsp_stats_bar(
            ui,
            self.lang,
            label,
            bin_name,
            self.suite_analyses[idx].parse_time_us,
            self.suite_analyses[idx].symbols.len(),
            self.suite_analyses[idx].diagnostics.len(),
            err_count,
        );
        ui.add_space(10.0);

        ui.columns(2, |cols| {
            card_frame().show(&mut cols[0], |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("{} — {}", label, file_name))
                            .strong()
                            .size(14.0)
                            .color(Color32::from_rgb(226, 232, 240)),
                    );
                });
                ui.add_space(6.0);
                ui.separator();
                ui.add_space(6.0);

                let mut engine_layouter = |ui: &egui::Ui, buf: &dyn egui::TextBuffer, wrap_width: f32| {
                    let string = buf.as_str();
                    let mut job = match idx {
                        0 | 3 | 9 => highlight_html(string),
                        1 => highlight_sql(string),
                        2 => highlight_bash(string),
                        4 => highlight_css(string),
                        5 => highlight_json(string),
                        6 => highlight_typescript(string),
                        7 => highlight_dockerfile(string),
                        8 => highlight_markdown(string),
                        _ => highlight_laravel(string),
                    };
                    job.wrap.max_width = wrap_width;
                    ui.painter().layout_job(job)
                };

                ScrollArea::vertical()
                    .id_salt(("engine_editor_scroll", idx))
                    .max_height(ui.available_height() - 10.0)
                    .show(ui, |ui| {
                        let resp = ui.add_sized(
                            Vec2::new(ui.available_width(), ui.available_height().max(440.0)),
                            TextEdit::multiline(&mut self.suite_codes[idx])
                                .font(FontId::monospace(13.0))
                                .code_editor()
                                .lock_focus(true)
                                .layouter(&mut engine_layouter),
                        );
                        if resp.changed() {
                            self.suite_analyses[idx] = analyze_suite(idx, &self.suite_codes[idx]);
                        }
                    });
            });

            ScrollArea::vertical()
                .id_salt(("engine_inspector_scroll", idx))
                .show(&mut cols[1], |ui| {
                    card_frame().show(ui, |ui| {
                        ui.label(
                            RichText::new(self.lang.engine_diags_title(bin_name))
                                .strong()
                                .size(14.0)
                                .color(Color32::from_rgb(248, 250, 252)),
                        );
                        ui.add_space(6.0);
                        if self.suite_analyses[idx].diagnostics.is_empty() {
                            ui.label(
                                RichText::new(self.lang.no_errors_msg())
                                    .color(Color32::from_rgb(52, 211, 153)),
                            );
                        } else {
                            for diag in &self.suite_analyses[idx].diagnostics {
                                ui.horizontal_wrapped(|ui| {
                                    badge(
                                        ui,
                                        diag.code.as_deref().unwrap_or("LSP"),
                                        Color32::from_rgb(120, 53, 15),
                                        Color32::from_rgb(253, 230, 138),
                                    );
                                    ui.label(
                                        RichText::new(format!(
                                            "L{}:{} {}",
                                            diag.range.start.line + 1,
                                            diag.range.start.character + 1,
                                            diag.message
                                        ))
                                        .size(12.0)
                                        .color(Color32::from_rgb(226, 232, 240)),
                                    );
                                });
                            }
                        }
                    });

                    ui.add_space(10.0);

                    card_frame().show(ui, |ui| {
                        ui.label(
                            RichText::new(
                                self.lang
                                    .detected_symbols_title(self.suite_analyses[idx].symbols.len()),
                            )
                            .strong()
                            .size(14.0)
                            .color(Color32::from_rgb(248, 250, 252)),
                        );
                        ui.add_space(6.0);
                        for sym in self.suite_analyses[idx].symbols.iter().take(12) {
                            ui.horizontal(|ui| {
                                badge(
                                    ui,
                                    sym.kind.label(),
                                    Color32::from_rgb(49, 46, 129),
                                    Color32::from_rgb(199, 210, 254),
                                );
                                ui.label(
                                    RichText::new(&sym.name)
                                        .monospace()
                                        .strong()
                                        .color(Color32::from_rgb(226, 232, 240)),
                                );
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(&sym.detail)
                                            .size(11.5)
                                            .color(Color32::from_rgb(148, 163, 184)),
                                    )
                                    .truncate(),
                                );
                            });
                        }
                    });

                    ui.add_space(10.0);

                    card_frame().show(ui, |ui| {
                        ui.label(
                            RichText::new(self.lang.openidea_config_title())
                                .strong()
                                .size(13.5)
                                .color(Color32::from_rgb(134, 239, 172)),
                        );
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(self.lang.openidea_fields(bin_name, lang_id))
                                .monospace()
                                .size(11.5)
                                .color(Color32::from_rgb(203, 213, 225)),
                        );
                    });
                });
        });
    }

    fn render_external_readme(&self, ui: &mut egui::Ui, repo_url: &str, readme_md: &str) {
        ScrollArea::vertical().show(ui, |ui| {
            card_frame().show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(self.lang.github_repo_label())
                            .strong()
                            .size(13.5)
                            .color(Color32::from_rgb(148, 163, 184)),
                    );
                    ui.hyperlink_to(
                        RichText::new(repo_url)
                            .size(13.5)
                            .strong()
                            .color(Color32::from_rgb(56, 189, 248)),
                        repo_url,
                    );
                });
                ui.add_space(10.0);
                ui.separator();
                ui.add_space(10.0);
                crate::markdown_view::render_markdown(ui, readme_md);
            });
        });
    }

    fn render_wire_monitor(&mut self, ui: &mut egui::Ui) {
        ui.columns(2, |cols| {
            card_frame().show(&mut cols[0], |ui| {
                ui.label(
                    RichText::new(self.lang.wire_title())
                        .strong()
                        .size(15.0)
                        .color(Color32::from_rgb(248, 250, 252)),
                );
                ui.label(
                    RichText::new(self.lang.wire_subtitle())
                        .size(12.0)
                        .color(Color32::from_rgb(148, 163, 184)),
                );
                ui.add_space(8.0);
                ScrollArea::vertical().id_salt("wire_list").show(ui, |ui| {
                    for entry in self.server.wire_log.iter().rev() {
                        let is_req = entry.direction == "Client -> Server";
                        let is_sel = self.selected_wire_seq == Some(entry.seq);
                        ui.horizontal(|ui| {
                            badge(
                                ui,
                                if is_req { "REQ ->" } else { "<- RES" },
                                if is_req {
                                    Color32::from_rgb(30, 58, 138)
                                } else {
                                    Color32::from_rgb(20, 83, 45)
                                },
                                Color32::WHITE,
                            );
                            if ui
                                .selectable_label(
                                    is_sel,
                                    RichText::new(format!("#{} {}", entry.seq, entry.method))
                                        .monospace()
                                        .color(Color32::from_rgb(226, 232, 240)),
                                )
                                .clicked()
                            {
                                self.selected_wire_seq = Some(entry.seq);
                            }
                            if entry.latency_us > 0 {
                                ui.label(
                                    RichText::new(format!("{} µs", entry.latency_us))
                                        .size(11.0)
                                        .color(Color32::from_rgb(52, 211, 153)),
                                );
                            }
                        });
                    }
                });
            });

            card_frame().show(&mut cols[1], |ui| {
                ui.label(
                    RichText::new(self.lang.wire_payload_title())
                        .strong()
                        .size(15.0)
                        .color(Color32::from_rgb(248, 250, 252)),
                );
                ui.add_space(8.0);
                if let Some(entry) = self
                    .selected_wire_seq
                    .and_then(|s| self.server.wire_log.iter().find(|e| e.seq == s))
                    .or_else(|| self.server.wire_log.last())
                {
                    let framed = format!(
                        "Content-Length: {}\r\n\r\n{}",
                        entry.payload_json.len(),
                        entry.payload_json
                    );
                    ScrollArea::vertical().id_salt("wire_payload").show(ui, |ui| {
                        ui.label(
                            RichText::new(framed)
                                .monospace()
                                .size(12.0)
                                .color(Color32::from_rgb(186, 230, 253)),
                        );
                    });
                }
            });
        });
    }

    fn render_blueprint(&self, ui: &mut egui::Ui) {
        ScrollArea::vertical().show(ui, |ui| {
            card_frame().show(ui, |ui| {
                ui.label(
                    RichText::new(self.lang.blueprint_title())
                        .strong()
                        .size(18.0)
                        .color(Color32::from_rgb(125, 211, 252)),
                );
                ui.add_space(4.0);
                ui.label(
                    RichText::new(self.lang.blueprint_intro())
                        .size(13.0)
                        .color(Color32::from_rgb(203, 213, 225)),
                );
                ui.add_space(12.0);

                let accents = [
                    Color32::from_rgb(56, 189, 248),
                    Color32::from_rgb(129, 140, 248),
                    Color32::from_rgb(167, 139, 250),
                    Color32::from_rgb(52, 211, 153),
                    Color32::from_rgb(251, 191, 36),
                ];
                for ((title, desc), accent) in self.lang.blueprint_pillars().into_iter().zip(accents) {
                    Frame::NONE
                        .fill(Color32::from_rgb(17, 24, 39))
                        .corner_radius(8.0)
                        .inner_margin(Margin::same(12))
                        .stroke(Stroke::new(1.0_f32, accent))
                        .show(ui, |ui| {
                            ui.label(RichText::new(title).strong().size(14.0).color(accent));
                            ui.add_space(3.0);
                            ui.label(
                                RichText::new(desc)
                                    .size(12.5)
                                    .color(Color32::from_rgb(203, 213, 225)),
                            );
                        });
                    ui.add_space(8.0);
                }
            });

            ui.add_space(10.0);

            ui.columns(2, |cols| {
                card_frame().show(&mut cols[0], |ui| {
                    ui.label(
                        RichText::new("Cómo funciona TypeScript LSP (ts-lsp-rust)")
                            .strong()
                            .size(15.0)
                            .color(Color32::from_rgb(56, 189, 248)),
                    );
                    ui.add_space(6.0);
                    ui.label("• Lexer + Parser TS/JS: separa palabras clave, tipos, cadenas, comentarios JSDoc y bloques en una sola pasada.");
                    ui.label("• Tabla de símbolos y referencias: indexa funciones, clases, interfaces, tipos, enums y variables con sus ámbitos.");
                    ui.label("• Diagnósticos en vivo: llaves/cadenas sin cerrar (TS1002/TS1005), redeclaraciones (TS2451), uso de 'any' (TS7006), variables sin usar (TS6133), await fuera de async (TS1308) y código inalcanzable (TS7027).");
                    ui.label("• Extras LSP: Semantic Tokens (12 tipos / 6 modificadores), Inlay Hints, Signature Help, Hover, Rename y Quick-Fix.");
                    ui.add_space(6.0);
                    Frame::NONE
                        .fill(Color32::from_rgb(15, 23, 42))
                        .corner_radius(6.0)
                        .inner_margin(Margin::same(8))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new("Openidea -> Nombre: ts-lsp-rust | Lenguaje: typescript\nCommand: app/target/release/ts-lsp-rust --stdio")
                                    .monospace()
                                    .size(11.5)
                                    .color(Color32::from_rgb(134, 239, 172)),
                            );
                        });
                });

                card_frame().show(&mut cols[1], |ui| {
                    ui.label(
                        RichText::new("Cómo funciona YAML LSP (yaml-lsp-rust)")
                            .strong()
                            .size(15.0)
                            .color(Color32::from_rgb(52, 211, 153)),
                    );
                    ui.add_space(6.0);
                    ui.label("• Analizador por indentación YAML 1.2: construye la jerarquía de claves (ej. services.api.ports) y rangos plegables.");
                    ui.label("• Anclas y alias (&ancla / *alias): conecta cada alias con su ancla para Ir a Definición y Renombrado global.");
                    ui.label("• Diagnósticos YAML: tabulaciones prohibidas (YAML001), claves duplicadas (YAML002), falta espacio tras ':' (YAML003), comillas sin cerrar (YAML004), anclas sin usar (YAML005) y alias indefinidos (YAML006).");
                    ui.label("• Extras LSP: detección automática de '$schema' con enlaces clicables y CodeLens, Hover con tipos inferidos y Formateo.");
                    ui.add_space(6.0);
                    Frame::NONE
                        .fill(Color32::from_rgb(15, 23, 42))
                        .corner_radius(6.0)
                        .inner_margin(Margin::same(8))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new("Openidea -> Nombre: yaml-lsp-rust | Lenguaje: yaml\nCommand: app/target/release/yaml-lsp-rust --stdio")
                                    .monospace()
                                    .size(11.5)
                                    .color(Color32::from_rgb(134, 239, 172)),
                            );
                        });
                });
            });
        });
    }
}

fn configure_theme(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.window_fill = Color32::from_rgb(20, 20, 20);
    visuals.panel_fill = Color32::from_rgb(20, 20, 20);
    visuals.extreme_bg_color = Color32::from_rgb(16, 16, 16);
    visuals.widgets.inactive.bg_fill = Color32::from_rgb(32, 32, 32);
    visuals.widgets.hovered.bg_fill = Color32::from_rgb(46, 46, 46);
    visuals.widgets.active.bg_fill = RUST_ORANGE;
    ctx.set_visuals(visuals);
}

fn card_frame() -> Frame {
    Frame::NONE
        .fill(Color32::from_rgb(26, 26, 26))
        .corner_radius(8.0)
        .inner_margin(Margin::same(14))
        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(46, 46, 46)))
}

fn badge(ui: &mut egui::Ui, text: &str, bg: Color32, fg: Color32) {
    Frame::NONE
        .fill(bg)
        .corner_radius(5.0)
        .inner_margin(Margin::symmetric(7, 2))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(11.0).strong().color(fg));
        });
}

fn render_lsp_stats_bar(
    ui: &mut egui::Ui,
    lang: Lang,
    title: &str,
    bin_name: &str,
    parse_us: u64,
    sym_count: usize,
    diag_count: usize,
    err_count: usize,
) {
    Frame::NONE
        .fill(Color32::from_rgb(26, 26, 26))
        .corner_radius(8.0)
        .inner_margin(Margin::symmetric(14, 9))
        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(46, 46, 46)))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(title)
                        .strong()
                        .size(15.0)
                        .color(Color32::from_rgb(245, 240, 236)),
                );
                ui.label(
                    RichText::new(format!("({})", bin_name))
                        .monospace()
                        .size(11.5)
                        .color(Color32::from_rgb(138, 132, 128)),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    metric_pill(
                        ui,
                        lang.metric_diagnostics(),
                        &format!("{}", diag_count),
                        if err_count > 0 {
                            Color32::from_rgb(248, 113, 113)
                        } else if diag_count > 0 {
                            Color32::from_rgb(251, 191, 36)
                        } else {
                            Color32::from_rgb(82, 214, 146)
                        },
                    );
                    metric_pill(
                        ui,
                        lang.metric_symbols(),
                        &format!("{}", sym_count),
                        Color32::from_rgb(232, 132, 82),
                    );
                    metric_pill(
                        ui,
                        lang.metric_analysis(),
                        &format!("{} µs", parse_us),
                        Color32::from_rgb(82, 214, 146),
                    );
                });
            });
        });
}

fn metric_pill(ui: &mut egui::Ui, label: &str, value: &str, accent: Color32) {
    Frame::NONE
        .fill(Color32::from_rgb(32, 32, 32))
        .corner_radius(5.0)
        .inner_margin(Margin::symmetric(8, 3))
        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(48, 48, 48)))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(label)
                        .size(10.5)
                        .color(Color32::from_rgb(148, 142, 138)),
                );
                ui.label(RichText::new(value).size(11.5).strong().color(accent));
            });
        });
}

fn animated_close_button(ui: &mut egui::Ui, id_salt: &'static str) -> bool {
    let id = ui.scope_id().with(id_salt);
    let prev_hov = ui.ctx().data(|d| d.get_temp::<bool>(id).unwrap_or(false));
    let bg = if prev_hov {
        Color32::from_rgb(198, 40, 40)
    } else {
        Color32::TRANSPARENT
    };
    let fg = if prev_hov {
        Color32::WHITE
    } else {
        Color32::from_rgb(185, 180, 175)
    };
    let resp = Frame::NONE
        .fill(bg)
        .corner_radius(5.0)
        .inner_margin(Margin::symmetric(6, 4))
        .show(ui, |ui| {
            ui.add(
                AnimatedIcon::new(Icon::LuX)
                    .size(15.0)
                    .trigger(Trigger::Active(prev_hov))
                    .sense(egui::Sense::hover())
                    .color(fg),
            );
        })
        .response
        .interact(egui::Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    let is_hov = resp.hovered();
    ui.ctx().data_mut(|d| d.insert_temp(id, is_hov));
    resp.clicked()
}

fn sidebar_divider(ui: &mut egui::Ui) {
    let rect = ui.available_rect_before_wrap();
    ui.painter().line_segment(
        [
            egui::pos2(rect.left(), rect.top()),
            egui::pos2(rect.right(), rect.top()),
        ],
        Stroke::new(1.0_f32, Color32::from_rgb(158, 74, 38)),
    );
    ui.add_space(2.0);
}

fn tab_display_name(tab: ActiveTab, lang: Lang) -> &'static str {
    match tab {
        ActiveTab::Start => lang.tr("Inicio", "Start", "Inici"),
        ActiveTab::TypeScript => "TypeScript LSP",
        ActiveTab::Yaml => "YAML LSP",
        ActiveTab::Tailwind => "Tailwind CSS LSP",
        ActiveTab::Sql => "SQL LSP",
        ActiveTab::Bash => "Bash / Shell LSP",
        ActiveTab::Html => "HTML LSP",
        ActiveTab::Css => "CSS LSP",
        ActiveTab::Json => "JSON LSP",
        ActiveTab::Eslint => "ESLint LSP",
        ActiveTab::Dockerfile => "Dockerfile LSP",
        ActiveTab::Markdown => "Markdown LSP",
        ActiveTab::Xml => "XML LSP",
        ActiveTab::Laravel => "Laravel / Blade LSP",
        ActiveTab::PhoxiteRef => "PHP (Phoxite)",
        ActiveTab::TaploRef => "TOML (Taplo)",
        ActiveTab::WireMonitor => "JSON-RPC Monitor",
        ActiveTab::Blueprint => lang.tab_blueprint(),
    }
}

fn sidebar_item(
    ui: &mut egui::Ui,
    current: &mut ActiveTab,
    tab: ActiveTab,
    label: &str,
    short: &str,
    icon: Icon,
) {
    let selected = *current == tab;
    let item_id = ui.scope_id().with(("sb_item", label));
    let prev_hov = ui.ctx().data(|d| d.get_temp::<bool>(item_id).unwrap_or(false));
    let bg = if selected {
        RUST_SIDEBAR_ACTIVE
    } else if prev_hov {
        Color32::from_rgb(148, 60, 26)
    } else {
        Color32::TRANSPARENT
    };
    let resp = Frame::NONE
        .fill(bg)
        .corner_radius(6.0)
        .inner_margin(Margin::symmetric(9, 6))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.add(
                    AnimatedIcon::new(icon)
                        .size(18.0)
                        .trigger(Trigger::Active(prev_hov))
                        .sense(egui::Sense::hover())
                        .color(if selected || prev_hov {
                            Color32::WHITE
                        } else {
                            Color32::from_rgb(246, 214, 196)
                        }),
                );
                ui.add_space(6.0);
                ui.label(
                    RichText::new(label)
                        .size(13.5)
                        .color(if selected || prev_hov {
                            Color32::WHITE
                        } else {
                            Color32::from_rgb(248, 224, 210)
                        }),
                );
                if !short.is_empty() {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new(short)
                                .monospace()
                                .size(10.5)
                                .color(Color32::from_rgb(232, 178, 148)),
                        );
                    });
                }
            });
        })
        .response
        .interact(egui::Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    let is_hov = resp.hovered();
    ui.ctx().data_mut(|d| d.insert_temp(item_id, is_hov));
    if resp.clicked() {
        *current = tab;
    }
}

fn sidebar_action_item(ui: &mut egui::Ui, label: &str, short: &str, icon: Icon) -> bool {
    let item_id = ui.scope_id().with(("sb_action", label));
    let prev_hov = ui.ctx().data(|d| d.get_temp::<bool>(item_id).unwrap_or(false));
    let bg = if prev_hov {
        Color32::from_rgb(148, 60, 26)
    } else {
        Color32::TRANSPARENT
    };
    let resp = Frame::NONE
        .fill(bg)
        .corner_radius(6.0)
        .inner_margin(Margin::symmetric(9, 6))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.add(
                    AnimatedIcon::new(icon)
                        .size(18.0)
                        .trigger(Trigger::Active(prev_hov))
                        .sense(egui::Sense::hover())
                        .color(if prev_hov {
                            Color32::WHITE
                        } else {
                            Color32::from_rgb(246, 214, 196)
                        }),
                );
                ui.add_space(6.0);
                ui.label(
                    RichText::new(label)
                        .size(13.5)
                        .color(if prev_hov {
                            Color32::WHITE
                        } else {
                            Color32::from_rgb(248, 224, 210)
                        }),
                );
                if !short.is_empty() {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new(short)
                                .monospace()
                                .size(10.5)
                                .color(Color32::from_rgb(232, 178, 148)),
                        );
                    });
                }
            });
        })
        .response
        .interact(egui::Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    let is_hov = resp.hovered();
    ui.ctx().data_mut(|d| d.insert_temp(item_id, is_hov));
    resp.clicked()
}

fn suite_sample(idx: usize) -> &'static str {
    match idx {
        0 => "<div className=\"flex items-center p-4 bg-slate-900 text-white rounded-lg flex\">\n  <button className=\"px-4 py-2 bg-sky-500 rounded font-bold\">Guardar</button>\n</div>\n",
        1 => "CREATE TABLE usuarios (\n  id INTEGER PRIMARY KEY,\n  nombre TEXT NOT NULL\n);\n\nSELECT * FROM usuarios;\nDELETE FROM usuarios;\n",
        2 => "#!/usr/bin/env bash\nAPP_ENV=\"prod\"\n\ndeploy() {\n  cd /tmp\n  if [ $APP_ENV = \"prod\" ]; then\n    echo \"Desplegando...\"\n  fi\n}\n",
        3 => "<main id=\"app\">\n  <header id=\"app\">\n    <h1>Hola desde Rust HTML LSP</h1>\n    <img src=\"logo.png\">\n  </header>\n</main>\n",
        4 => ":root {\n  --primario: #38bdf8;\n}\n\n.boton {\n  color: var(--primario);\n  background-color: var(--no-existe);\n  font-weight: bold !important;\n}\n",
        5 => "{\n  \"name\": \"mi-proyecto\",\n  \"version\": \"1.0.0\",\n  \"name\": \"duplicado\",\n  \"scripts\": {\n    \"build\": \"cargo build --release\",\n  }\n}\n",
        6 => "var contador = 1;\nif (contador == 1) {\n  console.log(\"Hola\");\n  debugger;\n}\n",
        7 => "FROM rust:latest AS builder\nWORKDIR /app\nRUN cd src && cargo build --release\nADD . /app\nEXPOSE 8080\n",
        8 => "# Guía del Proyecto\n\n## Instalación\nVer [enlaces rotos](#no-existe) o [vacío]().\n\n```bash\ncargo build --release\n```\n",
        9 => "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<project>\n  <dependency id=\"a\" id=\"a\">\n    <name>lemminx</name>\n  </dependency>\n</project>\n",
        _ => "@extends('layouts.app')\n\n@section('content')\n  <h1>{{ $titulo }}</h1>\n  <div>{!! $htmlSinEscapar !!}</div>\n  @if($activo)\n    <p>Env: {{ env('APP_NAME') }}</p>\n  @endif\n@endsection\n",
    }
}

fn analyze_suite(idx: usize, code: &str) -> EngineAnalysis {
    match idx {
        0 => TailwindEngine.analyze(code),
        1 => SqlEngine.analyze(code),
        2 => BashEngine.analyze(code),
        3 => HtmlEngine.analyze(code),
        4 => CssEngine.analyze(code),
        5 => JsonEngine.analyze(code),
        6 => EslintEngine.analyze(code),
        7 => DockerfileEngine.analyze(code),
        8 => MarkdownEngine.analyze(code),
        9 => XmlEngine.analyze(code),
        _ => LaravelEngine.analyze(code),
    }
}
