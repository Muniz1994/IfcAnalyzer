use std::path::Path;

fn main() {
    let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    let icon_path = Path::new(&manifest_dir).join("assets/icons/iconifc.ico");

    println!("cargo:rerun-if-changed={}", icon_path.display());

    winres::WindowsResource::new()
        .set_icon(icon_path.to_str().unwrap())
        .compile()
        .expect("Failed to embed icon");
}
