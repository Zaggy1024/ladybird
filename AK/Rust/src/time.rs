/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

use std::fmt;
use std::ops::{Add, AddAssign, Sub, SubAssign};

const NANOSECONDS_PER_SECOND: i128 = 1_000_000_000;
const NANOSECONDS_PER_MILLISECOND: i128 = 1_000_000;
const NANOSECONDS_PER_MICROSECOND: i128 = 1_000;

const fn saturate_to_i64(value: i128) -> i64 {
    if value < i64::MIN as i128 {
        i64::MIN
    } else if value > i64::MAX as i128 {
        i64::MAX
    } else {
        value as i64
    }
}

// Minimum: -(2**63) seconds, 0 nanoseconds
// Maximum: 2**63-1 seconds, 999'999'999 nanoseconds
// If any operation would over- or underflow, the closest legal value is returned instead.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Duration {
    nanoseconds: i128,
}

impl Duration {
    const MIN_NANOSECONDS: i128 = i64::MIN as i128 * NANOSECONDS_PER_SECOND;
    const MAX_NANOSECONDS: i128 = i64::MAX as i128 * NANOSECONDS_PER_SECOND + NANOSECONDS_PER_SECOND - 1;

    const fn from_saturated_nanoseconds(nanoseconds: i128) -> Self {
        if nanoseconds < Self::MIN_NANOSECONDS {
            Self::min()
        } else if nanoseconds > Self::MAX_NANOSECONDS {
            Self::max()
        } else {
            Self { nanoseconds }
        }
    }

    pub(crate) const fn from_floored_seconds_and_nanoseconds(seconds: i64, nanoseconds: u32) -> Self {
        Self {
            nanoseconds: seconds as i128 * NANOSECONDS_PER_SECOND + nanoseconds as i128,
        }
    }

    pub(crate) const fn nanoseconds_within_second(self) -> u32 {
        self.nanoseconds.rem_euclid(NANOSECONDS_PER_SECOND) as u32
    }

    pub const fn zero() -> Self {
        Self { nanoseconds: 0 }
    }

    pub const fn min() -> Self {
        Self {
            nanoseconds: Self::MIN_NANOSECONDS,
        }
    }

    pub const fn max() -> Self {
        Self {
            nanoseconds: Self::MAX_NANOSECONDS,
        }
    }

    pub const fn from_seconds(seconds: i64) -> Self {
        Self::from_floored_seconds_and_nanoseconds(seconds, 0)
    }

    pub const fn from_milliseconds(milliseconds: i64) -> Self {
        Self {
            nanoseconds: milliseconds as i128 * NANOSECONDS_PER_MILLISECOND,
        }
    }

    pub const fn from_microseconds(microseconds: i64) -> Self {
        Self {
            nanoseconds: microseconds as i128 * NANOSECONDS_PER_MICROSECOND,
        }
    }

    pub const fn from_nanoseconds(nanoseconds: i64) -> Self {
        Self {
            nanoseconds: nanoseconds as i128,
        }
    }

    pub fn from_seconds_f64(seconds: f64) -> Self {
        assert!(!seconds.is_nan(), "Converting float NaN seconds");
        if seconds >= i64::MAX as f64 {
            return Self::from_seconds(i64::MAX);
        }
        if seconds <= i64::MIN as f64 {
            return Self::from_seconds(i64::MIN);
        }
        let mut integer_seconds = seconds as i64;
        if integer_seconds as f64 > seconds {
            integer_seconds -= 1;
        }

        let fractional_nanoseconds = (seconds - integer_seconds as f64) * 1_000_000_000.0;
        let mut integer_nanoseconds = fractional_nanoseconds as u32;
        if fractional_nanoseconds - f64::from(integer_nanoseconds) >= 0.5 {
            integer_nanoseconds += 1;
        }
        if integer_nanoseconds == 1_000_000_000 {
            integer_seconds += 1;
            integer_nanoseconds = 0;
        }
        Self::from_floored_seconds_and_nanoseconds(integer_seconds, integer_nanoseconds)
    }

