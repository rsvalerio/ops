//! Backlog config: the `backlog.config.yml` subset the commands need.
//! Other keys are skipped silently; discovery is cwd-based, no upward walk.

use std::path::Path;

/// The config subset, with the defaults backlog.md ships.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BacklogConfig {
    /// Status column order for `task list` grouping.
    pub statuses: Vec<String>,
    /// Status a fresh task gets when `-s` is absent.
    pub default_status: String,
    /// Backlog directory relative to the workspace root.
    pub backlog_directory: String,
    pub task_prefix: String,
    /// Zero-padding width of the numeric id part.
    pub zero_padded_ids: usize,
}

impl Default for BacklogConfig {
    fn default() -> Self {
        Self {
            statuses: vec![
                "Triage".to_string(),
                "To Do".to_string(),
                "In Progress".to_string(),
                "Done".to_string(),
            ],
            default_status: "Triage".to_string(),
            backlog_directory: ".backlog".to_string(),
            task_prefix: "TASK".to_string(),
            zero_padded_ids: 4,
        }
    }
}

impl BacklogConfig {
    /// Load `<dir>/backlog.config.yml`, or the defaults when it is absent.
    ///
    /// # Errors
    ///
    /// The file cannot be read, or a needed key has an unreadable shape.
    pub fn load(dir: &Path) -> anyhow::Result<Self> {
        let path = dir.join("backlog.config.yml");
        // Only absence means defaults: any other read failure must surface rather
        // than write tasks with the wrong prefix and status.
        let src = match std::fs::read_to_string(&path) {
            Ok(src) => src,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => anyhow::bail!("reading {}: {e}", path.display()),
        };
        if src.trim().is_empty() {
            return Ok(Self::default());
        }
        Self::parse(&src).map_err(|e| anyhow::anyhow!("parsing {}: {e:#}", path.display()))
    }

    /// Render the five honored keys in the shape [`Self::parse`] reads back.
    #[must_use = "rendering without writing the file discards the output"]
    pub fn to_yaml(&self) -> String {
        let statuses =
            self.statuses.iter().map(|s| format!("\"{s}\"")).collect::<Vec<_>>().join(", ");
        // One literal so the byte shape is greppable.
        #[rustfmt::skip]
        let doc = format!(
            "default_status: \"{}\"\nstatuses: [{}]\nzero_padded_ids: {}\ntask_prefix: \"{}\"\nbacklog_directory: \"{}\"\n",
            self.default_status, statuses, self.zero_padded_ids, self.task_prefix, self.backlog_directory,
        );
        doc
    }

    /// Parse config text: flat `key: value` entries plus the `statuses` flow list.
    ///
    /// # Errors
    ///
    /// A needed key with an unreadable shape.
    pub fn parse(src: &str) -> anyhow::Result<Self> {
        let mut cfg = Self::default();
        for (idx, line) in src.lines().enumerate() {
            let line_no = idx.saturating_add(1);
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            let Some((key, rest)) = trimmed.split_once(':') else {
                continue;
            };
            let rest = rest.trim();
            if rest.is_empty() {
                continue;
            }
            match key {
                "statuses" => {
                    let items = parse_flow_list(rest).ok_or_else(|| {
                        anyhow::anyhow!("line {line_no}: `statuses` is not a list")
                    })?;
                    if !items.is_empty() {
                        cfg.statuses = items;
                    }
                }
                "default_status" => cfg.default_status = unquote(rest),
                "backlog_directory" => cfg.backlog_directory = unquote(rest),
                "task_prefix" => cfg.task_prefix = unquote(rest),
                "zero_padded_ids" => {
                    cfg.zero_padded_ids = rest.parse::<usize>().map_err(|_| {
                        anyhow::anyhow!("line {line_no}: `zero_padded_ids` is not a number: {rest}")
                    })?;
                }
                _ => {}
            }
        }
        Ok(cfg)
    }
}

/// Write `<dir>/backlog.config.yml` with `cfg`'s five keys, claiming the
/// name with a no-clobber atomic link so an existing file is never replaced.
///
/// # Errors
///
/// The file already exists, or the atomic write failed.
pub fn write_config_yml(dir: &Path, cfg: &BacklogConfig) -> anyhow::Result<()> {
    let path = dir.join("backlog.config.yml");
    crate::cmd::atomic_write_noclobber(&path, &cfg.to_yaml())
}

