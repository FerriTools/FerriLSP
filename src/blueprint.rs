//! Redesigned, interactive "How each LSP works" view matching FerriLSP's charcoal & terracotta design.
//! Includes:
//! 1. Interactive 5-step LSP pipeline with real JSON-RPC/Rust examples and reusability badges
//! 2. Interactive explorer for all 13 Rust LSPs (capabilities, diagnostic codes, copyable Openidea cmd, "Try live" button)
//! 3. Step-by-step Openidea integration & Rust vs Original comparison guide

use animateicons::egui::{AnimatedIcon, Icon, Trigger};
use eframe::egui::{self, Color32, CursorIcon, Frame, Margin, RichText, ScrollArea, Stroke};

use crate::brand_icon::{RUST_ACCENT_BORDER, RUST_CARD_FILL, RUST_ORANGE};
use crate::i18n::Lang;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlueprintSubTab {
    Pipeline,
    Catalog,
    OpenideaGuide,
}

#[derive(Debug, Clone)]
pub struct BlueprintState {
    pub sub_tab: BlueprintSubTab,
    pub selected_step: usize,
    pub selected_lsp: usize,
    pub copied_feedback: Option<String>,
}

impl Default for BlueprintState {
    fn default() -> Self {
        Self {
            sub_tab: BlueprintSubTab::Pipeline,
            selected_step: 3, // Highlight step 4 ("Language Engine") by default
            selected_lsp: 0,
            copied_feedback: None,
        }
    }
}

pub enum BlueprintAction {
    None,
    OpenWireMonitor,
    OpenLspIndex(usize), // 0=TS, 1=YAML, 2..=12 match the 11 engine spaces
}

struct LspSpec {
    name: &'static str,
    bin: &'static str,
    lang_ids: &'static str,
    size: &'static str,
    icon: Icon,
    what_es: &'static str,
    what_en: &'static str,
    what_ca: &'static str,
    codes: &'static [&'static str],
    features: &'static [&'static str],
}

