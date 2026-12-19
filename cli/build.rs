//! Records the target triple, so a missing delegate can be reported with the exact release asset to download.

fn main() {
    let target = std::env::var("TARGET").expect("cargo sets TARGET for build scripts");
    println!("cargo:rustc-env=DC_TARGET={target}");
    println!("cargo:rerun-if-changed=build.rs");
}