    // Refuses a nanosecond part of a second or more.
    pub const fn maybe_from_seconds_and_nanoseconds(seconds: i64, nanoseconds: u32) -> Option<Self> {
        if nanoseconds >= 1_000_000_000 {
            return None;
        }
        Some(Self::from_floored_seconds_and_nanoseconds(seconds, nanoseconds))
    }

    pub fn from_time_units(units: i64, numerator: u32, denominator: u32) -> Self {
        assert_ne!(numerator, 0, "From time units with zero numerator");
        assert_ne!(denominator, 0, "From time units with zero denominator");

        let Some(units_product) = units.checked_mul(i64::from(numerator)) else {
            return if units >= 0 { Self::max() } else { Self::min() };
        };
        let denominator = i128::from(denominator);
        let nanoseconds =
            (i128::from(units_product) * NANOSECONDS_PER_SECOND + denominator / 2).div_euclid(denominator);
        Self::from_saturated_nanoseconds(nanoseconds)
    }

    #[must_use]
    pub fn scaled_by(self, numerator: u32, denominator: u32) -> Self {
        assert_ne!(denominator, 0, "Scaled by with zero denominator");

        if numerator == 0 {
            return Self::zero();
        }
        if numerator == denominator {
            return self;
        }

        if self.to_floored_seconds().checked_mul(i64::from(numerator)).is_none() {
            return if self.is_negative() { Self::min() } else { Self::max() };
        }
        let denominator = i128::from(denominator);
        let nanoseconds = (self.nanoseconds * i128::from(numerator) + denominator / 2).div_euclid(denominator);
        Self::from_saturated_nanoseconds(nanoseconds)
    }

    // Rounds to the nearest unit, with ties towards +inf.
    pub fn to_time_units(self, numerator: u32, denominator: u32) -> i64 {
        assert_ne!(numerator, 0, "To time units with zero numerator");
        assert_ne!(denominator, 0, "To time units with zero denominator");

        let nanoseconds_per_unit = i128::from(numerator) * NANOSECONDS_PER_SECOND;
        let half_unit = nanoseconds_per_unit / 2;
        let units = (self.nanoseconds * i128::from(denominator) + half_unit).div_euclid(nanoseconds_per_unit);
        saturate_to_i64(units)
    }

    // Truncates towards zero (2.8s to 2s, -2.8s to -2s).
    pub const fn to_seconds(self) -> i64 {
        saturate_to_i64(self.nanoseconds / NANOSECONDS_PER_SECOND)
    }

    pub const fn to_milliseconds(self) -> i64 {
        saturate_to_i64(self.nanoseconds / NANOSECONDS_PER_MILLISECOND)
    }

    pub const fn to_microseconds(self) -> i64 {
        saturate_to_i64(self.nanoseconds / NANOSECONDS_PER_MICROSECOND)
    }

    pub const fn to_nanoseconds(self) -> i64 {
        saturate_to_i64(self.nanoseconds)
    }

    // Rounds towards -inf (2.8s to 2s, -2.3s to -3s).
    pub const fn to_floored_seconds(self) -> i64 {
        saturate_to_i64(self.nanoseconds.div_euclid(NANOSECONDS_PER_SECOND))
    }

    pub const fn to_floored_milliseconds(self) -> i64 {
        saturate_to_i64(self.nanoseconds.div_euclid(NANOSECONDS_PER_MILLISECOND))
    }

    // Rounds towards +inf (2.3s to 3s, -2.8s to -2s).
    pub const fn to_ceiled_milliseconds(self) -> i64 {
        let mut milliseconds = self.nanoseconds.div_euclid(NANOSECONDS_PER_MILLISECOND);
        if self.nanoseconds.rem_euclid(NANOSECONDS_PER_MILLISECOND) != 0 {
            milliseconds += 1;
        }
        saturate_to_i64(milliseconds)
    }

    pub fn to_seconds_f64(self) -> f64 {
        self.to_floored_seconds() as f64 + (f64::from(self.nanoseconds_within_second()) / 1_000_000_000.0)
    }

    // A negative duration becomes zero.
    pub fn to_std_duration(self) -> std::time::Duration {
        std::time::Duration::from_nanos(u64::try_from(self.to_nanoseconds()).unwrap_or(0))
    }