const ALL_LSPS: &[LspSpec] = &[
    LspSpec {
        name: "TypeScript",
        bin: "ts-lsp-rust",
        lang_ids: "typescript, typescriptreact, javascript, javascriptreact",
        size: "568 KB",
        icon: Icon::LuFileCode,
        what_es: "Analiza código TS/JS en una sola pasada: construye la tabla de símbolos (funciones, clases, interfaces, tipos, enums, variables), rastrea ámbitos y comentarios JSDoc, e infiere tipos básicos.",
        what_en: "Single-pass TS/JS lexer & parser: builds the symbol table (functions, classes, interfaces, types, enums, variables), tracks scopes & JSDoc, and infers basic types.",
        what_ca: "Analitza codi TS/JS en una sola passada: construeix la taula de símbols (funcions, classes, interfícies, tipus, enums, variables), rastreja àmbits i JSDoc, i infereix tipus bàsics.",
        codes: &["TS1002", "TS1005", "TS1308", "TS2451", "TS6133", "TS7006", "TS7027"],
        features: &["Hover + JSDoc", "Go-to-Definition", "References", "Rename", "Signature Help", "Semantic Tokens", "Inlay Hints", "Quick-Fix", "Format"],
    },
    LspSpec {
        name: "YAML",
        bin: "yaml-lsp-rust",
        lang_ids: "yaml",
        size: "525 KB",
        icon: Icon::LuLayers,
        what_es: "Construye la jerarquía por indentación YAML 1.2 (ej. services.api.ports), enlaza anclas (&a) con alias (*a) para saltar o renombrar en bloque y detecta esquemas '$schema' clicables.",
        what_en: "Builds the YAML 1.2 indentation hierarchy (e.g. services.api.ports), links anchors (&a) to aliases (*a) for definition/rename, and extracts clickable '$schema' modelines.",
        what_ca: "Construeix la jerarquia per indentació YAML 1.2 (ex. services.api.ports), enllaça àncores (&a) amb àlies (*a) per saltar o reanomenar i detecta '$schema' clicables.",
        codes: &["YAML001", "YAML002", "YAML003", "YAML004", "YAML005", "YAML006"],
        features: &["Hover", "Anchor Definition", "Anchor Rename", "$schema Links", "CodeLens", "Folding", "Quick-Fix", "Format"],
    },
    LspSpec {
        name: "Tailwind CSS",
        bin: "tailwind-lsp-rust",
        lang_ids: "tailwindcss",
        size: "527 KB",
        icon: Icon::LuWind,
        what_es: "Escanea atributos class/className y @apply: expande utilidades a CSS real en Hover (ej. p-4 -> padding: 1rem) y detecta clases duplicadas o utilidades de display en conflicto.",
        what_en: "Scans class/className attributes and @apply: expands utilities to real CSS on Hover (e.g. p-4 -> padding: 1rem) and flags duplicates or conflicting display utilities.",
        what_ca: "Escaneja atributs class/className i @apply: expandeix utilitats a CSS real en Hover (ex. p-4 -> padding: 1rem) i detecta classes duplicades o conflictes de display.",
        codes: &["TW001", "TW002", "TW003"],
        features: &["CSS Hover Expansion", "Utility Completions", "Conflict Detection"],
    },
    LspSpec {
        name: "SQL",
        bin: "sql-lsp-rust",
        lang_ids: "sql",
        size: "479 KB",
        icon: Icon::LuDatabase,
        what_es: "Indexa CREATE TABLE/VIEW/INDEX para autocompletado e Ir a Definición, y avisa de consultas peligrosas como DELETE/UPDATE sin WHERE o el uso de SELECT *.",
        what_en: "Indexes CREATE TABLE/VIEW/INDEX for completion and Go-to-Definition, and warns about dangerous DELETE/UPDATE statements without WHERE or SELECT *.",
        what_ca: "Indexa CREATE TABLE/VIEW/INDEX per a autocompletat i Anar a Definició, i avisa de consultes perilloses com DELETE/UPDATE sense WHERE o l'ús de SELECT *.",
        codes: &["SQL001", "SQL002", "SQL003"],
        features: &["Table Symbols", "Go-to-Definition", "Hover Docs", "Keyword Completions", "Safety Diagnostics"],
    },
    LspSpec {
        name: "Bash / Shell",
        bin: "bash-lsp-rust",
        lang_ids: "bash, sh",
        size: "476 KB",
        icon: Icon::LuTerminal,
        what_es: "Indexa funciones y variables de scripts shell con Ir a Definición, y aplica reglas estilo ShellCheck: falta de shebang, variables sin comillas, bloques if sin fi y cd sin || exit.",
        what_en: "Indexes shell functions and variables with Go-to-Definition, and runs ShellCheck-style checks: missing shebang, unquoted variables, unclosed if blocks, and cd without || exit.",
        what_ca: "Indexa funcions i variables d'scripts shell amb Anar a Definició, i aplica regles estil ShellCheck: falta de shebang, variables sense cometes, if sense fi i cd sense || exit.",
        codes: &["SC1046", "SC2086", "SC2148", "SC2164"],
        features: &["Symbols", "Go-to-Definition", "Builtin Hover", "Completions", "ShellCheck Rules"],
    },
    LspSpec {
        name: "HTML",
        bin: "html-lsp-rust",
        lang_ids: "html",
        size: "486 KB",
        icon: Icon::LuGlobe,
        what_es: "Valida el cierre correcto de etiquetas HTML (respetando elementos vacíos como <img> o <br>), detecta atributos id duplicados, comprueba accesibilidad alt en imágenes y calcula plegado.",
        what_en: "Validates HTML tag nesting (respecting void elements like <img> and <br>), flags duplicate id attributes, checks <img> alt accessibility, and computes folding ranges.",
        what_ca: "Valida el tancament correcte d'etiquetes HTML (respectant elements buits com <img> o <br>), detecta atributs id duplicats, comprova alt en imatges i calcula el plegat.",
        codes: &["HTML001", "HTML002", "HTML003", "HTML004"],
        features: &["Tag Matching", "Accessibility Checks", "Tag Hover", "Completions", "Folding"],
    },
    LspSpec {
        name: "CSS",
        bin: "css-lsp-rust",
        lang_ids: "css",
        size: "489 KB",
        icon: Icon::LuPalette,
        what_es: "Indexa selectores y variables personalizadas (--token): permite saltar desde var(--token) hasta su definición, avisa de variables inexistentes o uso de !important y formatea bloques.",
        what_en: "Indexes selectors and custom properties (--token): supports Go-to-Definition from var(--token), warns on undefined variables or !important, and formats rulesets.",
        what_ca: "Indexa selectors i variables personalitzades (--token): permet saltar des de var(--token) a la definició, avisa de variables inexistents o !important i formata blocs.",
        codes: &["CSS001", "CSS002", "CSS003"],
        features: &["var(--x) Definition", "Property Hover", "Completions", "Folding", "Format"],
    },
    LspSpec {
        name: "JSON",
        bin: "json-lsp-rust",
        lang_ids: "json",
        size: "482 KB",
        icon: Icon::LuCode,
        what_es: "Valida sintaxis JSON estricta con serde_json, detecta comas finales prohibidas (con Quick-Fix automático para eliminarlas), claves duplicadas en el mismo objeto y formatea en modo pretty.",
        what_en: "Strict JSON validation via serde_json, catches disallowed trailing commas (with automatic Quick-Fix removal), duplicate object keys, folding, and pretty formatting.",
        what_ca: "Valida sintaxi JSON estricta amb serde_json, detecta comes finals prohibides (amb Quick-Fix automàtic), claus duplicades al mateix objecte i formata en mode pretty.",
        codes: &["JSON001", "JSON003", "JSON004"],
        features: &["Strict Syntax", "Quick-Fix", "Duplicate Keys", "Folding", "Pretty Format"],
    },
    LspSpec {
        name: "ESLint",
        bin: "eslint-lsp-rust",
        lang_ids: "javascript, typescript",
        size: "463 KB",
        icon: Icon::LuShieldCheck,
        what_es: "Linter JS/TS nativo en Rust que aplica reglas clásicas de calidad (no-var, eqeqeq, no-console, no-debugger, no-alert) con acciones rápidas Quick-Fix (var -> let, == -> ===).",
        what_en: "Native Rust JS/TS linter applying classic code quality rules (no-var, eqeqeq, no-console, no-debugger, no-alert) with 1-click Quick-Fix code actions (var -> let, == -> ===).",
        what_ca: "Linter JS/TS natiu en Rust que aplica regles clàssiques de qualitat (no-var, eqeqeq, no-console, no-debugger, no-alert) amb accions ràpides Quick-Fix (var -> let, == -> ===).",
        codes: &["no-var", "eqeqeq", "no-console", "no-debugger", "no-alert"],
        features: &["Lint Diagnostics", "Quick-Fix CodeActions", "Rule Hover"],
    },
    LspSpec {
        name: "Dockerfile",
        bin: "dockerfile-lsp-rust",
        lang_ids: "dockerfile",
        size: "486 KB",
        icon: Icon::LuBox,
        what_es: "Indexa etapas multi-stage (FROM ... AS builder) con Ir a Definición desde COPY --from, documenta cada instrucción en Hover y aplica buenas prácticas estilo Hadolint.",
        what_en: "Indexes multi-stage builds (FROM ... AS builder) with Go-to-Definition from COPY --from, documents every instruction on Hover, and runs Hadolint-style best-practice checks.",
        what_ca: "Indexa etapes multi-stage (FROM ... AS builder) amb Anar a Definició des de COPY --from, documenta cada instrucció en Hover i aplica bones pràctiques estil Hadolint.",
        codes: &["DL1001", "DL3000", "DL3003", "DL3007", "DL3020", "DL3022", "DL4000"],
        features: &["Stage Definition", "Instruction Hover", "Completions", "Hadolint Rules"],
    },
    LspSpec {
        name: "Markdown",
        bin: "markdown-lsp-rust",
        lang_ids: "markdown",
        size: "485 KB",
        icon: Icon::LuFileText,
        what_es: "Genera el esquema de encabezados y plegado de secciones, resuelve enlaces internos (#ancla) con Ir a Definición y detecta enlaces rotos, vacíos o bloques de código sin cerrar.",
        what_en: "Builds the heading outline and section folding, resolves internal #anchor links via Go-to-Definition, and flags broken links, empty links, and unclosed code fences.",
        what_ca: "Genera l'esquema d'encapçalaments i plegat de seccions, resol enllaços interns (#àncora) amb Anar a Definició i detecta enllaços trencats, buits o blocs de codi sense tancar.",
        codes: &["MD001", "MD002", "MD003", "MD004"],
        features: &["Heading Outline", "#anchor Definition", "Anchor Completions", "Folding"],
    },
    LspSpec {
        name: "XML",
        bin: "xml-lsp-rust",
        lang_ids: "xml",
        size: "476 KB",
        icon: Icon::LuCodeXml,
        what_es: "Analiza la pila estricta de elementos XML (respetando comentarios y cabeceras <?xml?>), exige un único elemento raíz, detecta atributos duplicados y genera plegado automático.",
        what_en: "Parses the strict XML element stack (respecting comments and <?xml?> declarations), enforces a single root element, flags duplicate attributes, and computes folding ranges.",
        what_ca: "Analitza la pila estricta d'elements XML (respectant comentaris i capçaleres <?xml?>), exigeix un únic element arrel, detecta atributs duplicats i genera plegat automàtic.",
        codes: &["XML001", "XML002", "XML003", "XML005"],
        features: &["Strict Tag Stack", "Single-Root Check", "Element Hover", "Completions", "Folding"],
    },
    LspSpec {
        name: "Laravel / Blade",
        bin: "laravel-lsp-rust",
        lang_ids: "blade, php",
        size: "473 KB",
        icon: Icon::LuFlame,
        what_es: "Indexa rutas Route::* y directivas Blade (@extends, @section, @if, @foreach), verifica el cierre de bloques Blade, alerta de posible XSS en {!! !!} y avisa de llamadas directas a env().",
        what_en: "Indexes Route::* definitions and Blade directives (@extends, @section, @if, @foreach), verifies Blade block matching, warns on unescaped {!! !!} XSS and direct env() calls.",
        what_ca: "Indexa rutes Route::* i directives Blade (@extends, @section, @if, @foreach), verifica el tancament de blocs Blade, alerta de possible XSS a {!! !!} i avisa de crides a env().",
        codes: &["LRV001", "LRV002", "LRV003"],
        features: &["Route & Blade Symbols", "Helper Hover", "Directive Completions", "Security Hints"],
    },
];

