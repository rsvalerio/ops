//! Shared platform path helpers.
//!
//! `home_dir` is the canonical "user home directory" probe used across the
//! crate. Resolution order is platform-gated:
//!
//! - **Unix:** `HOME` only; a polluted `USERPROFILE` must not redirect every
//!   `~` expansion in argv / cwd / env.
//! - **Windows / non-Unix:** `HOME` first (set by Git Bash / WSL / MSYS),
//!   then `USERPROFILE` (`C:\Users\X`) as the Windows-native fallback.
//!
//! HOME-first on non-Unix keeps `~` consistent with Git Bash / WSL / MSYS, which
//! set `HOME` to the user's intended home; the global config path resolution
//! makes the same trade-off for `XDG_CONFIG_HOME`.
//!
//! This is the *user home*; for the config base use `config::loader::global_config_path`.

use std::path::PathBuf;

/// Resolve the current user's home directory from the environment.
///
/// Returns `None` if no platform-appropriate variable is set:
/// - on Unix, when `HOME` is unset;
/// - on Windows, when neither `HOME` nor `USERPROFILE` is set.
pub fn home_dir() -> Option<PathBuf> {
    let from_home = std::env::var_os("HOME");
    #[cfg(not(unix))]
    {
        from_home.or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from)
    }
    #[cfg(unix)]
    {
        from_home.map(PathBuf::from)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serial_test::serial;

    #[cfg(unix)]
    #[test]
    #[serial]
    fn home_dir_ignores_userprofile_on_unix() {
        let saved_home = std::env::var_os("HOME");
        let saved_up = std::env::var_os("USERPROFILE");
        // SAFETY: serial-gated mutation of process env.
        unsafe {
            std::env::remove_var("HOME");
            std::env::set_var("USERPROFILE", "/should/not/be/used");
        }
        let resolved = home_dir();
        // SAFETY: restore.
        unsafe {
            match saved_home {
                Some(v) => std::env::set_var("HOME", v),
                None => std::env::remove_var("HOME"),
            }
            match saved_up {
                Some(v) => std::env::set_var("USERPROFILE", v),
                None => std::env::remove_var("USERPROFILE"),
            }
        }
        assert!(resolved.is_none(), "USERPROFILE must NOT be honored on Unix; got {resolved:?}");
    }
}
