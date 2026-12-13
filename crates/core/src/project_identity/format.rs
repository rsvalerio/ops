//! Formatting and composition helpers for `ProjectIdentity` rendering.

use super::{region_display, ProjectIdentity, RegionStat};
use crate::output::{display_width, pad_to_display_width};
use crate::text::format_number;

fn push_non_empty(parts: &mut Vec<String>, s: &str) {
    if !s.is_empty() {
        parts.push(s.to_string());
    }
}

fn push_non_empty_opt(parts: &mut Vec<String>, opt: Option<&str>) {
    if let Some(s) = opt {
        push_non_empty(parts, s);
    }
}

/// Map a field (key, value) pair to its emoji prefix; `stack` is value-aware.
pub(super) fn field_emoji(key: &str, value: &str) -> &'static str {
    match key {
        "stack" => stack_emoji(value),
        "license" => "\u{1f4dc}",         // 📜
        "project" => "\u{1f3f7}\u{fe0f}", // 🏷️
        "crates" | "packages" | "modules" | "subprojects" => "\u{1f4e6}", // 📦
        "codebase" => "\u{1f4dd}",        // 📝
        "author" | "authors" => "\u{1f464}", // 👤
        "repository" => "\u{1f517}",      // 🔗
        "homepage" => "\u{1f310}",        // 🌐
        "dependencies" => "\u{1f9e9}",    // 🧩
        "coverage" => "\u{1f9ea}",        // 🧪
        _ => "\u{25b8}",                  // ▸ fallback
    }
}

/// Stack-line emoji from the label's first token, via [`language_emoji`] except for
/// Node/JavaScript (runtime glyph ⬢ rather than 🟨) and the generic fallback (📚 rather than 📄).
fn stack_emoji(value: &str) -> &'static str {
    let label = value.split_whitespace().next().unwrap_or("");
    match label {
        "Node" | "JavaScript" => "\u{2b22}", // ⬢ runtime/platform glyph
        other => match language_emoji(other) {
            "\u{1f4c4}" => "\u{1f4da}",
            glyph => glyph,
        },
    }
}

/// Canonical language-to-glyph mapping, falling back to a generic document icon.
// The explicit "Markdown" arm records a deliberate choice, not a missing mapping.
#[allow(clippy::match_same_arms)]
fn language_emoji(name: &str) -> &'static str {
    match name {
        "Rust" => "\u{1f980}",                                   // 🦀
        "Go" => "\u{1f439}",                                     // 🐹
        "Python" => "\u{1f40d}",                                 // 🐍
        "Java" => "\u{2615}",                                    // ☕
        "JavaScript" | "Node" => "\u{1f7e8}",                    // 🟨
        "TypeScript" => "\u{1f537}",                             // 🔷
        "Ruby" => "\u{1f48e}",                                   // 💎
        "Shell" | "Bash" | "Zsh" | "Fish" | "Sh" => "\u{1f41a}", // 🐚
        "HTML" => "\u{1f310}",                                   // 🌐
        "CSS" | "SCSS" | "Sass" | "Less" => "\u{1f3a8}",         // 🎨
        "SVG" => "\u{1f5bc}\u{fe0f}",                            // 🖼️
        "Markdown" => "\u{1f4c4}",                               // 📄
        "YAML" => "\u{1f9fe}",                                   // 🧾
        "TOML" => "\u{1f527}",                                   // 🔧
        "JSON" => "\u{1f4cb}",                                   // 📋
        "XML" => "\u{1f9be}",                                    // 🦾 (loose)
        "SQL" => "\u{1f5c4}\u{fe0f}",                            // 🗄️
        "Dockerfile" | "Docker" => "\u{1f433}",                  // 🐳
        "Makefile" | "CMake" => "\u{1f6e0}\u{fe0f}",             // 🛠️
        "Handlebars" => "\u{1fa84}",                             // 🪄
        "Protocol Buffers" => "\u{1f4e6}",                       // 📦
        "Terraform" | "HCL" => "\u{1f4a0}",                      // 💠
        "Ansible" => "\u{1f170}\u{fe0f}",                        // 🅰️
        "Kotlin" => "\u{1f7e3}",                                 // 🟣
        "Swift" => "\u{1f426}",                                  // 🐦
        "C" | "C++" | "C Header" => "\u{1f52c}",                 // 🔬 (loose)
        "C#" => "\u{1f3b5}",                                     // 🎵 (loose play on sharp)
        _ => "\u{1f4c4}",                                        // 📄 generic
    }
}

