use std::{collections::HashMap, path::PathBuf};

fn main() {
    let manifest = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let library = manifest.join("ui").join("index.slint");
    // Exposed to direct dependents as DEP_TOOLS_FRONTEND_SLINT_UI.
    println!("cargo:ui={}", library.display());

    // Compile the crate's own test window: validates the whole library on every
    // build and gives the unit tests real generated components to drive.
    let config = slint_build::CompilerConfiguration::new()
        .with_library_paths(HashMap::from([("jethaforge".to_string(), library)]))
        .with_style("fluent".into())
        // ElementHandle lookups in the unit tests need the debug info.
        .with_debug_info(true);
    slint_build::compile_with_config(
        manifest.join("ui").join("tests").join("test-window.slint"),
        config,
    )
    .expect("compile Slint test window");
}
