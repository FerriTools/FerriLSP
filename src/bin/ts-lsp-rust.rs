#![forbid(unsafe_code)]

use lsp_core::lsp::protocol::{SERVER_NAME, SERVER_VERSION};
use lsp_core::lsp::server::LspServer;

fn main() {
    let mut log_level: u8 = 2;
    let mut show_version = false;

    let mut iter = std::env::args().skip(1);
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--stdio" => {}
            "--version" | "-V" => show_version = true,
            "--log-level" => {
                if let Some(val) = iter.next() {
                    if let Ok(n) = val.parse::<u8>() {
                        if (1..=4).contains(&n) {
                            log_level = n;
                        } else {
                            eprintln!(
                                "Invalid '--log-level {}'. Falling back to 'info' level (3).",
                                val
                            );
                            log_level = 3;
                        }
                    }
                }
            }
            _ => {}
        }
    }

    if show_version {
        println!("{} {}", SERVER_NAME, SERVER_VERSION);
        return;
    }

    let mut server = LspServer::new(log_level);
    if let Err(err) = server.run_stdio() {
        eprintln!("TypeScript LSP stdio error: {}", err);
        std::process::exit(1);
    }
}
