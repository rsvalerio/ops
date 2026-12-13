//! `git_info` data provider.

use std::path::Path;

use ops_extension::{Context, DataProvider, DataProviderError, DataProviderSchema};
use serde::Serialize;

use crate::config;
use crate::remote::{RemoteInfo, parse_remote_url};

/// Registry key of the `git_info` provider this crate registers.
pub const DATA_PROVIDER_NAME: &str = "git_info";

/// Local git repository metadata collected from `.git` directly (no subprocess).
#[derive(Debug, Clone, Default, Serialize)]
#[non_exhaustive]
pub struct GitInfo {
    /// Remote host, ASCII-lowercased so comparisons are case-insensitive.
    pub host: Option<String>,
    /// Remote owner segment, case-preserved (forge paths are case-sensitive).
    pub owner: Option<String>,
    /// Repository name without the `.git` suffix, case-preserved.
    pub repo: Option<String>,
    /// Normalised `scheme://host[:port]/owner/repo` URL, userinfo stripped.
    pub remote_url: Option<String>,
    /// Current branch from `.git/HEAD`; `None` on a detached HEAD.
    pub branch: Option<String>,
}

/// Resolve a project repository URL by preferring the manifest-declared value
/// (when non-empty) and falling back to the local git remote.
#[must_use]
pub fn resolve_repository_with_git_fallback(
    cwd: &Path,
    manifest_repo: Option<String>,
) -> Option<String> {
    manifest_repo.filter(|s| !s.is_empty()).or_else(|| GitInfo::collect(cwd).remote_url)
}

impl GitInfo {
    /// Collect git metadata for the given working directory. Always succeeds;
    /// missing data is represented by `None` fields.
    pub fn collect(cwd: &Path) -> Self {
        let Some(git_dir) = config::find_git_dir(cwd) else {
            return Self::default();
        };
        let branch = config::read_head_branch(&git_dir);
        let Some(raw) = config::read_origin_url(&git_dir) else {
            return Self { branch, ..Self::default() };
        };
        if let Some(RemoteInfo { host, owner, repo, url }) = parse_remote_url(raw.as_str()) {
            Self {
                host: Some(host),
                owner: Some(owner),
                repo: Some(repo),
                remote_url: Some(url),
                branch,
            }
        } else {
            // A rejected value is dropped rather than shipped as `remote_url`:
            // pathological scp-style inputs redact to a plausible-looking URL.
            tracing::debug!(
                raw_remote = %raw.as_str(),
                "git remote URL did not match parse_remote_url shape; host/owner/repo and remote_url will be omitted"
            );
            Self { branch, ..Self::default() }
        }
    }
}

/// Data provider serving [`GitInfo`] under the `git_info` key.
pub struct GitInfoProvider;

