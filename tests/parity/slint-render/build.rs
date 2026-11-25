use std::{collections::HashMap, path::PathBuf};

fn main() {
    let library = PathBuf::from(
        std::env::var_os("DEP_TOOLS_FRONTEND_SLINT_UI")
            .expect("tools-frontend-slint exposes its Slint library"),
    );
    let config = slint_build::CompilerConfiguration::new()
        .with_library_paths(HashMap::from([("jethaforge".to_string(), library)]));
    slint_build::compile_with_config("ui/harness.slint", config).expect("compile parity harness");
}
