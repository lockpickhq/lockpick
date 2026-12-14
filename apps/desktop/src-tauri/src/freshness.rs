// SPDX-License-Identifier: AGPL-3.0-only
//! "This version is old" (X9), with no network at all: the build carries
//! its own date (build.rs, `SOURCE_DATE_EPOCH` in a release) and the app
//! compares it with this computer's clock. Past [`STALE_AFTER_DAYS`] the
//! page suggests updating, or turning updates on; nothing is requested.

use serde::Serialize;
use std::time::{SystemTime, UNIX_EPOCH};

/// How old a build may be before the page suggests a newer one.
pub const STALE_AFTER_DAYS: u64 = 60;

const DAY: u64 = 24 * 60 * 60;

/// This build's date, in seconds since 1970 (0 if build.rs left none).
pub fn built_at() -> u64 {
    env!("LOCKPICK_BUILT_AT").parse().unwrap_or(0)
}

/// Whole days from the build to `now`; 0 while the clock is behind it.
pub fn age_days(built: u64, now: u64) -> u64 {
    now.saturating_sub(built) / DAY
}

/// True once the build is [`STALE_AFTER_DAYS`] old or more. A build with no
/// date is never stale: no reminder beats a wrong one.
pub fn stale(built: u64, now: u64) -> bool {
    built > 0 && age_days(built, now) >= STALE_AFTER_DAYS
}

/// `YYYY-MM-DD` (UTC) of a time in seconds since 1970.
pub fn date(secs: u64) -> String {
    // Days to a civil date (H. Hinnant, "chrono-Compatible Low-Level Date
    // Algorithms"), for days on or after 1970-01-01.
    let z = secs / DAY + 719_468;
    let (era, doe) = (z / 146_097, z % 146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + u64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

/// What `app_info` tells the page about this build's age.
#[derive(Debug, Serialize)]
pub struct Freshness {
    /// The build's date, `YYYY-MM-DD`.
    pub built: String,
    /// [`STALE_AFTER_DAYS`] or more since the build.
    pub stale: bool,
}

pub fn now() -> Freshness {
    let built = built_at();
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    Freshness {
        built: date(built),
        stale: stale(built, now),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates() {
        assert_eq!(date(0), "1970-01-01");
        assert_eq!(date(DAY - 1), "1970-01-01");
        assert_eq!(date(951_782_400), "2000-02-29");
        assert_eq!(date(951_868_800), "2000-03-01");
        assert_eq!(date(1_767_225_599), "2025-12-31");
        assert_eq!(date(1_767_225_600), "2026-01-01");
        assert_eq!(date(1_798_761_600), "2027-01-01");
        assert_eq!(date(4_107_542_400), "2100-03-01");
    }

    #[test]
    fn stale_after_sixty_days() {
        let built = 1_767_225_600;
        assert!(!stale(built, built));
        assert!(!stale(built, built + 60 * DAY - 1));
        assert!(stale(built, built + 60 * DAY));
        assert!(stale(built, built + 400 * DAY));
        assert_eq!(age_days(built, built + 60 * DAY), 60);
    }

    #[test]
    fn a_clock_behind_or_no_date_is_never_stale() {
        let built = 1_767_225_600;
        assert!(!stale(built, 0));
        assert!(!stale(built, built - 90 * DAY));
        assert_eq!(age_days(built, built - DAY), 0);
        assert!(!stale(0, built));
    }

    #[test]
    fn this_build_has_a_date() {
        // 2026-01-01: no build of this code is older.
        assert!(built_at() >= 1_767_225_600, "{}", built_at());
        let f = now();
        assert_eq!(f.built, date(built_at()));
    }
}
