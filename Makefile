# FerriLSP Makefile — Build individual LSPs, all 13 LSPs, or the FerriLSP desktop app
# Usage: make help

CARGO := cargo

LSP_BINS := \
	ts-lsp-rust \
	yaml-lsp-rust \
	tailwind-lsp-rust \
	sql-lsp-rust \
	bash-lsp-rust \
	html-lsp-rust \
	css-lsp-rust \
	json-lsp-rust \
	eslint-lsp-rust \
	dockerfile-lsp-rust \
	markdown-lsp-rust \
	xml-lsp-rust \
	laravel-lsp-rust

LSP_FLAGS := $(addprefix --bin ,$(LSP_BINS))

.PHONY: help all all-debug lsps lsps-debug app app-debug test clean \
	ts ts-debug yaml yaml-debug tailwind tailwind-debug sql sql-debug \
	bash bash-debug html html-debug css css-debug json json-debug \
	eslint eslint-debug dockerfile dockerfile-debug markdown markdown-debug \
	xml xml-debug laravel laravel-debug

help:
	@echo "FerriLSP Build Targets:"
	@echo "  make all             Build ALL 13 LSPs + FerriLSP app (release)"
	@echo "  make all-debug       Build ALL 13 LSPs + FerriLSP app (debug)"
	@echo "  make lsps            Build all 13 standalone LSP servers (release)"
	@echo "  make lsps-debug      Build all 13 standalone LSP servers (debug)"
	@echo "  make app             Build FerriLSP desktop app (release)"
	@echo "  make app-debug       Build FerriLSP desktop app (debug)"
	@echo "  make test            Run all unit & conformance tests"
	@echo "  make clean           Clean Cargo build artifacts"
	@echo ""
	@echo "Individual LSPs (append -debug for debug build):"
	@echo "  ts, yaml, tailwind, sql, bash, html, css, json, eslint,"
	@echo "  dockerfile, markdown, xml, laravel"

# --- Full suite ---
all:
	$(CARGO) build --release --bins

all-debug:
	$(CARGO) build --bins

# --- All 13 standalone LSPs (without desktop app) ---
lsps:
	$(CARGO) build --release $(LSP_FLAGS)

lsps-debug:
	$(CARGO) build $(LSP_FLAGS)

# --- FerriLSP Desktop App ---
app:
	$(CARGO) build --release --bin ferrilsp

app-debug:
	$(CARGO) build --bin ferrilsp

# --- Individual LSPs (release & debug) ---
ts:
	$(CARGO) build --release --bin ts-lsp-rust
ts-debug:
	$(CARGO) build --bin ts-lsp-rust

yaml:
	$(CARGO) build --release --bin yaml-lsp-rust
yaml-debug:
	$(CARGO) build --bin yaml-lsp-rust

tailwind:
	$(CARGO) build --release --bin tailwind-lsp-rust
tailwind-debug:
	$(CARGO) build --bin tailwind-lsp-rust

sql:
	$(CARGO) build --release --bin sql-lsp-rust
sql-debug:
	$(CARGO) build --bin sql-lsp-rust

bash:
	$(CARGO) build --release --bin bash-lsp-rust
bash-debug:
	$(CARGO) build --bin bash-lsp-rust

html:
	$(CARGO) build --release --bin html-lsp-rust
html-debug:
	$(CARGO) build --bin html-lsp-rust

css:
	$(CARGO) build --release --bin css-lsp-rust
css-debug:
	$(CARGO) build --bin css-lsp-rust

json:
	$(CARGO) build --release --bin json-lsp-rust
json-debug:
	$(CARGO) build --bin json-lsp-rust

eslint:
	$(CARGO) build --release --bin eslint-lsp-rust
eslint-debug:
	$(CARGO) build --bin eslint-lsp-rust

dockerfile:
	$(CARGO) build --release --bin dockerfile-lsp-rust
dockerfile-debug:
	$(CARGO) build --bin dockerfile-lsp-rust

markdown:
	$(CARGO) build --release --bin markdown-lsp-rust
markdown-debug:
	$(CARGO) build --bin markdown-lsp-rust

xml:
	$(CARGO) build --release --bin xml-lsp-rust
xml-debug:
	$(CARGO) build --bin xml-lsp-rust

laravel:
	$(CARGO) build --release --bin laravel-lsp-rust
laravel-debug:
	$(CARGO) build --bin laravel-lsp-rust

# --- Test & Clean ---
test:
	$(CARGO) test --all-targets

clean:
	$(CARGO) clean
