//! `OPS__` environment-variable overlay merge.

use anyhow::Context;
use config as config_crate;

use super::super::{merge::merge_config, Config, ConfigOverlay};

/// Merge `OPS__`-prefixed env vars into config.
///
/// Skipped when no `OPS__` var exists: the `config` crate would otherwise
/// deserialize all-defaults and overwrite local settings. Deserialization errors
/// fail fast, and non-UTF-8 `OPS__` keys (invisible to `config`) get a warn.
pub(super) fn merge_env_vars(config: &mut Config) -> anyhow::Result<()> {
    let (has_ops_keys, non_utf8_count) = scan_ops_env_keys();
    if non_utf8_count > 0 {
        tracing::warn!(
            count = non_utf8_count,
            "ignored non-UTF-8 OPS__ environment keys; the `config` crate cannot \
             observe them — operator overrides relying on these keys will not apply"
        );
    }
    if !has_ops_keys {
        return Ok(());
    }
    let env_config = config_crate::Config::builder()
        .add_source(config_crate::Environment::with_prefix("OPS").separator("__"))
        .build()
        .with_context(|| {
            let keys = collect_ops_keys();
            format!("failed to build OPS__ env config (keys: {keys:?})")
        })?;
    let env_overlay: ConfigOverlay = env_config.try_deserialize().with_context(|| {
        let keys = collect_ops_keys();
        format!("failed to deserialize OPS__ env config (keys: {keys:?})")
    })?;
    merge_config(config, env_overlay);
    Ok(())
}

/// Return `(has_ops_keys, non_utf8_count)`, matching raw bytes so non-UTF-8 keys count.
fn scan_ops_env_keys() -> (bool, usize) {
    let mut has_ops = false;
    let mut non_utf8 = 0usize;
    for (k, _) in std::env::vars_os() {
        match k.to_str() {
            Some(s) if s.starts_with("OPS__") => has_ops = true,
            Some(_) => {}
            None => {
                if k.as_encoded_bytes().starts_with(b"OPS__") {
                    non_utf8 = non_utf8.saturating_add(1);
                }
            }
        }
    }
    (has_ops, non_utf8)
}

/// Collect the UTF-8 `OPS__*` env keys; only the error path needs them.
fn collect_ops_keys() -> Vec<String> {
    std::env::vars_os()
        .filter_map(|(k, _)| k.into_string().ok())
        .filter(|k| k.starts_with("OPS__"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    #[serial_test::serial]
    fn scan_ops_env_keys_counts_non_utf8_ops_keys() {
        use std::ffi::OsString;
        use std::os::unix::ffi::OsStringExt;

        // An `OPS__` key whose trailing bytes are not UTF-8.
        let mut raw = b"OPS__BAD_".to_vec();
        raw.extend_from_slice(&[0xff, 0xfe, 0xfd]);
        let key: OsString = OsString::from_vec(raw);
        // SAFETY: test-only guard via #[serial] attribute.
        unsafe { std::env::set_var(&key, "x") };

        let (_, non_utf8) = scan_ops_env_keys();

        // SAFETY: test-only guard via #[serial] attribute.
        unsafe { std::env::remove_var(&key) };

        assert!(non_utf8 >= 1, "non-UTF-8 OPS__ key must be counted");
    }

    #[test]
    #[serial_test::serial]
    fn scan_ops_env_keys_zero_when_only_utf8_keys() {
        // The harness env may already carry OPS__ vars from prior tests; this
        // assertion only pins the non-UTF-8 counter, not the presence flag.
        let (_, non_utf8) = scan_ops_env_keys();
        assert_eq!(non_utf8, 0, "no non-UTF-8 OPS__ keys expected in baseline env");
    }
}
