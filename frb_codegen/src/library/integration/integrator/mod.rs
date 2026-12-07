mod backend_cargokit;
mod overlay;
mod pubspec;

use self::backend_cargokit::{
    exclude_cargokit_from_outer_analyzer, modify_permissions, setup_cargokit_dependencies,
};
use self::overlay::{compute_replacements, execute_overlay_templates, material_import_for_project};
pub(crate) use self::pubspec::pub_add_dependency_frb;
use self::pubspec::{add_publish_to_none, pub_add_dependencies, NativeAssetsHooks};
use crate::library::commands::cargo::cargo_fetch;
use crate::library::commands::dart_fix::dart_fix;
use crate::library::commands::dart_format::dart_format;
use crate::library::commands::flutter::{
    is_ohos_flutter, platform_list_contains_ohos, resolve_flutter_platforms,
};
use crate::misc::{FvmInstallMode, IntegrationBackend, Template};
use crate::utils::dart_repository::get_dart_package_name;
use crate::utils::path_utils::{find_dart_package_dir, path_to_string};
use anyhow::Result;
use log::{debug, info};
use pathdiff::diff_paths;
use std::env;
use std::path::{Path, PathBuf};

const REFRESH_CARGO_LOCK_ORDERING_ENV_VAR: &str = "FRB_REFRESH_CARGO_LOCK_ORDERING";

struct LocalDependencies {
    dart: String,
    rust: String,
    hooks: Option<String>,
}

impl LocalDependencies {
    fn for_integration(
        enabled: bool,
        dart_root: &Path,
        rust_crate_dir: &str,
        hooks: Option<NativeAssetsHooks>,
        checkout: Option<&Path>,
    ) -> Result<Option<Self>> {
        if !enabled {
            return Ok(None);
        }
        let paths = match checkout {
            Some(checkout) => Self::resolve(dart_root, rust_crate_dir, hooks, checkout)?,
            None => Self {
                dart: "../../frb_dart".to_owned(),
                rust: "../../../frb_rust".to_owned(),
                hooks: hooks.map(|hooks| format!("../../{}", hooks.directory())),
            },
        };
        Ok(Some(paths))
    }

    fn resolve(
        dart_root: &Path,
        rust_crate_dir: &str,
        hooks: Option<NativeAssetsHooks>,
        checkout: &Path,
    ) -> Result<Self> {
        let checkout = env::current_dir()?.join(checkout);
        let package_path = |directory, manifest, base: &Path| -> Result<String> {
            let path = checkout.join(directory);
            anyhow::ensure!(
                path.join(manifest).is_file(),
                "Missing FRB package at {path:?}"
            );
            let path = diff_paths(&path, base).unwrap_or(path);
            Ok(path_to_string(&path)?.replace('\\', "/"))
        };
        let dart = package_path("frb_dart", "pubspec.yaml", dart_root)?;
        let rust = package_path("frb_rust", "Cargo.toml", &dart_root.join(rust_crate_dir))?;
        let hooks = hooks
            .map(|hooks| package_path(hooks.directory(), "pubspec.yaml", dart_root))
            .transpose()?;
        Ok(Self { dart, rust, hooks })
    }
}

pub struct IntegrateConfig {
    pub enable_write_lib: bool,
    pub enable_integration_test: bool,
    pub enable_dart_fix: bool,
    pub enable_dart_format: bool,
    pub enable_local_dependency: bool,
    pub rust_crate_name: Option<String>,
    pub rust_crate_dir: String,
    pub template: Template,
    pub integration_backend: IntegrationBackend,
    pub platforms: Option<String>,
    pub fvm_install_mode: FvmInstallMode,
}

