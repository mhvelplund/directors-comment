use dc_scan::Delims;
use std::process::ExitCode;

fn main() -> ExitCode {
    dc_protocol::run("javascript", env!("CARGO_PKG_VERSION"), |_file, text| {
        dc_scan::scan_tree(&tree_sitter_javascript::LANGUAGE.into(), &Delims::slashes(), text)
    })
}