    pub const fn is_zero(self) -> bool {
        self.nanoseconds == 0
    }

    pub const fn is_negative(self) -> bool {
        self.nanoseconds < 0
    }
}

impl Add for Duration {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self::from_saturated_nanoseconds(self.nanoseconds + other.nanoseconds)
    }
}

impl AddAssign for Duration {
    fn add_assign(&mut self, other: Self) {
        *self = *self + other;
    }
}

impl Sub for Duration {
    type Output = Self;

    fn sub(self, other: Self) -> Self {
        Self::from_saturated_nanoseconds(self.nanoseconds - other.nanoseconds)
    }
}

impl SubAssign for Duration {
    fn sub_assign(&mut self, other: Self) {
        *self = *self - other;
    }
}

impl fmt::Display for Duration {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        const NANOSECONDS_LENGTH: usize = 9;

        let align = formatter.align().unwrap_or(fmt::Alignment::Right);
        let sign_is_always_shown = formatter.sign_plus();
        let align_width = formatter.width().unwrap_or(0);
        let fill = formatter.fill();

        let is_negative = self.is_negative();
        let mut seconds = self.to_floored_seconds().unsigned_abs();
        let mut nanoseconds = self.nanoseconds_within_second();
        if is_negative && nanoseconds > 0 {
            seconds -= 1;
            nanoseconds = 1_000_000_000 - nanoseconds;
        }

        let mut integer_width = 1;
        let mut remaining_seconds = seconds / 10;
        while remaining_seconds != 0 {
            remaining_seconds /= 10;
            integer_width += 1;
        }
        if sign_is_always_shown {
            integer_width += 1;
        }

        let mut precision = 0;
        let mut nanoseconds_to_precision = u64::from(nanoseconds);
        if let Some(requested_precision) = formatter.precision() {
            precision = requested_precision.min(NANOSECONDS_LENGTH);
            for _ in precision..NANOSECONDS_LENGTH {
                nanoseconds_to_precision /= 10;
            }
        } else if nanoseconds_to_precision != 0 {
            let mut trailing_zeroes = 0;
            while nanoseconds_to_precision % 10 == 0 {
                nanoseconds_to_precision /= 10;
                trailing_zeroes += 1;
            }
            precision = NANOSECONDS_LENGTH - trailing_zeroes;
        }

        let mut non_integer_width = 0;
        if precision != 0 {
            non_integer_width = precision + 1;
        }
        if formatter.alternate() {
            non_integer_width += 1;
        }

        let total_width = integer_width + non_integer_width;

        let integer_align_width = match align {
            fmt::Alignment::Right => align_width.saturating_sub(non_integer_width),
            fmt::Alignment::Center => integer_width + align_width.saturating_sub(total_width) / 2,
            fmt::Alignment::Left => 0,
        };
        write_right_aligned_seconds(
            formatter,
            seconds,
            integer_align_width,
            fill,
            sign_is_always_shown,
            is_negative,
        )?;

        if nanoseconds_to_precision != 0 {
            write!(formatter, ".{nanoseconds_to_precision:0precision$}")?;
            if let Some(requested_precision) = formatter.precision()
                && requested_precision > NANOSECONDS_LENGTH
            {
                write_repeated(formatter, '0', requested_precision - NANOSECONDS_LENGTH)?;
            }
        }

        if formatter.alternate() {
            formatter.write_str("s")?;
        }

        if align_width > 0 && align != fmt::Alignment::Right {
            let padding_width = align_width.saturating_sub(integer_width.max(integer_align_width) + non_integer_width);
            write_repeated(formatter, fill, padding_width)?;
        }

        Ok(())
    }
}

fn write_repeated(formatter: &mut fmt::Formatter<'_>, character: char, count: usize) -> fmt::Result {
    for _ in 0..count {
        fmt::Write::write_char(formatter, character)?;
    }
    Ok(())
}