/// Integrate Rust into existing Flutter project.
// ref: https://matejknopp.com/post/flutter_plugin_in_rust_with_no_prebuilt_binaries/
pub fn integrate(config: IntegrateConfig) -> Result<()> {
    let dart_root = find_dart_package_dir(&env::current_dir()?)?;
    debug!("integrate dart_root={dart_root:?}");
    let dart_package_name = get_dart_package_name(&dart_root)?;
    let rust_crate_name = config
        .rust_crate_name
        .clone()
        .unwrap_or(match &config.template {
            Template::App => {
                format!("rust_lib_{dart_package_name}")
            }
            Template::Plugin => dart_package_name.to_owned(),
        });
    let platforms = resolve_flutter_platforms(config.template, config.platforms.clone())?;
    let include_ohos = platform_list_contains_ohos(&platforms);
    let native_assets_hooks = NativeAssetsHooks::select(
        config.integration_backend,
        include_ohos,
        config.platforms.is_none(),
        is_ohos_flutter,
    );

    let checkout = env::var_os("FRB_LOCAL_REPO").map(PathBuf::from);
    let local_dependencies = LocalDependencies::for_integration(
        config.enable_local_dependency,
        &dart_root,
        &config.rust_crate_dir,
        native_assets_hooks,
        checkout.as_deref(),
    )?;
    let local_rust_dependency = local_dependencies.as_ref().map(|dependencies| {
        format!(
            "{{ path = {} }}",
            toml::Value::String(dependencies.rust.clone())
        )
    });

    info!("Overlay template onto project");
    let mut replacements = compute_replacements(
        &config,
        &dart_package_name,
        &rust_crate_name,
        include_ohos,
        native_assets_hooks,
    );
    if let Some(dependency) = local_rust_dependency.as_deref() {
        replacements.insert("REPLACE_ME_RUST_FRB_DEPENDENCY", dependency);
    }
    if config.enable_write_lib {
        replacements.insert(
            "import 'package:material_ui/material_ui.dart';",
            material_import_for_project(&dart_root, config.template, include_ohos)?,
        );
    }
    execute_overlay_templates(
        &replacements,
        &dart_root,
        &config,
        include_ohos,
        &dart_package_name,
    )?;

    if config.enable_local_dependency && config.template == Template::Plugin {
        add_publish_to_none(&dart_root)?;
    }

    if config.integration_backend == IntegrationBackend::Cargokit {
        info!("Modify file permissions");
        modify_permissions(&dart_root, &config.template)?;
    }

    info!("Add pub dependencies");
    pub_add_dependencies(
        config.enable_integration_test,
        local_dependencies.as_ref(),
        &rust_crate_name,
        &config.template,
        config.integration_backend,
        native_assets_hooks,
        config.fvm_install_mode,
    )?;

    if config.integration_backend == IntegrationBackend::Cargokit {
        info!("Setup cargokit dependencies");
        setup_cargokit_dependencies(&dart_root, &config.template, config.fvm_install_mode)?;

        exclude_cargokit_from_outer_analyzer(&dart_root, &config.template)?;
    }

    if config.enable_dart_fix {
        info!("Apply Dart fixes");
        dart_fix(&dart_root, config.fvm_install_mode)?;
    } else {
        info!("Dart fix is disabled.")
    }

    if config.enable_dart_format {
        info!("Format Dart code");
        dart_format(&dart_root, 80, config.fvm_install_mode)?;
    } else {
        info!("Dart format is disabled.");
    }

    maybe_refresh_cargo_lock_ordering(&dart_root, &config.rust_crate_dir)?;

    Ok(())
}

fn maybe_refresh_cargo_lock_ordering(dart_root: &Path, rust_crate_dir: &str) -> Result<()> {
    if !should_refresh_cargo_lock_ordering() {
        debug!(
            "Skip Cargo.lock ordering refresh; set {REFRESH_CARGO_LOCK_ORDERING_ENV_VAR}=1 to enable"
        );
        return Ok(());
    }

    refresh_cargo_lock_ordering(dart_root, rust_crate_dir)
}

fn should_refresh_cargo_lock_ordering() -> bool {
    env::var(REFRESH_CARGO_LOCK_ORDERING_ENV_VAR).unwrap_or_default() == "1"
}

fn refresh_cargo_lock_ordering(dart_root: &Path, rust_crate_dir: &str) -> Result<()> {
    info!("Refresh Cargo.lock ordering because {REFRESH_CARGO_LOCK_ORDERING_ENV_VAR}=1");
    cargo_fetch(&dart_root.join(rust_crate_dir))
}

#[cfg(test)]
mod tests {
    use super::{
        maybe_refresh_cargo_lock_ordering, refresh_cargo_lock_ordering,
        should_refresh_cargo_lock_ordering, LocalDependencies, NativeAssetsHooks,
        REFRESH_CARGO_LOCK_ORDERING_ENV_VAR,
    };
    use serial_test::serial;
    use std::fs;
    use std::path::Path;