/// Split a YAML flow list `["a", "b"]`; `None` when not bracketed.
fn parse_flow_list(src: &str) -> Option<Vec<String>> {
    let inner = src.strip_prefix('[')?.strip_suffix(']')?;
    if inner.trim().is_empty() {
        return Some(Vec::new());
    }
    let mut items = Vec::new();
    for candidate in inner.split(',') {
        let item = unquote(candidate.trim());
        if item.is_empty() {
            return None;
        }
        items.push(item);
    }
    Some(items)
}

fn unquote(value: &str) -> String {
    value
        .strip_prefix('"')
        .and_then(|v| v.strip_suffix('"'))
        .or_else(|| value.strip_prefix('\'').and_then(|v| v.strip_suffix('\'')))
        .unwrap_or(value)
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    const REAL_CONFIG: &str = "\
project_name: \"ops\"
default_status: \"Triage\"
statuses: [\"Triage\", \"To Do\", \"In Progress\", \"Done\"]
labels: []
definition_of_done: []
date_format: yyyy-mm-dd
max_column_width: 20
auto_open_browser: true
default_port: 6420
remote_operations: true
auto_commit: false
zero_padded_ids: 4
bypass_git_hooks: false
check_active_branches: true
active_branch_days: 30
task_prefix: \"TASK\"
backlog_directory: \".backlog\"
";

    #[test]
    fn parses_the_real_repo_config() {
        let cfg = BacklogConfig::parse(REAL_CONFIG).expect("must parse");
        assert_eq!(cfg.statuses, vec!["Triage", "To Do", "In Progress", "Done"]);
        assert_eq!(cfg.default_status, "Triage");
        assert_eq!(cfg.backlog_directory, ".backlog");
        assert_eq!(cfg.task_prefix, "TASK");
        assert_eq!(cfg.zero_padded_ids, 4);
    }

    #[test]
    fn missing_file_yields_defaults() {
        let dir = tempfile::tempdir().expect("tempdir");
        let cfg = BacklogConfig::load(dir.path()).expect("load");
        assert_eq!(cfg, BacklogConfig::default());
    }

    #[test]
    fn bad_zero_padding_is_an_error_naming_the_value() {
        let err = BacklogConfig::parse("zero_padded_ids: wide\n").expect_err("must fail");
        let rendered = format!("{err:#}");
        assert!(rendered.contains("zero_padded_ids"), "error must name the key, got: {rendered}");
    }

    #[test]
    fn to_yaml_round_trips_through_parse() {
        let rendered = BacklogConfig::default().to_yaml();
        assert_eq!(BacklogConfig::parse(&rendered).expect("must parse"), BacklogConfig::default());
    }

    #[test]
    fn to_yaml_round_trips_custom_values() {
        let cfg = BacklogConfig {
            statuses: vec!["Review".to_string(), "Doing".to_string(), "Signed Off".to_string()],
            default_status: "Review".to_string(),
            backlog_directory: "tasks-tree".to_string(),
            task_prefix: "ISSUE".to_string(),
            zero_padded_ids: 6,
        };
        let parsed = BacklogConfig::parse(&cfg.to_yaml()).expect("must parse");
        assert_eq!(parsed, cfg);
    }

    #[test]
    fn to_yaml_is_the_five_key_subset() {
        let src = BacklogConfig::default().to_yaml();
        assert_eq!(
            src,
            "default_status: \"Triage\"\n\
             statuses: [\"Triage\", \"To Do\", \"In Progress\", \"Done\"]\n\
             zero_padded_ids: 4\n\
             task_prefix: \"TASK\"\n\
             backlog_directory: \".backlog\"\n"
        );
    }

    #[test]
    fn write_config_yml_refuses_an_existing_file() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("backlog.config.yml");
        std::fs::write(&path, "existing").expect("seed");
        let err = write_config_yml(dir.path(), &BacklogConfig::default()).expect_err("must fail");
        let rendered = format!("{err:#}");
        assert!(
            rendered.contains("refusing to overwrite"),
            "error must state the refusal, got: {rendered}"
        );
        assert_eq!(
            std::fs::read_to_string(&path).expect("read"),
            "existing",
            "the existing file must be untouched"
        );
    }

    #[test]
    fn write_config_yml_writes_a_loadable_file() {
        let dir = tempfile::tempdir().expect("tempdir");
        write_config_yml(dir.path(), &BacklogConfig::default()).expect("write");
        assert_eq!(BacklogConfig::load(dir.path()).expect("load"), BacklogConfig::default());
    }
}
