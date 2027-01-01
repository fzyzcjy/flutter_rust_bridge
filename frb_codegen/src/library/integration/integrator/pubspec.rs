use super::LocalDependencies;
use crate::library::commands::flutter::flutter_pub_add;
use crate::misc::{FvmInstallMode, IntegrationBackend, Template};
use anyhow::Result;
use std::path::Path;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum NativeAssetsHooks {
    Standard,
    Ohos,
}

impl NativeAssetsHooks {
    pub(super) fn select(
        backend: IntegrationBackend,
        include_ohos: bool,
        platforms_inferred: bool,
        supports_ohos: impl FnOnce() -> Result<bool>,
    ) -> Option<Self> {
        match backend {
            IntegrationBackend::Cargokit => None,
            IntegrationBackend::NativeAssets
                if include_ohos && (platforms_inferred || supports_ohos().unwrap_or(false)) =>
            {
                Some(Self::Ohos)
            }
            IntegrationBackend::NativeAssets => Some(Self::Standard),
        }
    }

    pub(super) fn package_name(self) -> &'static str {
        match self {
            Self::Standard => "flutter_rust_bridge_hooks",
            Self::Ohos => "flutter_rust_bridge_hooks_ohos",
        }
    }

    pub(super) fn directory(self) -> &'static str {
        match self {
            Self::Standard => "frb_hooks",
            Self::Ohos => "frb_hooks_ohos",
        }
    }

    fn dependency_args(self, local_path: Option<&str>) -> Vec<String> {
        let package = self.package_name();
        if let Some(local_path) = local_path {
            return vec![package.to_owned(), format!("--path={local_path}")];
        }
        match self {
            Self::Standard => vec![format!("{package}:{}", env!("CARGO_PKG_VERSION"))],
            Self::Ohos => vec![
                package.to_owned(),
                "--git-url=https://github.com/star4277/flutter_rust_bridge.git".to_owned(),
                "--git-ref=feat/ohos-native-assets-hooks".to_owned(),
                "--git-path=frb_hooks_ohos".to_owned(),
            ],
        }
    }
}

// the function signature is not covered while the whole body is covered - looks like a bug in coverage tool
// frb-coverage:ignore-start
pub(super) fn pub_add_dependencies(
    enable_integration_test: bool,
    local_dependencies: Option<&LocalDependencies>,
    rust_crate_name: &str,
    template: &Template,
    integration_backend: IntegrationBackend,
    native_assets_hooks: Option<NativeAssetsHooks>,
    fvm_install_mode: FvmInstallMode,
) -> Result<()> {
    // frb-coverage:ignore-end
    if integration_backend == IntegrationBackend::Cargokit {
        match template {
            Template::App => flutter_pub_add(
                &[rust_crate_name, "--path=rust_builder"],
                None,
                fvm_install_mode,
            )?,
            Template::Plugin => {}
        }
    }

    pub_add_dependency_frb(
        local_dependencies.map(|paths| paths.dart.as_str()),
        None,
        fvm_install_mode,
    )?;
    if let Some(hooks) = native_assets_hooks {
        let args =
            hooks.dependency_args(local_dependencies.and_then(|paths| paths.hooks.as_deref()));
        let args = args.iter().map(String::as_str).collect::<Vec<_>>();
        flutter_pub_add(&args, None, fvm_install_mode)?;
    }

    if matches!(template, Template::Plugin) {
        flutter_pub_add(
            &["integration_test", "--dev", "--sdk=flutter"],
            Some(Path::new("example")),
            fvm_install_mode,
        )?;
    }

    // // Temporarily avoid `^` before https://github.com/flutter/flutter/issues/84270 is fixed
    // flutter_pub_add(&["ffigen:8.0.2", "--dev"])?;

    if enable_integration_test {
        flutter_pub_add(
            &["integration_test", "--dev", "--sdk=flutter"],
            None,
            fvm_install_mode,
        )?;
        // the function signature is not covered while the whole body is covered - looks like a bug in coverage tool
        // frb-coverage:ignore-start
    }
    // frb-coverage:ignore-end

    Ok(())
}

