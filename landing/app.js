(() => {
  const SERVERS = [
    { bin: "ts-lsp-rust", lang: "typescript", size: "568 KB", desc: { es: "Lexer/Parser TS y JS, Hover + JSDoc, definiciones, referencias, Semantic Tokens, Inlay Hints y Quick-Fix.", en: "TS/JS lexer & parser, Hover + JSDoc, definitions, references, Semantic Tokens, Inlay Hints & Quick-Fix.", ca: "Lexer/Parser TS i JS, Hover + JSDoc, definicions, referències, Semantic Tokens, Inlay Hints i Quick-Fix." } },
    { bin: "yaml-lsp-rust", lang: "yaml", size: "525 KB", desc: { es: "Jerarquía YAML 1.2, anclas & alias con Ir a Definición y Rename, detección de $schema y formateo.", en: "YAML 1.2 hierarchy, anchors & aliases Go-to-Definition & Rename, $schema links and formatting.", ca: "Jerarquia YAML 1.2, àncores i àlies amb Anar a Definició i Rename, detecció de $schema i formatació." } },
    { bin: "tailwind-lsp-rust", lang: "tailwindcss", size: "527 KB", desc: { es: "Expansión CSS en Hover, autocompletado de utilidades y detección de clases duplicadas o en conflicto.", en: "Hover CSS expansion, utility completions, duplicate and conflicting display class diagnostics.", ca: "Expansió CSS en Hover, autocompletat d'utilitats i detecció de classes duplicades o en conflicte." } },
    { bin: "sql-lsp-rust", lang: "sql", size: "479 KB", desc: { es: "Indexación de tablas y vistas, avisos de DELETE/UPDATE sin WHERE y SELECT *, más autocompletado SQL.", en: "Table & view indexing, DELETE/UPDATE without WHERE warnings, SELECT * hints, and SQL completions.", ca: "Indexació de taules i vistes, avisos de DELETE/UPDATE sense WHERE i SELECT *, més autocompletat SQL." } },
    { bin: "bash-lsp-rust", lang: "bash", size: "476 KB", desc: { es: "Símbolos de funciones y variables, diagnósticos estilo ShellCheck (SC1046, SC2086, SC2148, SC2164).", en: "Shell function & variable symbols, ShellCheck-style diagnostics (SC1046, SC2086, SC2148, SC2164).", ca: "Símbols de funcions i variables, diagnòstics estil ShellCheck (SC1046, SC2086, SC2148, SC2164)." } },
    { bin: "html-lsp-rust", lang: "html", size: "486 KB", desc: { es: "Validación de etiquetas cerradas, chequeo de accesibilidad alt en <img>, IDs duplicados y plegado.", en: "Tag matching, unclosed tag checks, <img> alt accessibility hints, duplicate IDs & folding.", ca: "Validació d'etiquetes tancades, comprovació d'accessibilitat alt a <img>, IDs duplicats i plegat." } },
    { bin: "css-lsp-rust", lang: "css", size: "489 KB", desc: { es: "Selectores y variables --custom, Ir a Definición desde var(--x), aviso de variables sin definir y formateo.", en: "Selectors & --custom properties, var(--x) Go-to-Definition, undefined var warnings & formatting.", ca: "Selectors i variables --custom, Anar a Definició des de var(--x), avís de variables sense definir i formatació." } },
    { bin: "json-lsp-rust", lang: "json", size: "482 KB", desc: { es: "Validación JSON estricta, Quick-Fix de comas finales, claves duplicadas, plegado y formateo pretty.", en: "Strict JSON validation, trailing comma Quick-Fix, duplicate keys, folding & pretty formatting.", ca: "Validació JSON estricta, Quick-Fix de comes finals, claus duplicades, plegat i formatació pretty." } },
    { bin: "eslint-lsp-rust", lang: "javascript", size: "463 KB", desc: { es: "Reglas rápidas en Rust (no-var, eqeqeq, no-console, no-debugger, no-alert) con Quick-Fix automático.", en: "Fast Rust lint rules (no-var, eqeqeq, no-console, no-debugger, no-alert) with automatic Quick-Fixes.", ca: "Regles ràpides en Rust (no-var, eqeqeq, no-console, no-debugger, no-alert) amb Quick-Fix automàtic." } },
    { bin: "dockerfile-lsp-rust", lang: "dockerfile", size: "486 KB", desc: { es: "Etapas multi-stage FROM ... AS, COPY --from, avisos de :latest, RUN cd y sugerencia de COPY sobre ADD.", en: "Multi-stage FROM ... AS indexing, COPY --from definition, :latest and RUN cd lint diagnostics.", ca: "Etapes multi-stage FROM ... AS, COPY --from, avisos de :latest, RUN cd i suggeriment de COPY sobre ADD." } },
    { bin: "markdown-lsp-rust", lang: "markdown", size: "485 KB", desc: { es: "Esquema de encabezados, enlaces internos #ancla con Ir a Definición y detección de enlaces rotos.", en: "Heading outline & folding, internal #anchor Go-to-Definition, broken links & unclosed code fences.", ca: "Esquema d'encapçalaments, enllaços interns #àncora amb Anar a Definició i detecció d'enllaços trencats." } },
    { bin: "xml-lsp-rust", lang: "xml", size: "476 KB", desc: { es: "Pila estricta de etiquetas XML, comprobación de raíz única, atributos duplicados y plegado.", en: "Strict XML tag stack, single-root enforcement, duplicate attribute checks & folding ranges.", ca: "Pila estricta d'etiquetes XML, comprovació d'arrel única, atributs duplicats i plegat." } },
    { bin: "laravel-lsp-rust", lang: "blade", size: "473 KB", desc: { es: "Rutas Route::* y directivas Blade (@section, @if, @foreach), aviso XSS en {!! !!} y llamadas a env().", en: "Laravel Route::* & Blade directives (@section, @if, @foreach), {!! !!} XSS and env() warnings.", ca: "Rutes Route::* i directives Blade (@section, @if, @foreach), avís XSS a {!! !!} i crides a env()." } },
  ];

  const I18N = {
    es: {
      nav_servers: "Servidores LSP",
      nav_studio: "FerriLSP Studio",
      nav_arch: "Arquitectura",
      nav_start: "Instalación",
      hero_eyebrow: "100% SAFE RUST • LSP 3.18 • --STDIO",
      hero_title: "13 servidores LSP en Rust ultraligeros y un laboratorio visual en tu escritorio.",
      hero_lead: "Olvídate de procesos pesados en Node.js, JVM o Python. Cada lenguaje tiene su propio ejecutable nativo de ~480 KB que analiza código en microsegundos, listo para Openidea, Neovim, Helix, Zed y VS Code.",
      hero_cta_primary: "Explorar los 13 LSP",
      hero_cta_secondary: "Compilar ahora",
      m_servers: "Servidores LSP independientes",
      m_size: "Tamaño medio por binario",
      m_speed: "Latencia de análisis en release",
      m_safe: "Tests de conformidad LSP",
      servers_title: "Suite completa de servidores LSP",
      servers_sub: "Cada servidor es un ejecutable independiente sin interfaz gráfica. Haz clic en «Copiar» para pegarlo directamente en Openidea o tu editor favorito.",
      search_label: "Filtrar servidores",
      search_placeholder: "Buscar lenguaje o binario...",
      copy: "Copiar --stdio",
      copied: "¡Copiado!",
      phoxite_title: "¿Buscas PHP o TOML ya hechos en Rust?",
      phoxite_desc: "FerriLSP integra visor Markdown y enlace directo a Phoxite (PHP/Laravel/Symfony/Twig) y Taplo (TOML v1.0.0).",
      studio_title: "FerriLSP Desktop Studio",
      studio_sub: "Una aplicación nativa en Rust con barra lateral terracota, iconos vectoriales animados (AnimateIcons) y ventana sin bordes para probar cada LSP en vivo.",
      f1_t: "Un espacio propio por lenguaje",
      f1_d: "Edita código de ejemplo con resaltado de sintaxis propio para cada lenguaje y observa diagnósticos, símbolos y Hover en microsegundos.",
      f2_t: "Monitor JSON-RPC 2.0 en vivo",
      f2_d: "Inspecciona cada paquete Content-Length real intercambiado entre el editor y el servidor Rust para entender cómo funciona LSP por dentro.",
      f3_t: "Multidioma y configurable",
      f3_d: "Cambia entre Castellano, Inglés y Catalán, ajusta la escala de fuente (90%–150%), revisa licencias/referencias e instala el icono en Wayland con un clic.",
      arch_title: "5 capas limpias para clonar cualquier lenguaje",
      arch_sub: "Los 13 binarios comparten exactamente el mismo núcleo JSON-RPC 2.0 y almacén incremental; para soportar un lenguaje nuevo solo se escribe su motor de análisis.",
      p1_t: "Transporte JSON-RPC 2.0 (--stdio)",
      p1_d: "Framing Content-Length sobre stdin/stdout reutilizado al 100% por todos los servidores.",
      p2_t: "Handshake y Capacidades (initialize)",
      p2_d: "Negociación estándar LSP 3.18 de Hover, Definiciones, Autocompletado, Diagnósticos y Quick-Fix.",
      p3_t: "Almacén Incremental UTF-16",
      p3_d: "Sincroniza cambios incrementales (didOpen, didChange, didClose) con traducción exacta a bytes Rust.",
      p4_t: "Motor del Lenguaje (única pieza que cambia)",
      p4_d: "Implementa el trait LanguageEngine: lexer, parser, tabla de símbolos, diagnósticos y formateador.",
      p5_t: "Compilación LTO + Strip y Releases Multiplataforma",
      p5_d: "Cada servidor se enlaza sin código GUI (<600 KB) y GitHub Actions genera macOS, Windows, AppImage, DEB, RPM y Arch Linux.",
      qs_title: "Compilar y conectar con Openidea",
      qs_build: "1. Compilar con Make (release o debug)",
      qs_openidea: "2. Añadir cualquier servidor en Openidea",
      footer_note: "100% Safe Rust • 13 Servidores LSP + Desktop Studio",
    },
    en: {
      nav_servers: "LSP Servers",
      nav_studio: "FerriLSP Studio",
      nav_arch: "Architecture",
      nav_start: "Quick Start",
      hero_eyebrow: "100% SAFE RUST • LSP 3.18 • --STDIO",
      hero_title: "13 ultra-lightweight Rust LSP servers and a visual desktop studio.",
      hero_lead: "Leave heavy Node.js, JVM, and Python language servers behind. Every language ships as its own ~480 KB native binary with microsecond analysis, ready for Openidea, Neovim, Helix, Zed, and VS Code.",
      hero_cta_primary: "Explore all 13 LSPs",
      hero_cta_secondary: "Build from source",
      m_servers: "Standalone LSP binaries",
      m_size: "Average stripped binary size",
      m_speed: "Release analysis latency",
      m_safe: "LSP conformance tests",
      servers_title: "Complete Rust LSP Server Suite",
      servers_sub: "Each server is a standalone headless binary. Click Copy to paste its --stdio command straight into Openidea or your editor.",
      search_label: "Filter servers",
      search_placeholder: "Filter language or binary...",
      copy: "Copy --stdio",
      copied: "Copied!",
      phoxite_title: "Looking for PHP or TOML already in Rust?",
      phoxite_desc: "FerriLSP includes a built-in Markdown viewer and direct links to Phoxite (PHP/Laravel/Symfony/Twig) and Taplo (TOML v1.0.0).",
      studio_title: "FerriLSP Desktop Studio",
      studio_sub: "A native Rust desktop app with a warm terracotta sidebar, animated vector icons (AnimateIcons), and a borderless window to test every LSP live.",
      f1_t: "Dedicated space per language",
      f1_d: "Edit live samples with dedicated syntax highlighting for every language and watch diagnostics, symbols, and Hover update in microseconds.",
      f2_t: "Live JSON-RPC 2.0 Monitor",
      f2_d: "Inspect every real Content-Length framed packet exchanged between the editor and the Rust server.",
      f3_t: "Multilingual & customizable",
      f3_d: "Switch between Spanish, English, and Catalan, scale UI typography (90%–150%), browse licenses/references, and install the Wayland desktop icon in one click.",
      arch_title: "5 clean layers to clone any language",
      arch_sub: "All 13 binaries share the exact same JSON-RPC 2.0 transport and incremental document store; adding a new language only requires its analyzer engine.",
      p1_t: "JSON-RPC 2.0 Transport (--stdio)",
      p1_d: "Content-Length framing over stdin/stdout reused 100% across all servers.",
      p2_t: "Capabilities Handshake (initialize)",
      p2_d: "Standard LSP 3.18 negotiation for Hover, Definitions, Completion, Diagnostics, and Quick-Fixes.",
      p3_t: "Incremental UTF-16 Document Store",
      p3_d: "Syncs incremental edits (didOpen, didChange, didClose) with exact Rust byte offset translation.",
      p4_t: "Language Engine (only piece you swap)",
      p4_d: "Implements the LanguageEngine trait: lexer, parser, symbol table, diagnostics, and formatter.",
      p5_t: "LTO + Strip & Multi-Platform Releases",
      p5_d: "Each server links without GUI code (<600 KB) and GitHub Actions builds macOS, Windows, AppImage, DEB, RPM, and Arch Linux packages.",
      qs_title: "Build & connect to Openidea",
      qs_build: "1. Build with Make (release or debug)",
      qs_openidea: "2. Register any server in Openidea",
      footer_note: "100% Safe Rust • 13 LSP Servers + Desktop Studio",
    },
    ca: {
      nav_servers: "Servidors LSP",
      nav_studio: "FerriLSP Studio",
      nav_arch: "Arquitectura",
      nav_start: "Instal·lació",
      hero_eyebrow: "100% SAFE RUST • LSP 3.18 • --STDIO",
      hero_title: "13 servidors LSP en Rust ultralleugers i un laboratori visual d'escriptori.",
      hero_lead: "Oblida els processos pesats en Node.js, JVM o Python. Cada llenguatge té el seu propi executable natiu de ~480 KB que analitza codi en microsegons, llest per a Openidea, Neovim, Helix, Zed i VS Code.",
      hero_cta_primary: "Explorar els 13 LSP",
      hero_cta_secondary: "Compilar ara",
      m_servers: "Servidors LSP independents",
      m_size: "Mida mitjana per binari",
      m_speed: "Latència d'anàlisi en release",
      m_safe: "Tests de conformitat LSP",
      servers_title: "Suite completa de servidors LSP",
      servers_sub: "Cada servidor és un executable independent sense interfície gràfica. Fes clic a «Copiar» per enganxar-lo directament a Openidea.",
      search_label: "Filtrar servidors",
      search_placeholder: "Cercar llenguatge o binari...",
      copy: "Copiar --stdio",
      copied: "Copiat!",
      phoxite_title: "Busques PHP o TOML ja fets en Rust?",
      phoxite_desc: "FerriLSP integra visor Markdown i enllaç directe a Phoxite (PHP/Laravel/Symfony/Twig) i Taplo (TOML v1.0.0).",
      studio_title: "FerriLSP Desktop Studio",
      studio_sub: "Una aplicació nativa en Rust amb barra lateral terracota, icones vectorials animades (AnimateIcons) i finestra sense vores per provar cada LSP en viu.",
      f1_t: "Un espai propi per llenguatge",
      f1_d: "Edita codi d'exemple amb ressaltat de sintaxi propi per a cada llenguatge i observa diagnòstics, símbols i Hover en microsegons.",
      f2_t: "Monitor JSON-RPC 2.0 en viu",
      f2_d: "Inspecciona cada paquet Content-Length real intercanviat entre l'editor i el servidor Rust.",
      f3_t: "Multiidioma i configurable",
      f3_d: "Canvia entre Castellà, Anglès i Català, ajusta l'escala de lletra (90%–150%), consulta llicències/referències i instal·la la icona de Wayland amb un clic.",
      arch_title: "5 capes netes per clonar qualsevol llenguatge",
      arch_sub: "Els 13 binaris comparteixen exactament el mateix nucli JSON-RPC 2.0 i magatzem incremental; per suportar un llenguatge nou només s'escriu el seu motor.",
      p1_t: "Transport JSON-RPC 2.0 (--stdio)",
      p1_d: "Framing Content-Length sobre stdin/stdout reutilitzat al 100% per tots els servidors.",
      p2_t: "Handshake i Capacitats (initialize)",
      p2_d: "Negociació estàndard LSP 3.18 de Hover, Definicions, Autocompletat, Diagnòstics i Quick-Fix.",
      p3_t: "Magatzem Incremental UTF-16",
      p3_d: "Sincronitza canvis incrementals (didOpen, didChange, didClose) amb traducció exacta a bytes Rust.",
      p4_t: "Motor del Llenguatge (única peça que canvia)",
      p4_d: "Implementa el trait LanguageEngine: lexer, parser, taula de símbols, diagnòstics i formatador.",
      p5_t: "Compilació LTO + Strip i Releases Multiplataforma",
      p5_d: "Cada servidor s'enllaça sense codi GUI (<600 KB) i GitHub Actions genera macOS, Windows, AppImage, DEB, RPM i Arch Linux.",
      qs_title: "Compilar i connectar amb Openidea",
      qs_build: "1. Compilar amb Make (release o debug)",
      qs_openidea: "2. Afegir qualsevol servidor a Openidea",
      footer_note: "100% Safe Rust • 13 Servidors LSP + Desktop Studio",
    },
  };

  let currentLang = "es";

  const grid = document.getElementById("lsp-grid");
  const filterInput = document.getElementById("lsp-filter");

  function renderServers() {
    if (!grid) return;
    const q = (filterInput ? filterInput.value : "").trim().toLowerCase();
    const dict = I18N[currentLang];
    grid.innerHTML = "";

    SERVERS.filter(
      (s) =>
        !q ||
        s.bin.toLowerCase().includes(q) ||
        s.lang.toLowerCase().includes(q) ||
        s.desc[currentLang].toLowerCase().includes(q)
    ).forEach((s) => {
      const card = document.createElement("article");
      card.className = "lsp-card";

      const cmd = `target/release/${s.bin} --stdio`;
      card.innerHTML = `
        <div class="lsp-card-head">
          <span class="lsp-name">${s.bin}</span>
          <span class="lsp-badge">${s.lang}</span>
        </div>
        <p class="lsp-desc">${s.desc[currentLang]}</p>
        <div class="lsp-footer">
          <span class="lsp-size">${s.size}</span>
          <button type="button" class="copy-btn">${dict.copy}</button>
        </div>
      `;

      const btn = card.querySelector(".copy-btn");
      btn.addEventListener("click", async () => {
        try {
          await navigator.clipboard.writeText(cmd);
          btn.textContent = I18N[currentLang].copied;
          setTimeout(() => {
            btn.textContent = I18N[currentLang].copy;
          }, 1400);
        } catch {
          btn.textContent = cmd;
        }
      });

      grid.appendChild(card);
    });
  }

  function applyLanguage(lang) {
    if (!I18N[lang]) return;
    currentLang = lang;
    document.documentElement.lang = lang;
    const dict = I18N[lang];
    document.querySelectorAll("[data-i18n]").forEach((el) => {
      const key = el.getAttribute("data-i18n");
      if (dict[key]) el.textContent = dict[key];
    });
    document.querySelectorAll("[data-i18n-placeholder]").forEach((el) => {
      const key = el.getAttribute("data-i18n-placeholder");
      if (dict[key]) el.setAttribute("placeholder", dict[key]);
    });
    document.querySelectorAll(".lang-btn").forEach((btn) => {
      btn.classList.toggle("is-active", btn.dataset.lang === lang);
    });
    renderServers();
  }

  document.querySelectorAll(".lang-btn").forEach((btn) => {
    btn.addEventListener("click", () => applyLanguage(btn.dataset.lang));
  });

  if (filterInput) {
    filterInput.addEventListener("input", renderServers);
  }

  applyLanguage("es");
})();
