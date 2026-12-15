#![forbid(unsafe_code)]
fn main() {
    lsp_core::engines::run_cli_for_engine::<lsp_core::engines::dockerfile::DockerfileEngine>();
}
