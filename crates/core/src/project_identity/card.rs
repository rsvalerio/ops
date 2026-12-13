//! `AboutCard` construction and rendering.

use std::collections::HashSet;

use super::format::{
    compose_codebase_value, compose_project_value, compose_stack_value, field_emoji,
};
use super::ProjectIdentity;
use crate::output::{display_width, pad_to_display_width};
use crate::style::dim_gated;
use crate::text::format_number;
use crate::ui::sanitise_line;

/// Rendering-ready about card, derived from [`ProjectIdentity`].
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct AboutCard {
    pub description: Option<String>,
    /// Key-value fields, e.g. `("stack", "Rust · Edition 2021")`, in render order.
    pub fields: Vec<(String, String)>,
}

struct FieldSpec {
    label: String,
    value: Option<String>,
}

/// Clone an `Option<String>` only when it has non-whitespace content.
fn non_empty_clone(opt: Option<&String>) -> Option<String> {
    opt.filter(|s| !s.trim().is_empty()).cloned()
}

/// Compute only the field specs `show` accepts, skipping the value-building work for the rest.
fn shown_field_specs(id: &ProjectIdentity, show: &dyn Fn(&str) -> bool) -> Vec<FieldSpec> {
    // Canonical render order: keep in sync with BASE_ABOUT_FIELDS.
    let ids: [&'static str; 8] = [
        "project",
        "stack",
        "license",
        "modules",
        "codebase",
        "dependencies",
        "repository",
        "homepage",
    ];
    ids.iter()
        .copied()
        .filter(|fid| show(fid))
        .map(|fid| match fid {
            "project" => FieldSpec { label: "project".into(), value: compose_project_value(id) },
            "stack" => FieldSpec { label: "stack".into(), value: compose_stack_value(id) },
            "license" => {
                FieldSpec { label: "license".into(), value: non_empty_clone(id.license.as_ref()) }
            }
            "modules" => FieldSpec {
                label: id.module_label.clone(),
                value: id.module_count.map(|c| c.to_string()),
            },
            "codebase" => FieldSpec { label: "codebase".into(), value: compose_codebase_value(id) },
            "dependencies" => FieldSpec {
                label: "dependencies".into(),
                value: id.dependency_count.filter(|&c| c > 0).map(|c| {
                    // Saturate rather than wrap into a negative i64.
                    let n = i64::try_from(c).unwrap_or(i64::MAX);
                    format!("{} dependenc{}", format_number(n), if c == 1 { "y" } else { "ies" })
                }),
            },
            "repository" => FieldSpec {
                label: "repository".into(),
                value: non_empty_clone(id.repository.as_ref()),
            },
            "homepage" => {
                FieldSpec { label: "homepage".into(), value: non_empty_clone(id.homepage.as_ref()) }
            }
            // Unreachable: every entry of `ids` has an arm.
            _ => FieldSpec { label: (*fid).to_string(), value: None },
        })
        .collect()
}

fn push_special_fields(
    fields: &mut Vec<(String, String)>,
    id: &ProjectIdentity,
    show: &dyn Fn(&str) -> bool,
    explicit_filter: bool,
) {
    if show("authors") && !id.authors.is_empty() {
        let label = if id.authors.len() == 1 { "author" } else { "authors" };
        fields.push((label.to_string(), id.authors.join(", ")));
    }
    // Unknown coverage renders "not collected" only when explicitly requested.
    if show("coverage") {
        match id.coverage_percent {
            Some(pct) => fields.push(("coverage".to_string(), format!("{pct:.1}%"))),
            None if explicit_filter => {
                fields.push(("coverage".to_string(), "not collected".to_string()));
            }
            None => {}
        }
    }
}

impl AboutCard {
    /// Start an [`AboutCardBuilder`].
    #[must_use]
    pub fn builder() -> AboutCardBuilder {
        AboutCardBuilder::default()
    }

    /// An about card for `id` with every standard field visible.
    #[must_use]
    pub fn from_identity(id: &ProjectIdentity) -> Self {
        Self::from_identity_filtered(id, None)
    }