pub fn render_blueprint(
    ui: &mut egui::Ui,
    lang: Lang,
    state: &mut BlueprintState,
) -> BlueprintAction {
    let mut action = BlueprintAction::None;

    ScrollArea::vertical().show(ui, |ui| {
        // Header section matching FerriLSP Start page
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    RichText::new(lang.blueprint_title())
                        .strong()
                        .size(24.0)
                        .color(Color32::from_rgb(245, 240, 236)),
                );
                ui.add_space(2.0);
                ui.label(
                    RichText::new(lang.blueprint_intro())
                        .size(13.0)
                        .color(Color32::from_rgb(155, 148, 142)),
                );
            });
        });

        ui.add_space(14.0);

        // Clean segmented sub-navigation (3 interactive views)
        ui.horizontal(|ui| {
            let subtabs = [
                (
                    BlueprintSubTab::Pipeline,
                    Icon::LuLayers,
                    lang.tr("1. Flujo LSP (5 capas)", "1. LSP Pipeline (5 layers)", "1. Flux LSP (5 capes)"),
                ),
                (
                    BlueprintSubTab::Catalog,
                    Icon::LuServer,
                    lang.tr("2. Ficha de los 13 LSP", "2. All 13 LSP Specs", "2. Fitxa dels 13 LSP"),
                ),
                (
                    BlueprintSubTab::OpenideaGuide,
                    Icon::LuBookOpen,
                    lang.tr("3. Conectar con Openidea", "3. Connect to Openidea", "3. Connectar amb Openidea"),
                ),
            ];
            for (tab, icon, label) in subtabs {
                let sel = state.sub_tab == tab;
                let id = ui.scope_id().with(("bp_subtab", label));
                let prev_hov = ui.ctx().data(|d| d.get_temp::<bool>(id).unwrap_or(false));
                let resp = Frame::NONE
                    .fill(if sel {
                        RUST_ORANGE
                    } else if prev_hov {
                        Color32::from_rgb(42, 42, 42)
                    } else {
                        Color32::from_rgb(28, 28, 28)
                    })
                    .corner_radius(7.0)
                    .inner_margin(Margin::symmetric(12, 8))
                    .stroke(Stroke::new(
                        1.0_f32,
                        if sel {
                            RUST_ACCENT_BORDER
                        } else {
                            Color32::from_rgb(48, 48, 48)
                        },
                    ))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.add(
                                AnimatedIcon::new(icon)
                                    .size(16.0)
                                    .trigger(Trigger::Active(prev_hov))
                                    .sense(egui::Sense::hover())
                                    .color(if sel || prev_hov {
                                        Color32::WHITE
                                    } else {
                                        Color32::from_rgb(185, 180, 175)
                                    }),
                            );
                            ui.add_space(4.0);
                            ui.label(
                                RichText::new(label)
                                    .strong()
                                    .size(13.0)
                                    .color(if sel || prev_hov {
                                        Color32::WHITE
                                    } else {
                                        Color32::from_rgb(205, 200, 195)
                                    }),
                            );
                        });
                    })
                    .response
                    .interact(egui::Sense::click())
                    .on_hover_cursor(CursorIcon::PointingHand);
                let is_hov = resp.hovered();
                ui.ctx().data_mut(|d| d.insert_temp(id, is_hov));
                if resp.clicked() {
                    state.sub_tab = tab;
                }
                ui.add_space(6.0);
            }
        });

        ui.add_space(16.0);

        match state.sub_tab {
            BlueprintSubTab::Pipeline => {
                if render_pipeline_tab(ui, lang, state) {
                    action = BlueprintAction::OpenWireMonitor;
                }
            }
            BlueprintSubTab::Catalog => {
                if let Some(lsp_idx) = render_catalog_tab(ui, lang, state) {
                    action = BlueprintAction::OpenLspIndex(lsp_idx);
                }
            }
            BlueprintSubTab::OpenideaGuide => {
                render_openidea_guide_tab(ui, lang);
            }
        }
    });

    action
}

