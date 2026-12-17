fn main() {
    required_file_detector::run();
}

mod required_file_detector {
    use std::path::{Path, PathBuf};

    const REQUIRED_ASSET_DIRS: [&str; 2] = [
        "assets/integration_template/cargokit/app/rust_builder/cargokit",
        "assets/integration_template/cargokit/plugin/cargokit",
    ];

    pub(super) fn run() {
        let manifest_dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
        println!("cargo:rerun-if-changed=assets");
        require_submodules(&manifest_dir);
    }

    pub(super) fn require_submodules(manifest_dir: &Path) {
        let missing = REQUIRED_ASSET_DIRS
            .into_iter()
            .filter(|dir| !is_populated(&manifest_dir.join(dir)))
            .collect::<Vec<_>>();
        if !missing.is_empty() {
            panic!("{}", error_message(&missing));
        }
    }

    fn is_populated(dir: &Path) -> bool {
        dir.join("run_build_tool.sh").is_file()
    }

    fn error_message(missing: &[&str]) -> String {
        format!(
            "\n\n\
             Cargokit git submodules are missing or empty:\n\
             {}\n\n\
             These are embedded into the binary at compile time, so building now would\n\
             produce a `flutter_rust_bridge_codegen` whose `create`/`integrate` output\n\
             is missing the cargokit build scripts.\n\n\
             To fix, run at the repository root:\n\
             \x20   git submodule update --init --recursive\n\n\
             (If you are building from a crates.io release rather than a git checkout,\n\
             this indicates a packaging problem; please report it.)\n",
            missing
                .iter()
                .map(|dir| format!("  - {dir}"))
                .collect::<Vec<_>>()
                .join("\n")
        )
    }
}