    /// An about card for `id`, showing only the fields whose ids appear in
    /// `visible_fields` (`None` shows every field).
    #[must_use]
    pub fn from_identity_filtered(id: &ProjectIdentity, visible_fields: Option<&[String]>) -> Self {
        let visible: Option<HashSet<&str>> =
            visible_fields.map(|f| f.iter().map(String::as_str).collect());
        let show =
            |field_id: &str| -> bool { visible.as_ref().is_none_or(|set| set.contains(field_id)) };

        let mut fields: Vec<(String, String)> = shown_field_specs(id, &show)
            .into_iter()
            .filter_map(|spec| spec.value.map(|v| (spec.label, v)))
            .collect();

        push_special_fields(&mut fields, id, &show, visible_fields.is_some());

        Self::builder().description(id.description.clone()).fields(fields).build()
    }

    /// Render the about card as styled text lines; `is_tty` enables ANSI colors.
    #[must_use]
    pub fn render(&self, is_tty: bool) -> String {
        let mut lines: Vec<String> = Vec::new();

        if let Some(desc) = &self.description {
            // Descriptions come from attacker-controllable manifests: strip control bytes.
            lines.push(String::new());
            lines.push(format!("  {}", sanitised(desc)));
        }

        if !self.fields.is_empty() {
            if !lines.is_empty() {
                lines.push(String::new());
            }
            // Align by display width, not byte length.
            let max_key_len = self.fields.iter().map(|(k, _)| display_width(k)).max().unwrap_or(0);
            let cont_indent = continuation_indent(max_key_len);
            for (key, value) in &self.fields {
                lines.extend(render_field(key, value, max_key_len, &cont_indent, is_tty));
            }
        }

        lines.join("\n")
    }
}

/// Builder for [`AboutCard`].
#[derive(Debug, Clone, Default)]
pub struct AboutCardBuilder {
    description: Option<String>,
    fields: Vec<(String, String)>,
}

impl AboutCardBuilder {
    /// Sets the card's description line (`None` omits it).
    #[must_use]
    pub fn description(mut self, description: Option<String>) -> Self {
        self.description = description;
        self
    }

    /// Sets the card's `key = value` rows, in order.
    #[must_use]
    pub fn fields(mut self, fields: Vec<(String, String)>) -> Self {
        self.fields = fields;
        self
    }

    /// Builds the card from the setter-supplied description and fields.
    #[must_use]
    pub fn build(self) -> AboutCard {
        AboutCard { description: self.description, fields: self.fields }
    }
}

// Row layout: LEADING + emoji (EMOJI_COLS) + KEY_SEP + key padded to
// `max_key_len + KEY_PAD` + VALUE_SEP + value.
const LEADING_COLS: usize = 2;
/// The emoji column is a fixed two-cell slot: some glyphs (⬢, ▸) are one cell wide, so
/// [`render_field`] pads every glyph to this width.
const EMOJI_COLS: usize = 2;
const KEY_SEP_COLS: usize = 1;
const KEY_PAD_COLS: usize = 2;
const VALUE_SEP_COLS: usize = 1;

/// Spaces aligning value continuation lines under the first value line.
fn continuation_indent(max_key_len: usize) -> String {
    " ".repeat(
        LEADING_COLS
            .saturating_add(EMOJI_COLS)
            .saturating_add(KEY_SEP_COLS)
            .saturating_add(max_key_len.saturating_add(KEY_PAD_COLS))
            .saturating_add(VALUE_SEP_COLS),
    )
}

/// Escape ESC/control bytes in attacker-controlled text before it reaches stdout.
fn sanitised(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    sanitise_line(line, &mut out);
    out
}