fn render_pipeline_tab(ui: &mut egui::Ui, lang: Lang, state: &mut BlueprintState) -> bool {
    let mut open_wire = false;
    let steps = [
        (
            "01",
            Icon::LuActivity,
            lang.tr("Transporte", "Transport", "Transport"),
            "JSON-RPC --stdio",
            true,
            lang.tr(
                "El editor arranca el binario con '--stdio' y conversa por entrada/salida estándar usando paquetes con cabecera 'Content-Length: N'. No necesita puertos ni red.",
                "The editor spawns the binary with '--stdio' and exchanges 'Content-Length: N' framed messages over stdin/stdout. Zero sockets or network ports required.",
                "L'editor arrenca el binari amb '--stdio' i conversa per entrada/sortida estàndard amb paquets 'Content-Length: N'. No necessita ports ni xarxa.",
            ),
            "Content-Length: 79\r\n\r\n{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"textDocument/hover\",\"params\":{\"position\":{...}}}",
        ),
        (
            "02",
            Icon::LuSparkles,
            lang.tr("Handshake", "Handshake", "Handshake"),
            "initialize",
            true,
            lang.tr(
                "El primer mensaje siempre es 'initialize'. El servidor responde con sus capacidades: si soporta Hover, Definiciones, Autocompletado, Formateo, Diagnósticos o Quick-Fix.",
                "The very first request is 'initialize'. The server replies with its capabilities: Hover, Definitions, Completion, Formatting, Diagnostics, and Quick-Fixes.",
                "El primer missatge sempre és 'initialize'. El servidor respon amb les seves capacitats: Hover, Definicions, Autocompletat, Formatació, Diagnòstics o Quick-Fix.",
            ),
            "{\n  \"serverInfo\": { \"name\": \"ts-lsp-rust\", \"version\": \"0.1.2\" },\n  \"capabilities\": { \"textDocumentSync\": 2, \"hoverProvider\": true, \"definitionProvider\": true }\n}",
        ),
        (
            "03",
            Icon::LuFileText,
            lang.tr("Documentos", "Documents", "Documents"),
            "didOpen / didChange",
            true,
            lang.tr(
                "Mientras escribes, el editor envía solo los cambios (sincronización incremental). El servidor mantiene cada archivo en RAM y convierte línea/columna UTF-16 a bytes exactos de Rust.",
                "As you type, the editor streams incremental edits. The server keeps each file in memory and translates UTF-16 line/column positions into exact Rust byte offsets.",
                "Mentre escrius, l'editor envia només els canvis (sincronització incremental). El servidor manté cada fitxer en RAM i tradueix UTF-16 a bytes exactes de Rust.",
            ),
            "textDocument/didChange  ->  range: L12:4..L12:8  ->  newText: \"const\"\n  => position_to_byte_offset(doc, pos)  // 0 copias innecesarias",
        ),
        (
            "04",
            Icon::LuCpu,
            lang.tr("Motor ★", "Engine ★", "Motor ★"),
            "LanguageEngine",
            false,
            lang.tr(
                "ESTA ES LA ÚNICA CAPA QUE CAMBIAS AL CLONAR OTRO LENGUAJE. Lee el texto, genera tokens, construye la tabla de símbolos y detecta errores en microsegundos.",
                "THIS IS THE ONLY LAYER YOU SWAP WHEN CLONING A NEW LANGUAGE. It tokenizes text, builds the symbol index, and emits diagnostics in microseconds.",
                "AQUESTA ÉS L'ÚNICA CAPA QUE CANVIES EN CLONAR UN ALTRE LLENGUATGE. Llegeix el text, genera tokens, construeix la taula de símbols i detecta errors en microsegons.",
            ),
            "pub trait LanguageEngine {\n  fn analyze(&self, text: &str) -> EngineAnalysis;\n  fn hover(&self, text: &str, analysis: &EngineAnalysis, pos: Position) -> Option<String>;\n  fn completions(&self, ...) -> Vec<CompletionItem>;\n}",
        ),
        (
            "05",
            Icon::LuShieldCheck,
            lang.tr("Respuestas", "Responses", "Respostes"),
            "Hover / Diagnostics",
            true,
            lang.tr(
                "El despachador traduce los resultados del motor a respuestas LSP estándar: subrayados de error (publishDiagnostics), tarjetas Hover, saltos a definición y arreglos automáticos.",
                "The dispatcher turns engine results into standard LSP responses: error squiggles (publishDiagnostics), Hover cards, Go-to-Definition jumps, and Quick-Fixes.",
                "El despatxador tradueix els resultats del motor a respostes LSP estàndard: subratllats d'error (publishDiagnostics), targetes Hover, salts a definició i Quick-Fixes.",
            ),
            "textDocument/publishDiagnostics -> [\n  { \"code\": \"TS7006\", \"severity\": 2, \"message\": \"Avoid explicit 'any'...\" }\n]",
        ),
    ];

    // Interactive 5-card horizontal step selector
    ui.columns(5, |cols| {
        for (i, (num, icon, title, sub, reusable, _, _)) in steps.iter().enumerate() {
            let sel = state.selected_step == i;
            let id = cols[i].scope_id().with(("pipe_step", i));
            let prev_hov = cols[i].ctx().data(|d| d.get_temp::<bool>(id).unwrap_or(false));

            let fill = if sel {
                RUST_CARD_FILL
            } else if prev_hov {
                Color32::from_rgb(34, 34, 34)
            } else {
                Color32::from_rgb(25, 25, 25)
            };
            let stroke = if sel {
                Stroke::new(1.4_f32, RUST_ACCENT_BORDER)
            } else if prev_hov {
                Stroke::new(1.0_f32, RUST_ORANGE)
            } else {
                Stroke::new(1.0_f32, Color32::from_rgb(46, 46, 46))
            };

            let resp = Frame::NONE
                .fill(fill)
                .corner_radius(8.0)
                .inner_margin(Margin::symmetric(12, 12))
                .stroke(stroke)
                .show(&mut cols[i], |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(*num)
                                .monospace()
                                .strong()
                                .size(12.0)
                                .color(if sel {
                                    Color32::from_rgb(255, 184, 142)
                                } else {
                                    RUST_ORANGE
                                }),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.add(
                                AnimatedIcon::new(*icon)
                                    .size(18.0)
                                    .trigger(Trigger::Active(prev_hov || sel))
                                    .sense(egui::Sense::hover())
                                    .color(if sel {
                                        Color32::from_rgb(255, 198, 162)
                                    } else {
                                        Color32::from_rgb(185, 180, 175)
                                    }),
                            );
                        });
                    });
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(*title)
                            .strong()
                            .size(14.0)
                            .color(Color32::from_rgb(245, 240, 236)),
                    );
                    ui.label(
                        RichText::new(*sub)
                            .monospace()
                            .size(11.0)
                            .color(Color32::from_rgb(150, 145, 140)),
                    );
                    ui.add_space(6.0);
                    let tag = if *reusable {
                        lang.tr("Compartido 100%", "100% Shared", "Compartit 100%")
                    } else {
                        lang.tr("Por lenguaje", "Per language", "Per llenguatge")
                    };
                    let (tbg, tfg) = if *reusable {
                        (Color32::from_rgb(20, 62, 42), Color32::from_rgb(82, 214, 146))
                    } else {
                        (Color32::from_rgb(98, 38, 14), Color32::from_rgb(255, 184, 142))
                    };
                    Frame::NONE
                        .fill(tbg)
                        .corner_radius(4.0)
                        .inner_margin(Margin::symmetric(6, 2))
                        .show(ui, |ui| {
                            ui.label(RichText::new(tag).size(10.0).strong().color(tfg));
                        });
                })
                .response
                .interact(egui::Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            let is_hov = resp.hovered();
            cols[i].ctx().data_mut(|d| d.insert_temp(id, is_hov));
            if resp.clicked() {
                state.selected_step = i;
            }
        }
    });

    ui.add_space(14.0);

    // Selected step detailed breakdown card
    let (num, icon, title, sub, reusable, desc, snippet) = steps[state.selected_step];
    Frame::NONE
        .fill(Color32::from_rgb(25, 25, 25))
        .corner_radius(10.0)
        .inner_margin(Margin::same(18))
        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(50, 50, 50)))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.add(
                    AnimatedIcon::new(icon)
                        .size(24.0)
                        .color(RUST_ORANGE),
                );
                ui.add_space(8.0);
                ui.label(
                    RichText::new(format!("{} — {} ({})", num, title, sub))
                        .strong()
                        .size(17.0)
                        .color(Color32::from_rgb(248, 244, 240)),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let wire_btn = egui::Button::new(
                        RichText::new(lang.tr(
                            "Ver paquetes en Monitor JSON-RPC →",
                            "Inspect live in JSON-RPC Monitor →",
                            "Veure paquets al Monitor JSON-RPC →",
                        ))
                        .size(12.0)
                        .strong()
                        .color(Color32::WHITE),
                    )
                    .fill(RUST_ORANGE)
                    .corner_radius(6.0);
                    if ui
                        .add(wire_btn)
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .clicked()
                    {
                        open_wire = true;
                    }
                });
            });

            ui.add_space(10.0);
            ui.add(
                egui::Label::new(
                    RichText::new(desc)
                        .size(13.5)
                        .color(Color32::from_rgb(218, 212, 206)),
                )
                .wrap(),
            );
            ui.add_space(12.0);

            ui.label(
                RichText::new(lang.tr(
                    "Ejemplo real en FerriLSP:",
                    "Real example in FerriLSP:",
                    "Exemple real a FerriLSP:",
                ))
                .strong()
                .size(12.0)
                .color(Color32::from_rgb(160, 154, 148)),
            );
            ui.add_space(4.0);
            Frame::NONE
                .fill(Color32::from_rgb(16, 16, 16))
                .corner_radius(7.0)
                .inner_margin(Margin::same(12))
                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(42, 42, 42)))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.add(
                        egui::Label::new(
                            RichText::new(snippet)
                                .monospace()
                                .size(12.0)
                                .color(Color32::from_rgb(169, 240, 200)),
                        )
                        .wrap(),
                    );
                });

            ui.add_space(10.0);
            let note = if reusable {
                lang.tr(
                    "✓ Esta capa vive en 'lsp_core' y se comparte al 100% entre los 13 ejecutables sin duplicar código.",
                    "✓ This layer lives in 'lsp_core' and is 100% shared across all 13 binaries with zero duplication.",
                    "✓ Aquesta capa viu a 'lsp_core' i es comparteix al 100% entre els 13 executables sense duplicar codi.",
                )
            } else {
                lang.tr(
                    "★ Al clonar un lenguaje nuevo, solo creas un módulo con este trait y un archivo de 4 líneas en src/bin/.",
                    "★ To clone a new language, you only add one module implementing this trait plus a 4-line entrypoint in src/bin/.",
                    "★ Per clonar un llenguatge nou, només crees un mòdul amb aquest trait i un fitxer de 4 línies a src/bin/.",
                )
            };
            ui.label(
                RichText::new(note)
                    .size(12.5)
                    .color(if reusable {
                        Color32::from_rgb(82, 214, 146)
                    } else {
                        Color32::from_rgb(255, 184, 142)
                    }),
            );
        });

    open_wire
}

