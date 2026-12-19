use dc_scan::Delims;
use std::process::ExitCode;

fn main() -> ExitCode {
    dc_protocol::run("go", env!("CARGO_PKG_VERSION"), |_file, text| {
        dc_scan::scan_tree(&tree_sitter_go::LANGUAGE.into(), &Delims::slashes(), text)
    })
}