/// Per-region glyph for the codebase breakdown, falling back to ▸ like [`field_emoji`].
fn region_emoji(name: &str) -> &'static str {
    match name {
        "production" => "\u{1f3ed}", // 🏭
        "test" => "\u{1f9ea}",       // 🧪
        "example" => "\u{1f4d6}",    // 📖
        _ => "\u{25b8}",             // ▸ fallback
    }
}

/// Render the region split: a header with the summed code lines (so it always agrees
/// with the rows), then one row per region in [`REGION_ORDER`](super::REGION_ORDER) order.
/// The share clause is omitted when the total is zero.
fn format_region_breakdown(regions: &[RegionStat]) -> Vec<String> {
    let mut sorted: Vec<&RegionStat> = regions.iter().collect();
    sorted.sort_by(|a, b| {
        region_display(&a.region)
            .0
            .cmp(&region_display(&b.region).0)
            .then_with(|| a.region.cmp(&b.region))
    });

    let total_code: i64 = sorted.iter().map(|r| r.code).sum();
    let mut lines = vec![format!("{} loc", format_number(total_code))];

    // Display width, not byte length: unknown keys render verbatim.
    let name_width =
        sorted.iter().map(|r| display_width(region_display(&r.region).1)).max().unwrap_or(0);
    let code_width = sorted.iter().map(|r| format_number(r.code).len()).max().unwrap_or(0);

    for region in sorted {
        let (_, name) = region_display(&region.region);
        let share = if total_code > 0 {
            // No `From<i64>` for f64; line counts never reach 2^53, so the casts are exact.
            #[allow(clippy::cast_precision_loss, clippy::as_conversions)]
            let pct = region.code as f64 * 100.0 / total_code as f64;
            format!(" ({pct:.1}%)")
        } else {
            String::new()
        };
        // Same two-cell `EMOJI_COLS` slot as `card::render_field`.
        let padded_emoji = pad_to_display_width(region_emoji(name), 2);
        let padded_name = pad_to_display_width(name, name_width);
        lines.push(format!(
            "  {} {}  {:>code_w$}{share} \u{b7} {} file{}",
            padded_emoji,
            padded_name,
            format_number(region.code),
            format_number(region.files),
            if region.files == 1 { "" } else { "s" },
            code_w = code_width,
        ));
    }
    lines
}

/// Compose the multi-line `stack` field value: language label, optional
/// stack detail (e.g. "Edition 2021"), and optional MSRV.
pub(super) fn compose_stack_value(id: &ProjectIdentity) -> Option<String> {
    let mut parts: Vec<String> = Vec::new();
    push_non_empty(&mut parts, &id.stack_label);
    push_non_empty_opt(&mut parts, id.stack_detail.as_deref());
    if let Some(msrv) = id.msrv.as_deref().filter(|s| !s.is_empty()) {
        parts.push(format!("{msrv} (msrv)"));
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join("\n"))
    }
}

/// Compose the multi-line `project` field value: name, optional version
/// line, and project path.
pub(super) fn compose_project_value(id: &ProjectIdentity) -> Option<String> {
    let mut parts: Vec<String> = Vec::new();
    push_non_empty(&mut parts, &id.name);
    if let Some(v) = id.version.as_deref().filter(|s| !s.is_empty()) {
        parts.push(format!("v{v}"));
    }
    push_non_empty(&mut parts, &id.project_path);
    if parts.is_empty() {
        None
    } else {
        Some(parts.join("\n"))
    }
}

