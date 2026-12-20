fn main() {
    #[cfg(windows)]
    {
        let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default();
        let def_path = std::path::Path::new(&manifest_dir).join("exports.def");
        if def_path.exists() {
            println!("cargo:rustc-cdylib-link-arg=/DEF:{}", def_path.display());
            println!("cargo:rerun-if-changed=exports.def");
        }
    }
}
