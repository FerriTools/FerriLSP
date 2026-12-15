#![forbid(unsafe_code)]

use lsp_core::yaml::server::{YamlLspServer, YAML_SERVER_NAME, YAML_SERVER_VERSION};

fn main() {
    let mut show_version = false;

    for arg in std::env::args().skip(1) {
        if arg == "--version" || arg == "-V" {
            show_version = true;
        }
    }

    if show_version {
        println!("{} {}", YAML_SERVER_NAME, YAML_SERVER_VERSION);
        return;
    }

    let mut server = YamlLspServer::new();
    if let Err(err) = server.run_stdio() {
        eprintln!("YAML LSP stdio error: {}", err);
        std::process::exit(1);
    }
}
