use crate::command_run;
use crate::library::commands::command_runner::{call_shell, ExecuteCommandOptions};
use crate::misc::FvmInstallMode;
use std::path::Path;

pub(crate) fn command_arg_maybe_fvm(
    pwd: Option<&Path>,
    fvm_install_mode: FvmInstallMode,
) -> Option<String> {
    should_use_fvm(pwd, fvm_install_mode).then(|| "fvm".to_owned())
}

fn should_use_fvm(pwd: Option<&Path>, fvm_install_mode: FvmInstallMode) -> bool {
    if pwd.is_some() && !has_fvmrc(pwd.unwrap()) {
        false
    } else {
        let has_fvm_installation_output = has_fvm_installation();
        if fvm_install_mode == FvmInstallMode::Skip {
            // This branch depends on the runner having FVM installed while the user explicitly
            // skips installation; the observable behavior is warning-only.
            // frb-coverage:ignore-start
            log::info!("The user actively skipped installing fvm.");
            // frb-coverage:ignore-end
        } else if has_fvm_installation_output && !is_pinned_version_installed(pwd) {
            fvm_install_flutter_version();
        }
        if !has_fvm_installation_output {
            log::info!("Has .fvmrc but no fvm binary installation, thus skip using fvm.");
        }
        has_fvm_installation_output
    }
}

fn has_fvmrc(pwd: &Path) -> bool {
    find_fvmrc_directory(pwd).is_some()
}

fn find_fvmrc_directory(pwd: &Path) -> Option<&Path> {
    pwd.ancestors()
        .find(|directory| directory.join(".fvmrc").exists())
}

/// Whether FVM has already linked the project to an installed SDK of the version
/// pinned in `.fvmrc`, in which case `fvm install` has nothing left to do.
/// Returns false when unsure, so that `fvm install` still runs.
fn is_pinned_version_installed(pwd: Option<&Path>) -> bool {
    let pwd = pwd.map_or_else(
        || std::env::current_dir().unwrap_or_default(),
        Path::to_owned,
    );
    let Some(directory) = find_fvmrc_directory(&pwd) else {
        return false;
    };
    let Some(version) = read_pinned_version(&directory.join(".fvmrc")) else {
        return false;
    };

    let sdk_link = directory.join(".fvm").join("flutter_sdk");
    std::fs::read_link(&sdk_link).is_ok_and(|target| target.ends_with(version))
        && sdk_link.join("bin").join("flutter").exists()
}

fn read_pinned_version(fvmrc: &Path) -> Option<String> {
    let content = std::fs::read_to_string(fvmrc).ok()?;
    let config: serde_json::Value = serde_json::from_str(&content).ok()?;
    let version = config.get("flutter")?.as_str()?;
    (!version.is_empty()).then(|| version.to_owned())
}

#[allow(clippy::vec_init_then_push)]
fn has_fvm_installation() -> bool {
    command_run!(call_shell[None, Some(ExecuteCommandOptions { log_when_error: Some(false), ..Default::default() })], "fvm", "--version")
        .map_or(false, |res| res.status.success())
}

