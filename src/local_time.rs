//! The system's time zone, daylight saving included, through the C library.

use std::time::{SystemTime, UNIX_EPOCH};

/// A moment as the clock on the wall shows it.
pub struct WallClock {
    pub year: i32,
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
    pub utc_offset_minutes: i32,
}

/// `seconds` since 1970 broken down in the local zone, or in UTC (`local`
/// false). `None` when the C library cannot do it.
fn broken_down(seconds: i64, local: bool) -> Option<libc::tm> {
    let seconds = seconds as libc::time_t;
    // SAFETY: `tm` is plain data that the functions below fill in. Both
    // pointers are valid for the call, and no function keeps them.
    unsafe {
        let mut tm: libc::tm = std::mem::zeroed();
        #[cfg(unix)]
        let filled = if local {
            !libc::localtime_r(&seconds, &mut tm).is_null()
        } else {
            !libc::gmtime_r(&seconds, &mut tm).is_null()
        };
        #[cfg(windows)]
        let filled = if local {
            libc::localtime_s(&mut tm, &seconds) == 0
        } else {
            libc::gmtime_s(&mut tm, &seconds) == 0
        };
        filled.then_some(tm)
    }
}

/// How far the local zone is ahead of UTC at `seconds`, which it shows as `tm`.
#[cfg(unix)]
fn offset(tm: &libc::tm, _seconds: i64) -> i64 {
    tm.tm_gmtoff as i64
}

/// Windows does not say, so it is the time shown, read as UTC, less the time.
#[cfg(windows)]
fn offset(tm: &libc::tm, seconds: i64) -> i64 {
    let days = crate::sftp::days_from_civil(
        i64::from(tm.tm_year) + 1900,
        tm.tm_mon as u32 + 1,
        tm.tm_mday as u32,
    );
    let shown = days * 86_400
        + i64::from(tm.tm_hour) * 3600
        + i64::from(tm.tm_min) * 60
        + i64::from(tm.tm_sec);
    shown - seconds
}

/// `at` in local time. When the zone cannot be read it is in UTC, which is
/// still true, because the offset says so.
pub fn at(at: SystemTime) -> WallClock {
    let seconds = at
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs() as i64);
    let (tm, offset) = match broken_down(seconds, true) {
        Some(tm) => (tm, offset(&tm, seconds)),
        None => (
            // SAFETY: all zeros is a valid `tm`.
            broken_down(seconds, false).unwrap_or_else(|| unsafe { std::mem::zeroed() }),
            0,
        ),
    };
    WallClock {
        year: tm.tm_year + 1900,
        month: (tm.tm_mon + 1) as u8,
        day: tm.tm_mday as u8,
        hour: tm.tm_hour as u8,
        minute: tm.tm_min as u8,
        second: tm.tm_sec as u8,
        utc_offset_minutes: (offset / 60) as i32,
    }
}

#[cfg(unix)]
use libc::mktime;

// The `libc` crate leaves it out for Windows. The C library there has it under
// this name, with a 64-bit time.
#[cfg(windows)]
extern "C" {
    #[link_name = "_mktime64"]
    fn mktime(tm: *mut libc::tm) -> libc::time_t;
}

/// The moment a local clock showed `wall_clock`, a time written as if it were
/// UTC. `mktime` with `tm_isdst = -1` decides which offset applied on that
/// date. Falls back to UTC if the zone cannot be read.
pub fn to_utc(wall_clock: i64) -> i64 {
    let Some(mut tm) = broken_down(wall_clock, false) else {
        return wall_clock;
    };
    tm.tm_isdst = -1;
    // SAFETY: `mktime` reads and normalizes `tm` in place and does not keep it.
    match unsafe { mktime(&mut tm) } {
        -1 => wall_clock,
        instant => instant as i64,
    }
}
