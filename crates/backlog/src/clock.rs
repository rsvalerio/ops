//! UTC stamp for backlog task frontmatter, with calendar math delegated to
//! `jiff`.
//!
//! A clock reading before 1970-01-01 is an error rather than the epoch:
//! a silent substitution would misdate every task file written after it.

use anyhow::Context as _;

/// UTC calendar stamp at minute resolution, pre-formatted for frontmatter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UtcStamp {
    /// `YYYY-MM-DD`
    pub date: String,
    /// `HH:MM`
    pub minutes: String,
}

impl UtcStamp {
    /// Convert Unix seconds (UTC) into a [`UtcStamp`], or `None` when the
    /// instant lies outside `jiff`'s range; it refuses rather than clamps.
    #[must_use = "converting without using the stamp discards the calendar arithmetic"]
    pub fn from_unix_secs(secs: u64) -> Option<Self> {
        let at = jiff::Timestamp::from_second(i64::try_from(secs).ok()?).ok()?;
        Some(Self {
            date: at.strftime("%Y-%m-%d").to_string(),
            minutes: at.strftime("%H:%M").to_string(),
        })
    }

    /// Stamp for the current wall-clock time.
    ///
    /// # Errors
    ///
    /// The host clock reads before 1970-01-01, or so far after it that the
    /// instant has no calendar representation.
    pub fn now() -> anyhow::Result<Self> {
        Self::at(std::time::SystemTime::now())
    }

    /// [`UtcStamp::now`] against an explicit clock reading.
    ///
    /// # Errors
    ///
    /// As [`UtcStamp::now`].
    pub fn at(reading: std::time::SystemTime) -> anyhow::Result<Self> {
        let since_epoch = reading
            .duration_since(std::time::UNIX_EPOCH)
            .context("system clock reads before 1970-01-01; refusing to date backlog tasks")?;
        let secs = since_epoch.as_secs();
        Self::from_unix_secs(secs).with_context(|| {
            format!(
                "system clock reads {secs} seconds after 1970-01-01, which is not a \
                 representable date; refusing to date backlog tasks"
            )
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stamp(secs: u64) -> UtcStamp {
        UtcStamp::from_unix_secs(secs).expect("timestamp must be representable")
    }

    /// Expected values verified against `date -u -d @…`.
    #[test]
    fn from_unix_secs_formats_known_timestamps() {
        let cases: &[(u64, &str, &str)] = &[
            (0, "1970-01-01", "00:00"),
            (3_599, "1970-01-01", "00:59"),
            (3_600, "1970-01-01", "01:00"),
            (1_000_000_000, "2001-09-09", "01:46"),
            (1_709_164_800, "2024-02-29", "00:00"),
            (1_767_225_540, "2025-12-31", "23:59"),
        ];
        for &(secs, date, minutes) in cases {
            let stamp = stamp(secs);
            assert_eq!(stamp.date, date, "date for epoch secs {secs}");
            assert_eq!(stamp.minutes, minutes, "minutes for epoch secs {secs}");
        }
    }

    #[test]
    fn day_after_leap_day_rolls_to_march() {
        assert_eq!(stamp(1_709_164_800 + 86_400).date, "2024-03-01");
    }

    /// 2100 is divisible by 100 and not by 400, so it has no February 29.
    #[test]
    fn non_leap_century_skips_feb_29() {
        // 2100-02-28 00:00:00 UTC.
        assert_eq!(stamp(4_107_456_000).date, "2100-02-28");
        assert_eq!(stamp(4_107_456_000 + 86_400).date, "2100-03-01");
    }

    #[test]
    fn year_rolls_at_december_midnight() {
        let stamp = stamp(1_767_225_540 + 60);
        assert_eq!(stamp.date, "2026-01-01");
        assert_eq!(stamp.minutes, "00:00");
    }

    #[test]
    fn unrepresentable_timestamp_is_refused() {
        assert!(UtcStamp::from_unix_secs(u64::MAX).is_none());
    }

    #[test]
    fn pre_epoch_clock_is_an_error_naming_the_clock() {
        let reading = std::time::UNIX_EPOCH
            .checked_sub(std::time::Duration::from_secs(1))
            .expect("a pre-epoch SystemTime must be constructible");
        let err = UtcStamp::at(reading).expect_err("a pre-epoch clock must not produce a stamp");
        let rendered = format!("{err:#}");
        assert!(
            rendered.contains("system clock reads before 1970-01-01"),
            "error must name the clock, got: {rendered}"
        );
    }

    #[test]
    fn now_reads_the_host_clock() {
        let stamp = UtcStamp::now().expect("the host clock must be readable");
        assert_eq!(stamp.date.len(), 10, "date shape, got: {}", stamp.date);
        assert_eq!(stamp.minutes.len(), 5, "minutes shape, got: {}", stamp.minutes);
    }
}