#[allow(clippy::vec_init_then_push)]
fn fvm_install_flutter_version() -> bool {
    log::info!("Installing Flutter version via FVM…");

    command_run!(call_shell[None, Some(ExecuteCommandOptions { log_when_error: Some(false), ..Default::default() })], "fvm", "install")
        .map_or(false, |res| res.status.success())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

    #[test]
    /// Detects an FVM marker in the requested directory.
    fn detects_an_immediate_fvmrc() -> anyhow::Result<()> {
        let directory = tempdir()?;
        fs::write(directory.path().join(".fvmrc"), "{}")?;

        assert!(has_fvmrc(directory.path()));
        Ok(())
    }

    #[test]
    /// Detects an FVM marker in an ancestor directory.
    fn detects_an_ancestor_fvmrc() -> anyhow::Result<()> {
        let directory = tempdir()?;
        let nested = directory.path().join("nested").join("project");
        fs::create_dir_all(&nested)?;
        fs::write(directory.path().join(".fvmrc"), "{}")?;

        assert!(has_fvmrc(&nested));
        Ok(())
    }

    #[test]
    /// Returns false when the directory hierarchy has no FVM marker.
    fn returns_false_without_an_fvmrc() -> anyhow::Result<()> {
        let directory = tempdir()?;
        let nested = directory.path().join("nested");
        fs::create_dir(&nested)?;

        assert!(!has_fvmrc(&nested));
        Ok(())
    }

    /// Creates a project pinned to `pinned` whose FVM link points at `linked`.
    #[cfg(unix)]
    fn create_linked_project(pinned: &str, linked: &str) -> anyhow::Result<tempfile::TempDir> {
        let directory = tempdir()?;
        let sdk = directory.path().join("versions").join(linked);
        fs::create_dir_all(sdk.join("bin"))?;
        fs::write(sdk.join("bin").join("flutter"), "")?;

        let project = directory.path().join("project");
        fs::create_dir_all(project.join(".fvm"))?;
        fs::write(
            project.join(".fvmrc"),
            format!(r#"{{"flutter": "{pinned}"}}"#),
        )?;
        std::os::unix::fs::symlink(sdk, project.join(".fvm").join("flutter_sdk"))?;
        Ok(directory)
    }

    #[test]
    #[cfg(unix)]
    /// Skips installation when the pinned version is already linked, also from a subdirectory.
    fn detects_an_installed_pinned_version() -> anyhow::Result<()> {
        for version in ["3.47.0", "stable", "some_fork/3.47.0"] {
            let directory = create_linked_project(version, version)?;
            let nested = directory.path().join("project").join("lib");
            fs::create_dir(&nested)?;

            assert!(is_pinned_version_installed(Some(&nested)), "{version}");
        }
        Ok(())
    }

    #[test]
    #[cfg(unix)]
    /// Still installs when the link points at a different version than the pinned one.
    fn ignores_a_link_to_another_version() -> anyhow::Result<()> {
        let directory = create_linked_project("3.47.0", "3.44.0")?;

        assert!(!is_pinned_version_installed(Some(
            &directory.path().join("project")
        )));
        Ok(())
    }

    #[test]
    #[cfg(unix)]
    /// Still installs when the linked SDK has been removed from the FVM cache.
    fn ignores_a_dangling_link() -> anyhow::Result<()> {
        let directory = create_linked_project("3.47.0", "3.47.0")?;
        fs::remove_dir_all(directory.path().join("versions"))?;

        assert!(!is_pinned_version_installed(Some(
            &directory.path().join("project")
        )));
        Ok(())
    }

    #[test]
    /// Still installs when there is no `.fvmrc` to read a pinned version from.
    fn ignores_a_project_without_an_fvmrc() -> anyhow::Result<()> {
        let directory = tempdir()?;

        assert!(!is_pinned_version_installed(Some(directory.path())));
        Ok(())
    }

    #[test]
    #[cfg(unix)]
    /// Still installs when `.fvmrc` does not name a usable version, even with a linked SDK.
    fn ignores_an_fvmrc_without_a_pinned_version() -> anyhow::Result<()> {
        for content in ["not json", "{}", r#"{"flutter": 3}"#, r#"{"flutter": ""}"#] {
            let directory = create_linked_project("3.47.0", "3.47.0")?;
            let project = directory.path().join("project");
            fs::write(project.join(".fvmrc"), content)?;

            assert!(!is_pinned_version_installed(Some(&project)), "{content}");
        }
        Ok(())
    }

    #[test]
    /// Still installs when the project has not been linked to any SDK yet.
    fn ignores_a_project_without_a_link() -> anyhow::Result<()> {
        let directory = tempdir()?;
        fs::write(directory.path().join(".fvmrc"), r#"{"flutter": "3.47.0"}"#)?;

        assert!(!is_pinned_version_installed(Some(directory.path())));
        Ok(())
    }
}
