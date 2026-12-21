use std::{fs, panic};

include!(concat!(env!("CARGO_MANIFEST_DIR"), "/build.rs"));

const APP_DIR: &str = "assets/integration_template/cargokit/app/rust_builder/cargokit";
const PLUGIN_DIR: &str = "assets/integration_template/cargokit/plugin/cargokit";

#[test]
fn accepts_the_populated_checkout() {
    main();
}

#[test]
fn reports_each_missing_submodule_and_how_to_restore_it() {
    for missing in [&[APP_DIR][..], &[PLUGIN_DIR], &[APP_DIR, PLUGIN_DIR]] {
        let manifest_dir = tempfile::tempdir().unwrap();
        for dir in [APP_DIR, PLUGIN_DIR] {
            let dir_path = manifest_dir.path().join(dir);
            fs::create_dir_all(&dir_path).unwrap();
            if !missing.contains(&dir) {
                fs::write(dir_path.join("run_build_tool.sh"), "#!/bin/sh\n").unwrap();
            }
        }

        let error =
            panic::catch_unwind(|| required_file_detector::require_submodules(manifest_dir.path()))
                .unwrap_err();
        let message = error.downcast::<String>().unwrap();
        assert!(message.contains("Cargokit git submodules are missing or empty:"));
        assert!(message.contains("git submodule update --init --recursive"));
        let listed = message
            .lines()
            .filter_map(|line| line.strip_prefix("  - "))
            .collect::<Vec<_>>();
        assert_eq!(listed, missing);
    }
}