pub(crate) fn pub_add_dependency_frb(
    local_path: Option<&str>,
    pwd: Option<&Path>,
    fvm_install_mode: FvmInstallMode,
) -> Result<()> {
    let package = "flutter_rust_bridge";
    if let Some(local_path) = local_path {
        let path_arg = format!("--path={local_path}");
        flutter_pub_add(&[package, path_arg.as_str()], pwd, fvm_install_mode)?;
    } else {
        // This release dependency path is plumbing into the shell-command wrapper; command behavior
        // is covered by the integrate workflows.
        // frb-coverage:ignore-start
        let version_arg = format!("{package}:{}", env!("CARGO_PKG_VERSION"));
        flutter_pub_add(&[version_arg.as_str()], pwd, fvm_install_mode)?;
        // frb-coverage:ignore-end
    };

    Ok(())
}

pub(super) fn add_publish_to_none(dart_root: &Path) -> Result<()> {
    let path = dart_root.join("pubspec.yaml");
    let text_raw = std::fs::read_to_string(&path)?;
    let text_output = format!("publish_to: none\n{text_raw}");
    std::fs::write(&path, text_output)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selects_ohos_hooks_only_for_ohos_native_assets_on_a_capable_sdk() {
        assert_eq!(
            NativeAssetsHooks::select(IntegrationBackend::Cargokit, true, false, || unreachable!()),
            None,
        );
        assert_eq!(
            NativeAssetsHooks::select(
                IntegrationBackend::NativeAssets,
                false,
                false,
                || unreachable!()
            ),
            Some(NativeAssetsHooks::Standard),
        );
        assert_eq!(
            NativeAssetsHooks::select(IntegrationBackend::NativeAssets, true, false, || Ok(false)),
            Some(NativeAssetsHooks::Standard),
        );
        assert_eq!(
            NativeAssetsHooks::select(IntegrationBackend::NativeAssets, true, false, || Ok(true)),
            Some(NativeAssetsHooks::Ohos),
        );
        assert_eq!(
            NativeAssetsHooks::select(
                IntegrationBackend::NativeAssets,
                true,
                true,
                || unreachable!()
            ),
            Some(NativeAssetsHooks::Ohos),
        );
        assert_eq!(
            NativeAssetsHooks::select(IntegrationBackend::NativeAssets, true, false, || {
                anyhow::bail!("Flutter SDK unavailable")
            }),
            Some(NativeAssetsHooks::Standard),
        );
    }

    #[test]
    fn uses_the_standard_dependency_sources_for_non_ohos_projects() {
        assert_eq!(
            NativeAssetsHooks::Standard.dependency_args(Some("../../frb_hooks")),
            ["flutter_rust_bridge_hooks", "--path=../../frb_hooks"],
        );
        assert_eq!(
            NativeAssetsHooks::Standard.dependency_args(None),
            [concat!(
                "flutter_rust_bridge_hooks:",
                env!("CARGO_PKG_VERSION")
            )],
        );
    }

    #[test]
    fn uses_the_ohos_hooks_from_the_local_checkout_or_fork() {
        assert_eq!(
            NativeAssetsHooks::Ohos.dependency_args(Some("../flutter_rust_bridge/frb_hooks_ohos")),
            [
                "flutter_rust_bridge_hooks_ohos",
                "--path=../flutter_rust_bridge/frb_hooks_ohos"
            ],
        );
        assert_eq!(
            NativeAssetsHooks::Ohos.dependency_args(None),
            [
                "flutter_rust_bridge_hooks_ohos",
                "--git-url=https://github.com/star4277/flutter_rust_bridge.git",
                "--git-ref=feat/ohos-native-assets-hooks",
                "--git-path=frb_hooks_ohos",
            ],
        );
    }
}