fn render_catalog_tab(ui: &mut egui::Ui, lang: Lang, state: &mut BlueprintState) -> Option<usize> {
    let mut jump_to_lsp: Option<usize> = None;

    // Selectable chips for all 13 Rust LSPs
    ui.horizontal_wrapped(|ui| {
        for (i, spec) in ALL_LSPS.iter().enumerate() {
            let sel = state.selected_lsp == i;
            let btn = egui::Button::new(
                RichText::new(spec.name)
                    .size(12.5)
                    .strong()
                    .color(if sel {
                        Color32::WHITE
                    } else {
                        Color32::from_rgb(200, 195, 190)
                    }),
            )
            .fill(if sel {
                RUST_ORANGE
            } else {
                Color32::from_rgb(30, 30, 30)
            })
            .corner_radius(6.0);
            if ui
                .add(btn)
                .on_hover_cursor(CursorIcon::PointingHand)
                .clicked()
            {
                state.selected_lsp = i;
                state.copied_feedback = None;
            }
        }
    });

    ui.add_space(14.0);

    let spec = &ALL_LSPS[state.selected_lsp];
    let what = match lang {
        Lang::Es => spec.what_es,
        Lang::En => spec.what_en,
        Lang::Ca => spec.what_ca,
    };

    Frame::NONE
        .fill(Color32::from_rgb(25, 25, 25))
        .corner_radius(10.0)
        .inner_margin(Margin::same(18))
        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(50, 50, 50)))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());

            // Top row: icon + name + size badge + "Try live" button
            ui.horizontal(|ui| {
                ui.add(AnimatedIcon::new(spec.icon).size(26.0).color(RUST_ORANGE));
                ui.add_space(8.0);
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!("{} LSP", spec.name))
                                .strong()
                                .size(18.0)
                                .color(Color32::from_rgb(248, 244, 240)),
                        );
                        Frame::NONE
                            .fill(Color32::from_rgb(36, 36, 36))
                            .corner_radius(5.0)
                            .inner_margin(Margin::symmetric(8, 2))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new(format!("{}  •  {}", spec.bin, spec.size))
                                        .monospace()
                                        .size(11.5)
                                        .color(Color32::from_rgb(82, 214, 146)),
                                );
                            });
                    });
                    ui.label(
                        RichText::new(format!("languageId: {}", spec.lang_ids))
                            .monospace()
                            .size(11.5)
                            .color(Color32::from_rgb(148, 142, 138)),
                    );
                });

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let try_btn = egui::Button::new(
                        RichText::new(lang.tr(
                            "Probar en el editor →",
                            "Try live in editor →",
                            "Provar a l'editor →",
                        ))
                        .strong()
                        .size(12.5)
                        .color(Color32::WHITE),
                    )
                    .fill(RUST_ORANGE)
                    .corner_radius(6.0);
                    if ui
                        .add(try_btn)
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .clicked()
                    {
                        jump_to_lsp = Some(state.selected_lsp);
                    }
                });
            });

            ui.add_space(12.0);
            ui.separator();
            ui.add_space(12.0);

            // Description
            ui.label(
                RichText::new(lang.tr("Cómo funciona", "How it works", "Com funciona"))
                    .strong()
                    .size(13.0)
                    .color(Color32::from_rgb(255, 184, 142)),
            );
            ui.add_space(4.0);
            ui.add(
                egui::Label::new(
                    RichText::new(what)
                        .size(13.5)
                        .color(Color32::from_rgb(220, 215, 210)),
                )
                .wrap(),
            );

            ui.add_space(14.0);

            // Two columns: Capabilities & Diagnostic codes
            ui.columns(2, |cols| {
                cols[0].label(
                    RichText::new(lang.tr(
                        "Capacidades LSP activas",
                        "Active LSP Capabilities",
                        "Capacitats LSP actives",
                    ))
                    .strong()
                    .size(12.5)
                    .color(Color32::from_rgb(185, 180, 175)),
                );
                cols[0].add_space(6.0);
                cols[0].horizontal_wrapped(|ui| {
                    for feat in spec.features {
                        Frame::NONE
                            .fill(Color32::from_rgb(34, 34, 34))
                            .corner_radius(5.0)
                            .inner_margin(Margin::symmetric(8, 4))
                            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(52, 52, 52)))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new(*feat)
                                        .size(11.5)
                                        .color(Color32::from_rgb(230, 225, 220)),
                                );
                            });
                    }
                });

                cols[1].label(
                    RichText::new(lang.tr(
                        "Códigos de diagnóstico",
                        "Diagnostic Codes",
                        "Codis de diagnòstic",
                    ))
                    .strong()
                    .size(12.5)
                    .color(Color32::from_rgb(185, 180, 175)),
                );
                cols[1].add_space(6.0);
                cols[1].horizontal_wrapped(|ui| {
                    for code in spec.codes {
                        Frame::NONE
                            .fill(Color32::from_rgb(92, 38, 16))
                            .corner_radius(5.0)
                            .inner_margin(Margin::symmetric(8, 4))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new(*code)
                                        .monospace()
                                        .strong()
                                        .size(11.5)
                                        .color(Color32::from_rgb(255, 198, 162)),
                                );
                            });
                    }
                });
            });

            ui.add_space(16.0);

            // Copyable Openidea box
            let cmd = format!("target/release/{} --stdio", spec.bin);
            Frame::NONE
                .fill(Color32::from_rgb(16, 16, 16))
                .corner_radius(7.0)
                .inner_margin(Margin::same(12))
                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(44, 44, 44)))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new(lang.openidea_config_title())
                                    .strong()
                                    .size(12.5)
                                    .color(Color32::from_rgb(82, 214, 146)),
                            );
                            ui.label(
                                RichText::new(lang.openidea_fields(spec.bin, spec.lang_ids))
                                    .monospace()
                                    .size(11.5)
                                    .color(Color32::from_rgb(205, 200, 195)),
                            );
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let is_copied = state.copied_feedback.as_deref() == Some(spec.bin);
                            let copy_btn = egui::Button::new(
                                RichText::new(if is_copied {
                                    lang.tr("✓ Copiado", "✓ Copied", "✓ Copiat")
                                } else {
                                    lang.tr("Copiar --stdio", "Copy --stdio", "Copiar --stdio")
                                })
                                .size(12.0)
                                .strong()
                                .color(Color32::WHITE),
                            )
                            .fill(if is_copied {
                                Color32::from_rgb(28, 112, 68)
                            } else {
                                Color32::from_rgb(44, 44, 44)
                            })
                            .corner_radius(6.0);
                            if ui
                                .add(copy_btn)
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .clicked()
                            {
                                ui.ctx().copy_text(cmd);
                                state.copied_feedback = Some(spec.bin.to_string());
                            }
                        });
                    });
                });
        });

    jump_to_lsp
}