    #[test]
    fn resolves_a_sibling_frb_checkout_for_dart_and_rust() {
        let directory = tempfile::tempdir().unwrap();
        let checkout = directory.path().join("frb-checkout");
        let app = directory.path().join("app");
        for manifest in [
            "frb_dart/pubspec.yaml",
            "frb_hooks_ohos/pubspec.yaml",
            "frb_rust/Cargo.toml",
        ] {
            let manifest = checkout.join(manifest);
            fs::create_dir_all(manifest.parent().unwrap()).unwrap();
            fs::write(manifest, "").unwrap();
        }
        let paths = LocalDependencies::for_integration(
            true,
            &app,
            "native/rust",
            Some(NativeAssetsHooks::Ohos),
            Some(&checkout),
        )
        .unwrap()
        .unwrap();
        assert_eq!(paths.dart, "../frb-checkout/frb_dart");
        assert_eq!(paths.rust, "../../../frb-checkout/frb_rust");
        assert_eq!(
            paths.hooks.as_deref(),
            Some("../frb-checkout/frb_hooks_ohos")
        );
    }

    #[test]
    fn uses_example_relative_paths_without_a_checkout_override() {
        for (hooks, expected_hook) in [
            (Some(NativeAssetsHooks::Standard), Some("../../frb_hooks")),
            (Some(NativeAssetsHooks::Ohos), Some("../../frb_hooks_ohos")),
            (None, None),
        ] {
            let paths =
                LocalDependencies::for_integration(true, Path::new("app"), "rust", hooks, None)
                    .unwrap()
                    .unwrap();
            assert_eq!(paths.dart, "../../frb_dart");
            assert_eq!(paths.rust, "../../../frb_rust");
            assert_eq!(paths.hooks.as_deref(), expected_hook);
        }
    }

    #[test]
    fn only_checks_the_local_checkout_when_local_dependencies_are_enabled() {
        let directory = tempfile::tempdir().unwrap();
        let checkout = directory.path().join("missing-checkout");
        let app = directory.path().join("app");

        assert!(
            LocalDependencies::for_integration(false, &app, "rust", None, Some(&checkout))
                .unwrap()
                .is_none()
        );
        let error = LocalDependencies::for_integration(true, &app, "rust", None, Some(&checkout))
            .err()
            .unwrap()
            .to_string();
        assert!(error.starts_with("Missing FRB package at"));
        assert!(error.contains("frb_dart"));
    }

    #[test]
    fn test_refresh_cargo_lock_ordering_real_fetch() {
        let temp_dir = tempfile::tempdir().unwrap();
        let rust_dir = temp_dir.path().join("rust");
        fs::create_dir_all(rust_dir.join("src")).unwrap();
        fs::write(
            rust_dir.join("Cargo.toml"),
            "[package]\nname = \"integrator_refresh_test\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
        )
        .unwrap();
        fs::write(
            rust_dir.join("src/lib.rs"),
            "pub fn answer() -> i32 { 42 }\n",
        )
        .unwrap();

        refresh_cargo_lock_ordering(temp_dir.path(), "rust").unwrap();
    }

    #[test]
    #[serial]
    fn test_should_refresh_cargo_lock_ordering_only_when_env_var_is_one() {
        std::env::remove_var(REFRESH_CARGO_LOCK_ORDERING_ENV_VAR);
        assert!(!should_refresh_cargo_lock_ordering());

        std::env::set_var(REFRESH_CARGO_LOCK_ORDERING_ENV_VAR, "true");
        assert!(!should_refresh_cargo_lock_ordering());

        std::env::set_var(REFRESH_CARGO_LOCK_ORDERING_ENV_VAR, "1");
        assert!(should_refresh_cargo_lock_ordering());

        std::env::remove_var(REFRESH_CARGO_LOCK_ORDERING_ENV_VAR);
    }

    #[test]
    #[serial]
    fn test_maybe_refresh_cargo_lock_ordering_skips_when_env_var_is_not_one() {
        std::env::remove_var(REFRESH_CARGO_LOCK_ORDERING_ENV_VAR);

        let temp_dir = tempfile::tempdir().unwrap();
        maybe_refresh_cargo_lock_ordering(temp_dir.path(), "does-not-need-to-exist").unwrap();

        std::env::set_var(REFRESH_CARGO_LOCK_ORDERING_ENV_VAR, "0");
        maybe_refresh_cargo_lock_ordering(temp_dir.path(), "still-not-used").unwrap();

        std::env::remove_var(REFRESH_CARGO_LOCK_ORDERING_ENV_VAR);
    }
}
