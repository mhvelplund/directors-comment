use dc_scan::Delims;
use std::process::ExitCode;

fn main() -> ExitCode {
    dc_protocol::run("typescript", env!("CARGO_PKG_VERSION"), |file, text| {
        // Only the TSX grammar parses JSX; plain TypeScript reads `<T>x` as a cast.
        let language = if file.to_lowercase().ends_with(".tsx") {
            tree_sitter_typescript::LANGUAGE_TSX
        } else {
            tree_sitter_typescript::LANGUAGE_TYPESCRIPT
        };
        dc_scan::scan_tree(&language.into(), &Delims::slashes(), text)
    })
}
