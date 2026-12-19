//! File names `dc` treats specially. Which language reads a file is the registry's job (`registry.rs`).

// <dc 21e96847-76c0-4b88-bed8-16595bb13d43>
/// Whether a file name is a sidecar (and so never scanned for anchors).
pub fn is_sidecar_name(name: &str) -> bool {
    name.ends_with(".dc.yaml") && name.starts_with('.')
}
// </dc 21e96847-76c0-4b88-bed8-16595bb13d43>

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sidecar_names() {
        assert!(is_sidecar_name(".dc.yaml"));
        assert!(is_sidecar_name(".main.go.dc.yaml"));
        assert!(!is_sidecar_name("main.go.dc.yaml"));
        assert!(!is_sidecar_name(".gitlab-ci.yaml"));
    }
}