// The decimal case of AK's FormatBuilder::put_u64() with right alignment.
fn write_right_aligned_seconds(
    formatter: &mut fmt::Formatter<'_>,
    seconds: u64,
    minimum_width: usize,
    fill: char,
    sign_is_always_shown: bool,
    is_negative: bool,
) -> fmt::Result {
    let zero_pad = formatter.sign_aware_zero_pad();
    let digits = seconds.to_string();

    let mut used_by_prefix = 0;
    if !zero_pad && (is_negative || sign_is_always_shown) {
        used_by_prefix = 1;
    }
    let used_by_field = used_by_prefix + digits.len();
    let used_by_padding = used_by_field.max(minimum_width) - used_by_field;

    let prefix = if is_negative {
        "-"
    } else if sign_is_always_shown {
        "+"
    } else {
        ""
    };

    if zero_pad {
        formatter.write_str(prefix)?;
        write_repeated(formatter, '0', used_by_padding)?;
    } else {
        write_repeated(formatter, fill, used_by_padding)?;
        formatter.write_str(prefix)?;
    }
    formatter.write_str(&digits)
}

// Monotonic time represents time returned from the CLOCK_MONOTONIC clock, which has an arbitrary fixed reference point.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MonotonicTime {
    offset: Duration,
}

impl MonotonicTime {
    pub fn now() -> Self {
        Self {
            offset: clock::monotonic(),
        }
    }

    pub fn now_coarse() -> Self {
        Self {
            offset: clock::monotonic_coarse(),
        }
    }

    pub const fn from_nanoseconds(nanoseconds: i64) -> Self {
        Self {
            offset: Duration::from_nanoseconds(nanoseconds),
        }
    }

    // Never returns a point in the future, since fractions are rounded towards -inf.
    pub const fn seconds(self) -> i64 {
        self.offset.to_floored_seconds()
    }

    pub const fn milliseconds(self) -> i64 {
        self.offset.to_floored_milliseconds()
    }

    pub const fn nanoseconds(self) -> i64 {
        self.offset.to_nanoseconds()
    }

    pub const fn nanoseconds_within_second(self) -> i64 {
        self.offset.nanoseconds_within_second() as i64
    }

    pub fn to_seconds_f64(self) -> f64 {
        self.offset.to_seconds_f64()
    }
}

impl Add<Duration> for MonotonicTime {
    type Output = Self;

    fn add(self, duration: Duration) -> Self {
        Self {
            offset: self.offset + duration,
        }
    }
}

impl AddAssign<Duration> for MonotonicTime {
    fn add_assign(&mut self, duration: Duration) {
        self.offset += duration;
    }
}

impl Sub<Duration> for MonotonicTime {
    type Output = Self;

    fn sub(self, duration: Duration) -> Self {
        Self {
            offset: self.offset - duration,
        }
    }
}

impl Sub for MonotonicTime {
    type Output = Duration;

    fn sub(self, other: Self) -> Duration {
        self.offset - other.offset
    }
}

// Naive UNIX time, representing an offset from 1970-01-01 00:00:00Z, without accounting for UTC leap seconds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct UnixDateTime {
    offset: Duration,
}

impl UnixDateTime {
    pub fn now() -> Self {
        Self {
            offset: clock::realtime(),
        }
    }

    pub const fn epoch() -> Self {
        Self {
            offset: Duration::zero(),
        }
    }

    // Earliest and latest representable UNIX timestamps.
    pub const fn earliest() -> Self {
        Self {
            offset: Duration::min(),
        }
    }

    pub const fn latest() -> Self {
        Self {
            offset: Duration::max(),
        }
    }

    pub const fn from_seconds_since_epoch(seconds: i64) -> Self {
        Self {
            offset: Duration::from_seconds(seconds),
        }
    }

    pub const fn from_milliseconds_since_epoch(milliseconds: i64) -> Self {
        Self {
            offset: Duration::from_milliseconds(milliseconds),
        }
    }

    pub const fn from_nanoseconds_since_epoch(nanoseconds: i64) -> Self {
        Self {
            offset: Duration::from_nanoseconds(nanoseconds),
        }
    }

    pub const fn offset_to_epoch(self) -> Duration {
        self.offset
    }