fn render_openidea_guide_tab(ui: &mut egui::Ui, lang: Lang) {
    ui.columns(2, |cols| {
        // Left: 3 steps to use in Openidea
        Frame::NONE
            .fill(Color32::from_rgb(25, 25, 25))
            .corner_radius(10.0)
            .inner_margin(Margin::same(16))
            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(48, 48, 48)))
            .show(&mut cols[0], |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new(lang.tr(
                        "Conectar en 3 pasos (Openidea / Neovim / Helix)",
                        "Connect in 3 steps (Openidea / Neovim / Helix)",
                        "Connectar en 3 passos (Openidea / Neovim / Helix)",
                    ))
                    .strong()
                    .size(15.0)
                    .color(Color32::from_rgb(255, 184, 142)),
                );
                ui.add_space(10.0);

                let guide_steps = [
                    (
                        "1",
                        lang.tr("Compila los binarios optimizados", "Build optimized binaries", "Compila els binaris optimitzats"),
                        "make lsps   # o 'make ts' para compilar solo uno",
                    ),
                    (
                        "2",
                        lang.tr("Abre ajustes de LSP en Openidea", "Open LSP settings in Openidea", "Obre ajustos d'LSP a Openidea"),
                        "Nombre: ts-lsp-rust   |   Lenguaje: typescript",
                    ),
                    (
                        "3",
                        lang.tr("Indica el ejecutable con --stdio", "Point command to binary with --stdio", "Indica l'executable amb --stdio"),
                        "<ruta>/target/release/ts-lsp-rust --stdio",
                    ),
                ];

                for (n, heading, code) in guide_steps {
                    ui.horizontal(|ui| {
                        Frame::NONE
                            .fill(RUST_ORANGE)
                            .corner_radius(10.0)
                            .inner_margin(Margin::symmetric(7, 2))
                            .show(ui, |ui| {
                                ui.label(RichText::new(n).strong().size(11.5).color(Color32::WHITE));
                            });
                        ui.label(
                            RichText::new(heading)
                                .strong()
                                .size(13.0)
                                .color(Color32::from_rgb(240, 236, 232)),
                        );
                    });
                    ui.add_space(4.0);
                    Frame::NONE
                        .fill(Color32::from_rgb(16, 16, 16))
                        .corner_radius(6.0)
                        .inner_margin(Margin::symmetric(10, 7))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(
                                RichText::new(code)
                                    .monospace()
                                    .size(11.5)
                                    .color(Color32::from_rgb(169, 240, 200)),
                            );
                        });
                    ui.add_space(10.0);
                }
            });

        // Right: Original runtimes vs FerriLSP Rust
        Frame::NONE
            .fill(Color32::from_rgb(25, 25, 25))
            .corner_radius(10.0)
            .inner_margin(Margin::same(16))
            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(48, 48, 48)))
            .show(&mut cols[1], |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new(lang.tr(
                        "Por qué Rust en lugar de Node / JVM / Python",
                        "Why Rust instead of Node / JVM / Python",
                        "Per què Rust en lloc de Node / JVM / Python",
                    ))
                    .strong()
                    .size(15.0)
                    .color(Color32::from_rgb(82, 214, 146)),
                );
                ui.add_space(10.0);

                egui::Grid::new("rust_vs_orig_grid")
                    .num_columns(3)
                    .striped(true)
                    .spacing([14.0, 8.0])
                    .show(ui, |ui| {
                        ui.label(RichText::new(lang.tr("Aspecto", "Aspect", "Aspecte")).strong().size(12.0).color(Color32::from_rgb(175, 170, 165)));
                        ui.label(RichText::new(lang.tr("Originales", "Originals", "Originals")).strong().size(12.0).color(Color32::from_rgb(175, 170, 165)));
                        ui.label(RichText::new("FerriLSP Rust").strong().size(12.0).color(RUST_ORANGE));
                        ui.end_row();

                        let rows = [
                            (lang.tr("Dependencias", "Runtime", "Dependències"), "Node.js / JVM / .NET", lang.tr("Ninguna (1 binario)", "None (single binary)", "Cap (1 binari)")),
                            (lang.tr("Tamaño", "Size", "Mida"), "50 – 250 MB", "~480 KB"),
                            (lang.tr("Arranque", "Startup", "Arrencada"), "300 – 1500 ms", "< 5 ms"),
                            (lang.tr("Análisis", "Analysis", "Anàlisi"), "5 – 50 ms", "~40 µs"),
                            (lang.tr("Memoria", "Memory", "Memòria"), "GC / 100+ MB RAM", lang.tr("Sin GC / < 5 MB", "No GC / < 5 MB", "Sense GC / < 5 MB")),
                        ];
                        for (k, orig, rust) in rows {
                            ui.label(RichText::new(k).strong().size(12.0).color(Color32::from_rgb(230, 225, 220)));
                            ui.label(RichText::new(orig).size(12.0).color(Color32::from_rgb(155, 150, 145)));
                            ui.label(RichText::new(rust).strong().size(12.0).color(Color32::from_rgb(82, 214, 146)));
                            ui.end_row();
                        }
                    });
            });
    });
}
