# FerriLSP

**13 standalone, ultra-lightweight, 100% Safe Rust Language Servers (LSP 3.18) + Interactive Desktop Studio.**

Built with `#![forbid(unsafe_code)]`, zero Node.js/JVM/Python runtime dependencies, sub-millisecond analysis (~40 µs), and ~460–570 KB stripped release binaries ready for **Openidea**, **Neovim**, **Helix**, **Zed**, and **VS Code**.

---

## Included Standalone LSP Binaries

Every language server compiles into its own tiny, standalone `--stdio` executable under `target/release/`:

| Binary | Language(s) | Release Size | Key Features |
| :--- | :--- | ---: | :--- |
| `ts-lsp-rust` | `typescript`, `typescriptreact`, `javascript`, `javascriptreact` | ~568 KB | Lexer/Parser, Hover + JSDoc, Go-to-Definition, References, Rename, Semantic Tokens, Inlay Hints, Signature Help, Diagnostics (`TS1002`, `TS1005`, `TS1308`, `TS2451`, `TS6133`, `TS7006`, `TS7027`), Quick-Fix, Formatting |
| `yaml-lsp-rust` | `yaml` | ~525 KB | Indentation hierarchy, Anchors (`&a`) & Aliases (`*a`) Go-to-Definition & Rename, `$schema` Document Links & CodeLens, Diagnostics (`YAML001`–`YAML006`), Formatting |
| `tailwind-lsp-rust` | `tailwindcss` | ~527 KB | Utility class Hover CSS expansion, duplicate & conflicting display utility diagnostics (`TW001`–`TW003`), Completions |
| `sql-lsp-rust` | `sql` | ~479 KB | `CREATE TABLE`/`VIEW`/`INDEX` symbols & Go-to-Definition, `DELETE`/`UPDATE` without `WHERE` warning (`SQL001`), `SELECT *` hint (`SQL002`), Completions |
| `bash-lsp-rust` | `bash`, `sh` | ~476 KB | Functions & variables symbols/definition, ShellCheck-style diagnostics (`SC1046`, `SC2086`, `SC2148`, `SC2164`), Hover, Completions |
| `html-lsp-rust` | `html` | ~486 KB | Tag matching, unclosed tags (`HTML001`/`HTML002`), `<img>` accessibility `alt` check (`HTML003`), duplicate `id` (`HTML004`), Folding, Completions |
| `css-lsp-rust` | `css` | ~489 KB | Selectors & `--custom-property` indexing, `var(--x)` Go-to-Definition & undefined var warning (`CSS002`), `!important` hint (`CSS003`), Formatting |
| `json-lsp-rust` | `json` | ~482 KB | Strict JSON validation, trailing comma Quick-Fix (`JSON001`), duplicate keys (`JSON003`), Folding, Pretty Formatting |
| `eslint-lsp-rust` | `javascript`, `typescript` | ~463 KB | Fast lint rules (`no-var`, `eqeqeq`, `no-console`, `no-debugger`, `no-alert`) with 1-click Quick-Fix `codeAction` |
| `dockerfile-lsp-rust` | `dockerfile` | ~486 KB | Multi-stage `FROM ... AS` indexing & `COPY --from` definition, `:latest` warning (`DL3007`), `RUN cd` warning (`DL3003`), `ADD` hint (`DL3020`) |
| `markdown-lsp-rust` | `markdown` | ~485 KB | Heading outline & folding, `#anchor` Go-to-Definition, broken heading links (`MD001`), duplicate headings (`MD002`), unclosed fences (`MD004`) |
| `xml-lsp-rust` | `xml` | ~476 KB | Strict XML tag stack, mismatched/unclosed tags (`XML001`/`XML002`), single-root check (`XML003`), duplicate attributes (`XML005`) |
| `laravel-lsp-rust` | `blade`, `php` | ~473 KB | Laravel `Route::*` & Blade directives (`@section`, `@if`, `@foreach`), unescaped `{!! !!}` XSS warning (`LRV002`), `env()` warning (`LRV003`) |

> **External Rust LSP References:** For full PHP / Symfony / WordPress / Laravel / Twig intelligence already written in Rust, FerriLSP links to [Phoxite](https://github.com/samehelhawary/phoxite); for TOML v1.0.0, it links to [Taplo](https://github.com/tamasfe/taplo).

---

## FerriLSP Desktop Studio (`ferrilsp`)

Launch `target/release/ferrilsp` for the interactive desktop studio:

- **Borderless Rust Terracotta UI** with custom drag/double-click title bar and animated vector icons powered by [`animateicons`](https://crates.io/crates/animateicons).
- **Dedicated Live Workspace** for every single LSP with per-language syntax highlighting, real-time diagnostics, symbols, and Hover previews.
- **Live JSON-RPC 2.0 Monitor** showing real `Content-Length` framed packets and microsecond latency.
- **Multilingual UI**: instant **Castellano (ES)**, **English (EN)**, and **Català (CA)** switcher.
- **Settings & About Modal**: adjustable UI/font zoom (`90%`–`150%`), 1-click Wayland `.desktop` icon installer, and full dependency & license table.

---

## Building from Source

```bash
# Build all 13 standalone LSP servers + FerriLSP Desktop Studio (stripped, LTO, opt-level 3)
cargo build --release --bins

# Run unit tests
cargo test
```

## Using in Openidea (or any LSP Editor)

Add any server using its standalone release binary with `--stdio`:

- **Name:** `ts-lsp-rust` (or any binary from the table above)
- **Language:** `typescript` (or the corresponding language ID)
- **Command:** `<path-to-repo>/target/release/ts-lsp-rust --stdio`

## Promotional Landing Page

A standalone static landing page promoting FerriLSP and all 13 Rust LSPs is located in [`landing/`](landing/index.html).

## License

Dual-licensed under **MIT OR Apache-2.0**.