/// Render a single `(key, value)` row into its first line plus any
/// continuation lines, applying `dim` styling to values when `is_tty`.
fn render_field(
    key: &str,
    value: &str,
    max_key_len: usize,
    cont_indent: &str,
    is_tty: bool,
) -> Vec<String> {
    let styled = |s: &str| dim_gated(s, is_tty).into_owned();
    let emoji = pad_to_display_width(field_emoji(key, value), EMOJI_COLS);
    let mut value_lines = value.split('\n');
    let first = value_lines.next().unwrap_or("");
    let padded_key = pad_to_display_width(key, max_key_len.saturating_add(KEY_PAD_COLS));
    let mut out = vec![format!("  {} {} {}", emoji, padded_key, styled(&sanitised(first)))];
    for cont in value_lines {
        out.push(format!("{}{}", cont_indent, styled(&sanitised(cont))));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A multi-byte key must not shift the value column.
    #[test]
    fn render_field_aligns_multi_byte_key_by_display_width() {
        let card = AboutCardBuilder::default()
            .fields(vec![
                ("name".to_string(), "alpha".to_string()),
                ("名前".to_string(), "beta".to_string()),
            ])
            .build();
        let rendered = card.render(false);
        let lines: Vec<&str> = rendered.lines().collect();
        let name_line = lines.iter().find(|l| l.contains("alpha")).unwrap();
        let cjk_line = lines.iter().find(|l| l.contains("beta")).unwrap();
        let value_col = |line: &str, value: &str| -> usize {
            let idx = line.find(value).unwrap();
            display_width(line.get(..idx).expect("find returns a char boundary"))
        };
        assert_eq!(
            value_col(name_line, "alpha"),
            value_col(cjk_line, "beta"),
            "value column must align by display width"
        );
    }

    /// Width-1 and width-2 glyph rows must start their value at the same column.
    #[test]
    fn render_field_aligns_rows_mixing_width_1_and_width_2_glyphs() {
        let card = AboutCardBuilder::default()
            .fields(vec![
                ("license".to_string(), "alpha".to_string()),
                ("stack".to_string(), "Node".to_string()),
                ("crate".to_string(), "gamma".to_string()),
            ])
            .build();
        let rendered = card.render(false);
        let lines: Vec<&str> = rendered.lines().collect();
        let value_col = |value: &str| -> usize {
            let line = lines
                .iter()
                .find(|l| l.contains(value))
                .unwrap_or_else(|| panic!("no rendered line contains {value:?}"));
            let idx = line.find(value).unwrap();
            display_width(line.get(..idx).expect("find returns a char boundary"))
        };
        assert_eq!(display_width(field_emoji("stack", "Node")), 1);
        assert_eq!(display_width(field_emoji("license", "alpha")), 2);

        assert_eq!(
            value_col("alpha"),
            value_col("Node"),
            "a width-1 stack glyph must not shift its value column"
        );
        assert_eq!(
            value_col("alpha"),
            value_col("gamma"),
            "the width-1 fallback glyph must not shift its value column"
        );
    }

    /// A width-1-emoji row's continuation lines align with its first value line.
    #[test]
    fn multi_line_value_on_width_1_emoji_row_aligns_its_continuation() {
        let card = AboutCardBuilder::default()
            .fields(vec![
                ("license".to_string(), "alpha".to_string()),
                ("stack".to_string(), "Node\nESM".to_string()),
            ])
            .build();
        let rendered = card.render(false);
        let lines: Vec<&str> = rendered.lines().collect();
        let col = |value: &str| -> usize {
            let line = lines
                .iter()
                .find(|l| l.contains(value))
                .unwrap_or_else(|| panic!("no rendered line contains {value:?}"));
            let idx = line.find(value).unwrap();
            display_width(line.get(..idx).expect("find returns a char boundary"))
        };
        assert_eq!(
            col("Node"),
            col("ESM"),
            "continuation must align with its own first value line"
        );
    }

    #[test]
    fn non_empty_clone_treats_whitespace_as_none() {
        assert_eq!(non_empty_clone(None), None);
        assert_eq!(non_empty_clone(Some(&String::new())), None);
        assert_eq!(non_empty_clone(Some(&"   ".to_string())), None);
        assert_eq!(non_empty_clone(Some(&"\t\n".to_string())), None);
        assert_eq!(non_empty_clone(Some(&"foo".to_string())), Some("foo".to_string()));
    }

    #[test]
    fn filtered_card_skips_codebase_when_only_project_requested() {
        let id = ProjectIdentity {
            name: "ops".into(),
            stack_label: "Rust".into(),
            project_path: "/p".into(),
            module_label: "crates".into(),
            loc: Some(1_000),
            file_count: Some(10),
            languages: vec![],
            ..Default::default()
        };
        let card = AboutCard::from_identity_filtered(&id, Some(&["project".to_string()]));
        let ids: Vec<&str> = card.fields.iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(ids, vec!["project"], "only project should be rendered");
    }

    #[test]
    fn render_strips_ansi_escapes_from_field_values() {
        let id = ProjectIdentity {
            name: "ops\x1b[2Jhostile".into(),
            stack_label: "Rust".into(),
            project_path: "/p".into(),
            module_label: "crates".into(),
            description: Some("desc\x1b[31m".into()),
            ..Default::default()
        };
        let out = AboutCard::from_identity(&id).render(false);
        assert!(!out.contains('\x1b'), "raw ESC must not reach rendered output: {out:?}");
        assert!(out.contains("\\x1b"), "ESC should be hex-escaped: {out:?}");
    }
}