impl DataProvider for GitInfoProvider {
    fn name(&self) -> &'static str {
        DATA_PROVIDER_NAME
    }

    fn provide(&self, ctx: &mut Context) -> Result<serde_json::Value, DataProviderError> {
        let info = GitInfo::collect(ctx.working_directory());
        serde_json::to_value(&info).map_err(DataProviderError::from)
    }

    fn schema(&self) -> DataProviderSchema {
        use ops_extension::data_field;
        DataProviderSchema::new(
            "Git repository metadata (remote URL, owner/repo, current branch)",
            vec![
                data_field!("host", "Option<String>", "Remote host (e.g. github.com)"),
                data_field!("owner", "Option<String>", "Owner/organization segment"),
                data_field!("repo", "Option<String>", "Repository name"),
                data_field!(
                    "remote_url",
                    "Option<String>",
                    "Normalized origin remote URL, preserving the input scheme (https/http/ssh/git; scp-style becomes ssh) and any explicit port"
                ),
                data_field!(
                    "branch",
                    "Option<String>",
                    "Current branch, or None if HEAD is detached"
                ),
            ],
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collect_no_git_dir() {
        let dir = tempfile::tempdir().unwrap();
        let info = GitInfo::collect(dir.path());
        assert!(info.host.is_none());
        assert!(info.owner.is_none());
        assert!(info.repo.is_none());
        assert!(info.remote_url.is_none());
        assert!(info.branch.is_none());
    }

    #[test]
    fn collect_full_github_remote() {
        let dir = tempfile::tempdir().unwrap();
        let git_dir = dir.path().join(".git");
        std::fs::create_dir(&git_dir).unwrap();
        std::fs::write(
            git_dir.join("config"),
            "[remote \"origin\"]\n\turl = https://github.com/openbao/openbao.git\n",
        )
        .unwrap();
        std::fs::write(git_dir.join("HEAD"), "ref: refs/heads/main\n").unwrap();

        let info = GitInfo::collect(dir.path());
        assert_eq!(info.host.as_deref(), Some("github.com"));
        assert_eq!(info.owner.as_deref(), Some("openbao"));
        assert_eq!(info.repo.as_deref(), Some("openbao"));
        assert_eq!(info.remote_url.as_deref(), Some("https://github.com/openbao/openbao"));
        assert_eq!(info.branch.as_deref(), Some("main"));
    }

    #[test]
    fn collect_branch_without_remote() {
        let dir = tempfile::tempdir().unwrap();
        let git_dir = dir.path().join(".git");
        std::fs::create_dir(&git_dir).unwrap();
        std::fs::write(git_dir.join("HEAD"), "ref: refs/heads/dev\n").unwrap();

        let info = GitInfo::collect(dir.path());
        assert_eq!(info.branch.as_deref(), Some("dev"));
        assert!(info.remote_url.is_none());
        assert!(info.host.is_none());
    }

    #[test]
    fn collect_unparseable_remote_drops_remote_url() {
        let dir = tempfile::tempdir().unwrap();
        let git_dir = dir.path().join(".git");
        std::fs::create_dir(&git_dir).unwrap();
        std::fs::write(
            git_dir.join("config"),
            "[remote \"origin\"]\n\turl = weird-value-without-shape\n",
        )
        .unwrap();

        let info = GitInfo::collect(dir.path());
        assert!(
            info.remote_url.is_none(),
            "unparseable remote must drop remote_url, got: {:?}",
            info.remote_url
        );
        assert!(info.host.is_none());
    }

    /// Bracketed IPv6 because the redacted form of a reg-name host would parse.
    #[test]
    fn collect_unparseable_remote_with_credentials_drops_remote_url() {
        let dir = tempfile::tempdir().unwrap();
        let git_dir = dir.path().join(".git");
        std::fs::create_dir(&git_dir).unwrap();
        std::fs::write(
            git_dir.join("config"),
            "[remote \"origin\"]\n\turl = https://user:tok@[2001:db8::1]/weird\n",
        )
        .unwrap();

        let info = GitInfo::collect(dir.path());
        assert!(
            info.remote_url.is_none(),
            "credentialed unparseable remote must drop remote_url, got: {:?}",
            info.remote_url
        );
    }

    /// `RedactedUrl::redact` fails closed on control bytes, so nothing is
    /// emitted; the no-leak property for emitted values is pinned in `remote.rs`.
    #[test]
    fn collect_drops_remote_url_with_control_bytes() {
        let dir = tempfile::tempdir().unwrap();
        let git_dir = dir.path().join(".git");
        std::fs::create_dir(&git_dir).unwrap();
        let cfg = "[remote \"origin\"]\n\turl = https://host/repo\u{1b}[31m fake\n";
        std::fs::write(git_dir.join("config"), cfg.as_bytes()).unwrap();

        let info = GitInfo::collect(dir.path());
        assert!(
            info.remote_url.is_none(),
            "control-byte url= must be dropped, not emitted: {:?}",
            info.remote_url
        );
        assert!(
            info.host.is_none(),
            "a dropped remote must not leave a host behind either, got: {:?}",
            info.host
        );
    }

    /// The provider relies on this and does not re-redact.
    #[test]
    fn read_origin_url_from_already_redacts_credentials() {
        let cfg = "[remote \"origin\"]\n\turl = https://user:secret@host.example/repo.git\n";
        let url = config::read_origin_url_from(cfg).expect("url");
        let s = url.as_str();
        assert!(
            !s.contains("secret"),
            "read_origin_url_from must redact before returning, got: {s}"
        );
        assert!(!s.contains("user@"), "read_origin_url_from must strip userinfo, got: {s}");
    }

    #[test]
    fn provider_name() {
        assert_eq!(GitInfoProvider.name(), "git_info");
    }

    #[test]
    fn provider_provides_json() {
        let dir = tempfile::tempdir().unwrap();
        let git_dir = dir.path().join(".git");
        std::fs::create_dir(&git_dir).unwrap();
        std::fs::write(
            git_dir.join("config"),
            "[remote \"origin\"]\n\turl = git@github.com:o/r.git\n",
        )
        .unwrap();

        let mut ctx = ops_extension::Context::test_context(dir.path().to_path_buf());
        let v = GitInfoProvider.provide(&mut ctx).unwrap();
        assert_eq!(v.get("remote_url").and_then(|s| s.as_str()), Some("ssh://github.com/o/r"));
        assert_eq!(v.get("host").and_then(|s| s.as_str()), Some("github.com"));
    }
}