/// Compose the `codebase` field value: the region split plus distinct file count when
/// available, bare totals otherwise; `None` when no input is present.
pub(super) fn compose_codebase_value(id: &ProjectIdentity) -> Option<String> {
    let mut parts: Vec<String> = Vec::new();
    if id.regions.is_empty() {
        if let Some(loc) = id.loc {
            parts.push(format!("{} loc", format_number(loc)));
        }
    } else {
        parts.extend(format_region_breakdown(&id.regions));
    }
    if let Some(f) = id.file_count {
        if f > 0 {
            parts.push(format!("{} file{}", format_number(f), if f == 1 { "" } else { "s" }));
        }
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join("\n"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The Node/JavaScript case and the generic fallback deliberately diverge.
    #[test]
    fn shared_languages_agree_across_stack_and_codebase() {
        for lang in ["Rust", "Go", "Python", "Java", "Terraform", "Ansible"] {
            assert_eq!(
                stack_emoji(lang),
                language_emoji(lang),
                "stack_emoji and language_emoji must agree on `{lang}`"
            );
        }
    }

    #[test]
    fn node_renders_runtime_glyph_in_stack_and_language_glyph_in_codebase() {
        assert_eq!(stack_emoji("Node"), "\u{2b22}"); // ⬢ runtime
        assert_eq!(stack_emoji("JavaScript"), "\u{2b22}");
        assert_eq!(language_emoji("JavaScript"), "\u{1f7e8}"); // 🟨 language
    }

    #[test]
    fn fallback_glyphs_diverge_intentionally() {
        assert_eq!(stack_emoji("Brainfuck"), "\u{1f4da}");
        assert_eq!(language_emoji("Brainfuck"), "\u{1f4c4}");
    }

    #[test]
    fn region_breakdown_aligns_non_ascii_names_by_display_width() {
        let regions = vec![RegionStat::new("日本語", 1, 100), RegionStat::new("main", 1, 100)];
        let lines = format_region_breakdown(&regions);
        assert_eq!(lines.len(), 3);

        // Both rows must put "100" at the same display column.
        let col = |line: &str| -> usize {
            let idx = line.find(|c: char| c.is_ascii_digit()).expect("value digit present");
            display_width(line.get(..idx).expect("find returns a char boundary"))
        };
        assert_eq!(col(&lines[1]), col(&lines[2]));
    }

    #[test]
    fn region_breakdown_sorts_canonically_and_renders_share() {
        let regions = vec![
            RegionStat::new("test", 5, 250),
            RegionStat::new("example", 2, 50),
            RegionStat::new("main", 10, 700),
        ];
        let lines = format_region_breakdown(&regions);
        // Input arrived test, example, main; the header total sums the regions, not `loc`.
        assert_eq!(lines[0], "1,000 loc");
        assert!(lines[1].contains("production"), "got: {}", lines[1]);
        assert!(lines[1].contains("700 (70.0%)"), "got: {}", lines[1]);
        assert!(lines[1].contains("10 files"), "got: {}", lines[1]);
        assert!(lines[2].contains("test"), "got: {}", lines[2]);
        assert!(lines[2].contains("250 (25.0%)"), "got: {}", lines[2]);
        assert!(lines[3].contains("example"), "got: {}", lines[3]);
        assert!(lines[3].contains("50 (5.0%)"), "got: {}", lines[3]);
    }

    #[test]
    fn region_breakdown_omits_shares_when_no_code() {
        let regions = vec![RegionStat::new("main", 2, 0)];
        let lines = format_region_breakdown(&regions);
        assert_eq!(lines[0], "0 loc");
        assert_eq!(lines.len(), 2);
        assert!(!lines[1].contains('%'), "no share clause: {}", lines[1]);
        assert!(!lines[1].contains("NaN"), "no NaN: {}", lines[1]);
    }
}
