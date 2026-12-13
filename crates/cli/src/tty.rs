//! Shared TTY utilities for interactive CLI commands.

use std::io::IsTerminal;

/// Check whether stdout is connected to a terminal; for rendering decisions only,
/// never for gating a prompt (see [`is_prompt_tty`]).
pub fn is_stdout_tty() -> bool {
    ops_core::style::stdout_is_terminal()
}

/// Check whether an interactive prompt can be rendered and answered.
///
/// `inquire` draws on stderr and reads keys from stdin; stdout is never touched,
/// so both of those must be terminals.
pub fn is_prompt_tty() -> bool {
    std::io::stderr().is_terminal() && std::io::stdin().is_terminal()
}

/// Bail with an error if an interactive prompt cannot be rendered and answered.
pub fn require_tty(cmd_name: &str) -> anyhow::Result<()> {
    require_tty_with(cmd_name, is_prompt_tty)
}

/// Testable variant that accepts an injectable prompt-capability check.
pub fn require_tty_with<F: FnOnce() -> bool>(cmd_name: &str, is_tty: F) -> anyhow::Result<()> {
    if !is_tty() {
        anyhow::bail!("{cmd_name} requires an interactive terminal");
    }
    Ok(())
}

/// A name+description pair for use with `inquire::Select` / `inquire::MultiSelect`.
#[derive(Debug)]
pub struct SelectOption {
    pub name: String,
    pub description: String,
}

impl std::fmt::Display for SelectOption {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} — {}", self.name, self.description)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn require_tty_fails_when_not_tty() {
        let result = require_tty_with("test-cmd", || false);
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("interactive terminal"));
    }

    #[test]
    fn require_tty_succeeds_when_tty() {
        let result = require_tty_with("test-cmd", || true);
        assert!(result.is_ok());
    }

    /// Fake stream states; `prompt_gate` mirrors `is_prompt_tty`.
    struct Streams {
        stdout: bool,
        stderr: bool,
        stdin: bool,
    }

    impl Streams {
        fn prompt_gate(&self) -> bool {
            self.stderr && self.stdin
        }
    }

    #[test]
    fn prompt_gate_refuses_when_prompt_stream_is_not_a_terminal_but_stdout_is() {
        // `ops theme select 2>/dev/null` would draw the picker into /dev/null.
        let streams = Streams { stdout: true, stderr: false, stdin: true };
        assert!(streams.stdout, "stdout is a terminal in this scenario");
        let result = require_tty_with("theme select", || streams.prompt_gate());
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("interactive terminal"));
    }

    #[test]
    fn prompt_gate_permits_when_prompt_stream_is_a_terminal_but_stdout_is_not() {
        let streams = Streams { stdout: false, stderr: true, stdin: true };
        assert!(!streams.stdout, "stdout is redirected in this scenario");
        assert!(require_tty_with("theme select", || streams.prompt_gate()).is_ok());
    }

    #[test]
    fn prompt_gate_refuses_when_stdin_is_not_a_terminal() {
        // A prompt that can be drawn but never answered is still a hang.
        let streams = Streams { stdout: true, stderr: true, stdin: false };
        assert!(require_tty_with("theme select", || streams.prompt_gate()).is_err());
    }

    #[test]
    fn select_option_display() {
        let opt =
            SelectOption { name: "build".to_string(), description: "Run cargo build".to_string() };
        assert_eq!(format!("{opt}"), "build — Run cargo build");
    }
}