    // Never returns a point after this UnixDateTime, since fractions are rounded towards -inf.
    pub const fn seconds_since_epoch(self) -> i64 {
        self.offset.to_floored_seconds()
    }

    pub const fn milliseconds_since_epoch(self) -> i64 {
        self.offset.to_floored_milliseconds()
    }

    pub const fn nanoseconds_since_epoch(self) -> i64 {
        self.offset.to_nanoseconds()
    }

    pub fn to_seconds_f64(self) -> f64 {
        self.offset.to_seconds_f64()
    }
}

impl Add<Duration> for UnixDateTime {
    type Output = Self;

    fn add(self, duration: Duration) -> Self {
        Self {
            offset: self.offset + duration,
        }
    }
}

impl AddAssign<Duration> for UnixDateTime {
    fn add_assign(&mut self, duration: Duration) {
        self.offset += duration;
    }
}

impl Sub<Duration> for UnixDateTime {
    type Output = Self;

    fn sub(self, duration: Duration) -> Self {
        Self {
            offset: self.offset - duration,
        }
    }
}

impl SubAssign<Duration> for UnixDateTime {
    fn sub_assign(&mut self, duration: Duration) {
        self.offset -= duration;
    }
}

impl Sub for UnixDateTime {
    type Output = Duration;

    fn sub(self, other: Self) -> Duration {
        self.offset - other.offset
    }
}

#[cfg(unix)]
mod clock {
    use super::{Duration, NANOSECONDS_PER_SECOND};

    fn read(clock: libc::clockid_t) -> Duration {
        let mut now = libc::timespec { tv_sec: 0, tv_nsec: 0 };
        // SAFETY: now is a local that the call writes to.
        unsafe { libc::clock_gettime(clock, &raw mut now) };
        Duration::from_saturated_nanoseconds(i128::from(now.tv_sec) * NANOSECONDS_PER_SECOND + i128::from(now.tv_nsec))
    }

    pub(super) fn monotonic() -> Duration {
        read(libc::CLOCK_MONOTONIC)
    }

    #[cfg(any(target_os = "linux", target_os = "android", target_os = "freebsd"))]
    pub(super) fn monotonic_coarse() -> Duration {
        read(libc::CLOCK_MONOTONIC_COARSE)
    }

    #[cfg(not(any(target_os = "linux", target_os = "android", target_os = "freebsd")))]
    pub(super) fn monotonic_coarse() -> Duration {
        monotonic()
    }

    pub(super) fn realtime() -> Duration {
        read(libc::CLOCK_REALTIME)
    }
}

#[cfg(windows)]
mod clock {
    use super::Duration;
    use std::sync::LazyLock;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn QueryPerformanceCounter(count: *mut i64) -> i32;
        fn QueryPerformanceFrequency(frequency: *mut i64) -> i32;
    }

    pub(super) fn monotonic() -> Duration {
        static TICKS_PER_NANOSECOND: LazyLock<f64> = LazyLock::new(|| {
            let mut ticks_per_second = 0;
            // SAFETY: ticks_per_second is a local that the call writes to.
            unsafe { QueryPerformanceFrequency(&raw mut ticks_per_second) };
            assert_ne!(ticks_per_second, 0);
            ticks_per_second as f64 / 1_000_000_000.0
        });
        let mut now = 0;
        // SAFETY: now is a local that the call writes to.
        unsafe { QueryPerformanceCounter(&raw mut now) };
        Duration::from_nanoseconds((now as f64 / *TICKS_PER_NANOSECOND) as i64)
    }

    pub(super) fn monotonic_coarse() -> Duration {
        monotonic()
    }

    pub(super) fn realtime() -> Duration {
        let nanoseconds_since_epoch = match SystemTime::now().duration_since(UNIX_EPOCH) {
            Ok(since_epoch) => i128::try_from(since_epoch.as_nanos()).unwrap_or(i128::MAX),
            Err(error) => -i128::try_from(error.duration().as_nanos()).unwrap_or(i128::MAX),
        };
        Duration::from_saturated_nanoseconds(nanoseconds_since_epoch)
    }
}

#[cfg(test)]
mod tests;
