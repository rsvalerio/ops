//! Error detail rendering for failed steps.

use ops_core::output::{tail_lines, ErrorDetail};
use ops_theme::ConfigurableTheme;

/// Renders error detail blocks for failed steps.
pub struct ErrorDetailRenderer<'a> {
    theme: &'a ConfigurableTheme,
    columns: u16,
}

impl<'a> ErrorDetailRenderer<'a> {
    #[must_use]
    pub const fn new(theme: &'a ConfigurableTheme, columns: u16) -> Self {
        Self { theme, columns }
    }

    #[must_use]
    pub fn render(&self, message: &str, stderr_tail: &[String]) -> Vec<String> {
        let detail = ErrorDetail::new(message.to_string(), stderr_tail.to_vec());
        self.theme.render_error_detail(&detail, self.columns)
    }

    /// Stringify the last `max_lines` of a step's stderr ring.
    #[must_use]
    pub fn extract_stderr_tail(stderr_lines: &[Box<str>], max_lines: usize) -> Vec<String> {
        tail_lines(stderr_lines, max_lines).iter().map(std::string::ToString::to_string).collect()
    }
}
