//! Multilingual support (Castellano, English, Català) for `lsp-studio`.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    Es,
    En,
    Ca,
}

impl Lang {
    pub fn code(self) -> &'static str {
        match self {
            Lang::Es => "ES",
            Lang::En => "EN",
            Lang::Ca => "CA",
        }
    }

    pub fn tr(self, es: &'static str, en: &'static str, ca: &'static str) -> &'static str {
        match self {
            Lang::Es => es,
            Lang::En => en,
            Lang::Ca => ca,
        }
    }

    pub fn app_subtitle(self) -> &'static str {
        self.tr(
            "Demo interactiva y guía de arquitectura • Cada LSP tiene su propio binario ultraligero (--stdio)",
            "Interactive demo & architecture guide • Each LSP ships as its own ultra-lightweight binary (--stdio)",
            "Demo interactiva i guia d'arquitectura • Cada LSP té el seu propi binari ultralleuger (--stdio)",
        )
    }

    pub fn servers_badge(self) -> &'static str {
        self.tr("13 Servidores LSP", "13 LSP Servers", "13 Servidors LSP")
    }

    pub fn metric_analysis(self) -> &'static str {
        self.tr("Análisis", "Analysis", "Anàlisi")
    }

    pub fn metric_symbols(self) -> &'static str {
        self.tr("Símbolos", "Symbols", "Símbols")
    }

    pub fn metric_diagnostics(self) -> &'static str {
        self.tr("Diagnósticos", "Diagnostics", "Diagnòstics")
    }

    pub fn sidebar_servers(self) -> &'static str {
        self.tr("SERVIDORES LSP (13)", "LSP SERVERS (13)", "SERVIDORS LSP (13)")
    }

    pub fn sidebar_external(self) -> &'static str {
        self.tr("EXTERNO EN RUST", "EXTERNAL IN RUST", "EXTERN EN RUST")
    }

    pub fn sidebar_tools(self) -> &'static str {
        self.tr("HERRAMIENTAS Y GUÍA", "TOOLS & GUIDE", "EINES I GUIA")
    }

    pub fn tab_wire_monitor(self, count: usize) -> String {
        match self {
            Lang::Es => format!("Monitor JSON-RPC ({})", count),
            Lang::En => format!("JSON-RPC Monitor ({})", count),
            Lang::Ca => format!("Monitor JSON-RPC ({})", count),
        }
    }

    pub fn tab_blueprint(self) -> &'static str {
        self.tr(
            "Cómo funciona cada LSP",
            "How each LSP works",
            "Com funciona cada LSP",
        )
    }

    pub fn status_ready(self) -> &'static str {
        self.tr(
            "Servidor LSP Rust inicializado y listo (--stdio compatible)",
            "Rust LSP server initialized and ready (--stdio compatible)",
            "Servidor LSP Rust inicialitzat i llest (--stdio compatible)",
        )
    }

    pub fn ts_editor_title(self) -> &'static str {
        self.tr(
            "Código TypeScript en vivo (demo.ts)",
            "Live TypeScript Code (demo.ts)",
            "Codi TypeScript en viu (demo.ts)",
        )
    }

    pub fn btn_format(self) -> &'static str {
        self.tr("Formatear", "Format", "Formatar")
    }

    pub fn btn_format_yaml(self) -> &'static str {
        self.tr("Formatear YAML", "Format YAML", "Formatar YAML")
    }

    pub fn sample_api(self) -> &'static str {
        self.tr("API Usuarios", "Users API", "API Usuaris")
    }

    pub fn sample_errors(self) -> &'static str {
        self.tr("Errores", "Errors", "Errors")
    }

    pub fn sample_generics(self) -> &'static str {
        self.tr("Genéricos", "Generics", "Genèrics")
    }

    pub fn ts_diags_title(self) -> &'static str {
        self.tr(
            "Diagnósticos LSP (textDocument/publishDiagnostics)",
            "LSP Diagnostics (textDocument/publishDiagnostics)",
            "Diagnòstics LSP (textDocument/publishDiagnostics)",
        )
    }

    pub fn no_errors_msg(self) -> &'static str {
        self.tr(
            "✓ Sin errores ni advertencias.",
            "✓ No errors or warnings.",
            "✓ Sense errors ni advertències.",
        )
    }

    pub fn sev_error(self) -> &'static str {
        self.tr("ERROR", "ERROR", "ERROR")
    }

    pub fn sev_warn(self) -> &'static str {
        self.tr("AVISO", "WARN", "AVÍS")
    }

    pub fn sev_hint(self) -> &'static str {
        self.tr("SUGERENCIA", "HINT", "SUGGERIMENT")
    }

    pub fn ts_symbols_title(self) -> &'static str {
        self.tr(
            "Símbolos del Documento (haz clic para probar Hover)",
            "Document Symbols (click to test Hover)",
            "Símbols del Document (fes clic per provar Hover)",
        )
    }

    pub fn hover_response_title(self) -> &'static str {
        self.tr(
            "Respuesta textDocument/hover",
            "textDocument/hover Response",
            "Resposta textDocument/hover",
        )
    }

    pub fn references_label(self, count: usize) -> String {
        match self {
            Lang::Es => format!("Referencias: {}", count),
            Lang::En => format!("References: {}", count),
            Lang::Ca => format!("Referències: {}", count),
        }
    }

    pub fn completions_title(self) -> &'static str {
        self.tr(
            "Autocompletado e Inlay Hints",
            "Autocompletion & Inlay Hints",
            "Autocompletat i Inlay Hints",
        )
    }

    pub fn filter_symbol_hint(self) -> &'static str {
        self.tr("Filtrar símbolo...", "Filter symbol...", "Filtrar símbol...")
    }

    pub fn inferred_types_label(self) -> &'static str {
        self.tr(
            "Tipos inferidos (Inlay Hints):",
            "Inferred types (Inlay Hints):",
            "Tipus inferits (Inlay Hints):",
        )
    }

    pub fn yaml_editor_title(self) -> &'static str {
        self.tr(
            "Código YAML en vivo (docker-compose.yaml)",
            "Live YAML Code (docker-compose.yaml)",
            "Codi YAML en viu (docker-compose.yaml)",
        )
    }

    pub fn yaml_diags_title(self) -> &'static str {
        self.tr(
            "Diagnósticos YAML (yaml-lsp-rust)",
            "YAML Diagnostics (yaml-lsp-rust)",
            "Diagnòstics YAML (yaml-lsp-rust)",
        )
    }

    pub fn yaml_schema_detected(self, schema: &str) -> String {
        match self {
            Lang::Es => format!("Schema detectado: {}", schema),
            Lang::En => format!("Detected schema: {}", schema),
            Lang::Ca => format!("Schema detectat: {}", schema),
        }
    }

    pub fn yaml_valid_msg(self, us: u64) -> String {
        match self {
            Lang::Es => format!("✓ YAML válido ({} µs) — sin tabulaciones, claves duplicadas ni alias rotos.", us),
            Lang::En => format!("✓ Valid YAML ({} µs) — no tabs, duplicate keys, or broken aliases.", us),
            Lang::Ca => format!("✓ YAML vàlid ({} µs) — sense tabulacions, claus duplicades ni àlies trencats.", us),
        }
    }

    pub fn yaml_symbols_title(self) -> &'static str {
        self.tr(
            "Claves y Símbolos YAML (clic para Hover)",
            "YAML Keys & Symbols (click for Hover)",
            "Claus i Símbols YAML (clic per a Hover)",
        )
    }

    pub fn openidea_config_title(self) -> &'static str {
        self.tr(
            "Configuración para Openidea (ejecutable independiente)",
            "Openidea Configuration (standalone binary)",
            "Configuració per a Openidea (executable independent)",
        )
    }

    pub fn openidea_fields(self, bin_name: &str, lang_id: &str) -> String {
        match self {
            Lang::Es => format!(
                "Nombre: {}\nLenguaje: {}\nCommand: app/target/release/{} --stdio",
                bin_name, lang_id, bin_name
            ),
            Lang::En => format!(
                "Name: {}\nLanguage: {}\nCommand: app/target/release/{} --stdio",
                bin_name, lang_id, bin_name
            ),
            Lang::Ca => format!(
                "Nom: {}\nLlenguatge: {}\nCommand: app/target/release/{} --stdio",
                bin_name, lang_id, bin_name
            ),
        }
    }

    pub fn detected_symbols_title(self, count: usize) -> String {
        match self {
            Lang::Es => format!("Símbolos detectados ({})", count),
            Lang::En => format!("Detected symbols ({})", count),
            Lang::Ca => format!("Símbols detectats ({})", count),
        }
    }

    pub fn engine_diags_title(self, bin_name: &str) -> String {
        match self {
            Lang::Es => format!("Diagnósticos ({})", bin_name),
            Lang::En => format!("Diagnostics ({})", bin_name),
            Lang::Ca => format!("Diagnòstics ({})", bin_name),
        }
    }

    pub fn github_repo_label(self) -> &'static str {
        self.tr(
            "Repositorio en GitHub:",
            "GitHub Repository:",
            "Repositori a GitHub:",
        )
    }

    pub fn wire_title(self) -> &'static str {
        self.tr(
            "Tráfico JSON-RPC 2.0 en vivo",
            "Live JSON-RPC 2.0 Traffic",
            "Trànsit JSON-RPC 2.0 en viu",
        )
    }

    pub fn wire_subtitle(self) -> &'static str {
        self.tr(
            "Cada acción del editor envía paquetes reales con protocolo LSP.",
            "Every editor action sends real LSP protocol frames.",
            "Cada acció de l'editor envia paquets reals amb protocol LSP.",
        )
    }

    pub fn wire_payload_title(self) -> &'static str {
        self.tr(
            "Contenido del paquete (Framing Content-Length)",
            "Packet Payload (Content-Length Framing)",
            "Contingut del paquet (Framing Content-Length)",
        )
    }

    pub fn blueprint_title(self) -> &'static str {
        self.tr(
            "¿Qué necesita cualquier servidor LSP para funcionar?",
            "What does any LSP server need to work?",
            "Què necessita qualsevol servidor LSP per funcionar?",
        )
    }

    pub fn blueprint_intro(self) -> &'static str {
        self.tr(
            "El Language Server Protocol (LSP) separa el editor (Openidea, VS Code, Neovim, Helix) del cerebro del lenguaje. Este proyecto en Rust está dividido en 5 capas limpias para clonar cualquier lenguaje en ejecutables ultraligeros:",
            "The Language Server Protocol (LSP) decouples your editor (Openidea, VS Code, Neovim, Helix) from the language brain. This Rust project is split into 5 clean layers to clone any language into ultra-lightweight binaries:",
            "El Language Server Protocol (LSP) separa l'editor (Openidea, VS Code, Neovim, Helix) del cervell del llenguatge. Aquest projecte en Rust està dividit en 5 capes netes per clonar qualsevol llenguatge en executables ultralleugers:",
        )
    }

    pub fn blueprint_pillars(self) -> [(&'static str, &'static str); 5] {
        match self {
            Lang::Es => [
                ("1. Transporte JSON-RPC 2.0 (--stdio)", "Lee y escribe mensajes por entrada/salida estándar usando cabeceras 'Content-Length: N'. Reutilizable al 100% para todos los LSP."),
                ("2. Handshake y Capacidades (initialize)", "Al arrancar, el servidor anuncia qué sabe hacer: Hover, Definiciones, Autocompletado, Formateo, Diagnósticos y Quick-Fix."),
                ("3. Almacén Incremental de Documentos", "Mantiene en memoria los archivos abiertos (didOpen, didChange, didClose) y traduce posiciones UTF-16 a bytes de Rust."),
                ("4. Motor del Lenguaje (Lexer + Parser + Símbolos)  ★ ÚNICA CAPA QUE CAMBIAS", "Convierte el texto en tokens, construye la tabla de símbolos y detecta errores. Al clonar otro lenguaje, solo cambias este módulo."),
                ("5. Funciones del Editor (Handlers LSP)", "Responde a las peticiones del editor usando la tabla de símbolos: diagnósticos en vivo, tarjetas Hover, Ir a Definición y Formateo."),
            ],
            Lang::En => [
                ("1. JSON-RPC 2.0 Transport (--stdio)", "Reads and writes framed messages over stdin/stdout with 'Content-Length: N' headers. 100% shared across every LSP."),
                ("2. Capabilities Handshake (initialize)", "On startup, the server advertises its capabilities: Hover, Definitions, Completion, Formatting, Diagnostics, and Quick-Fixes."),
                ("3. Incremental Document Store", "Keeps open documents in memory (didOpen, didChange, didClose) and maps UTF-16 positions to Rust byte offsets."),
                ("4. Language Engine (Lexer + Parser + Symbols)  ★ ONLY LAYER YOU SWAP", "Tokenizes source text, builds the symbol table, and runs diagnostics. Cloning a new language only requires implementing this engine."),
                ("5. Editor Features (LSP Handlers)", "Answers editor requests from the symbol index: live diagnostics, Hover cards, Go to Definition, Rename, and Formatting."),
            ],
            Lang::Ca => [
                ("1. Transport JSON-RPC 2.0 (--stdio)", "Llegeix i escriu missatges per entrada/sortida estàndard amb capçaleres 'Content-Length: N'. 100% reutilitzable per a tots els LSP."),
                ("2. Handshake i Capacitats (initialize)", "En arrencar, el servidor anuncia què sap fer: Hover, Definicions, Autocompletat, Formatació, Diagnòstics i Quick-Fix."),
                ("3. Magatzem Incremental de Documents", "Manté en memòria els fitxers oberts (didOpen, didChange, didClose) i tradueix posicions UTF-16 a bytes de Rust."),
                ("4. Motor del Llenguatge (Lexer + Parser + Símbols)  ★ ÚNICA CAPA QUE CANVIES", "Converteix el text en tokens, construeix la taula de símbols i detecta errors. Per clonar un altre llenguatge, només canvies aquest mòdul."),
                ("5. Funcions de l'Editor (Handlers LSP)", "Respon a les peticions de l'editor amb la taula de símbols: diagnòstics en viu, targetes Hover, Anar a Definició i Formatació."),
            ],
        }
    }
}
