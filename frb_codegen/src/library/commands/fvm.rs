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
    let installed_at = Path::new("versions").join(installed_name(&version));
    // The same marker FVM uses to tell that an SDK is set up, not merely cloned
    std::fs::read_link(&sdk_link).is_ok_and(|target| target.ends_with(installed_at))
        && sdk_link.join("bin/cache/dart-sdk/bin").is_dir()
}

/// The directory under FVM's `versions` that a pinned version is installed into:
/// `fork/version@channel` goes to `fork/version`, while other pins keep their full name.
fn installed_name(pinned: &str) -> &str {
    match pinned.split_once('@') {
        Some((name, _channel)) if name.contains('/') => name,
        _ => pinned,
    }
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
    #[cfg(unix)]
    use crate::library::utils::test_utils::CurrentDirGuard;
    #[cfg(unix)]
    use serial_test::serial;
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
        fs::create_dir_all(sdk.join("bin").join("cache").join("dart-sdk").join("bin"))?;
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
        // (pinned in `.fvmrc`, directory FVM installs it into)
        for (version, installed) in [
            ("3.47.0", "3.47.0"),
            ("stable", "stable"),
            ("3.24.0@beta", "3.24.0@beta"),
            ("some_fork/3.47.0", "some_fork/3.47.0"),
            ("some_fork/3.24.0@beta", "some_fork/3.24.0"),
        ] {
            let directory = create_linked_project(version, installed)?;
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
        for (pinned, linked) in [
            ("3.47.0", "3.44.0"),
            ("3.47.0", "some_fork/3.47.0"),
            ("some_fork/3.47.0", "3.47.0"),
        ] {
            let directory = create_linked_project(pinned, linked)?;

            assert!(
                !is_pinned_version_installed(Some(&directory.path().join("project"))),
                "{pinned} -> {linked}"
            );
        }
        Ok(())
    }

    #[test]
    #[cfg(unix)]
    /// Still installs when the linked SDK was cloned but never set up.
    fn ignores_an_sdk_that_is_not_set_up() -> anyhow::Result<()> {
        let directory = create_linked_project("3.47.0", "3.47.0")?;
        fs::remove_dir_all(directory.path().join("versions/3.47.0/bin/cache"))?;

        assert!(!is_pinned_version_installed(Some(
            &directory.path().join("project")
        )));
        Ok(())
    }

    /// Puts an `fvm` that only records its first argument in front of `PATH`.
    #[cfg(unix)]
    struct FakeFvm {
        directory: tempfile::TempDir,
        path: std::ffi::OsString,
    }

    #[cfg(unix)]
    impl FakeFvm {
        fn install() -> anyhow::Result<Self> {
            use std::os::unix::fs::PermissionsExt;

            let directory = tempdir()?;
            let fvm = directory.path().join("fvm");
            fs::write(
                &fvm,
                "#!/bin/sh\necho \"$1\" >> \"$(dirname \"$0\")/calls\"\n",
            )?;
            fs::set_permissions(&fvm, fs::Permissions::from_mode(0o755))?;

            let path = std::env::var_os("PATH").unwrap_or_default();
            let mut paths = vec![directory.path().to_owned()];
            paths.extend(std::env::split_paths(&path));
            std::env::set_var("PATH", std::env::join_paths(paths)?);
            Ok(Self { directory, path })
        }

        fn take_calls(&self) -> anyhow::Result<String> {
            let calls = self.directory.path().join("calls");
            let content = fs::read_to_string(&calls)?;
            fs::remove_file(calls)?;
            Ok(content)
        }
    }

    #[cfg(unix)]
    impl Drop for FakeFvm {
        fn drop(&mut self) {
            std::env::set_var("PATH", &self.path);
        }
    }

    #[test]
    #[serial]
    #[cfg(unix)]
    /// Runs `fvm install` only when the pinned version is not set up yet,
    /// both for an explicit directory and for the current one.
    fn runs_fvm_install_only_when_needed() -> anyhow::Result<()> {
        let fvm = FakeFvm::install()?;
        let directory = create_linked_project("3.47.0", "3.47.0")?;
        let project = directory.path().join("project");

        assert!(should_use_fvm(Some(&project), FvmInstallMode::Normal));
        assert_eq!(fvm.take_calls()?, "--version\n");

        let _current_dir = CurrentDirGuard::change_to(&project)?;
        assert!(should_use_fvm(None, FvmInstallMode::Normal));
        assert_eq!(fvm.take_calls()?, "--version\n");

        fs::write(project.join(".fvmrc"), r#"{"flutter": "3.44.0"}"#)?;
        assert!(should_use_fvm(Some(&project), FvmInstallMode::Normal));
        assert_eq!(fvm.take_calls()?, "--version\ninstall\n");
        assert!(should_use_fvm(None, FvmInstallMode::Normal));
        assert_eq!(fvm.take_calls()?, "--version\ninstall\n");

        assert!(should_use_fvm(Some(&project), FvmInstallMode::Skip));
        assert_eq!(fvm.take_calls()?, "--version\n");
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
