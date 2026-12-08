/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

use ak::time::UnixDateTime;

const SECONDS_PER_DAY: i64 = 86_400;

/// The time of a date of the proleptic Gregorian calendar, in UTC. The month and day count from 1.
pub fn unix_date_time_from_parts(year: i64, month: u32, day: u32, hour: u32, minute: u32, second: u32) -> UnixDateTime {
    let seconds = days_from_civil(year, month, day) * SECONDS_PER_DAY + i64::from(hour * 3600 + minute * 60 + second);
    UnixDateTime::from_seconds_since_epoch(seconds)
}

pub const fn is_leap_year(year: i64) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

/// The number of days of a month, which counts from 1.
pub const fn days_in_month(year: i64, month: u32) -> u32 {
    match month {
        2 if is_leap_year(year) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// The number of days from the Unix epoch to a date of the proleptic Gregorian calendar. The month and day count
/// from 1.
pub(crate) fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    // NB: Years are counted from March, so that the leap day is the last day of a year.
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let year_of_era = year.rem_euclid(400);
    let month_from_march = i64::from((month + 9) % 12);
    let day_of_year = (153 * month_from_march + 2) / 5 + i64::from(day) - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_to_times() {
        let seconds = |year, month, day, hour, minute, second| {
            unix_date_time_from_parts(year, month, day, hour, minute, second).seconds_since_epoch()
        };
        assert_eq!(seconds(1970, 1, 1, 0, 0, 0), 0);
        assert_eq!(seconds(1969, 12, 31, 23, 59, 59), -1);
        assert_eq!(seconds(2000, 2, 29, 12, 0, 0), 951_825_600);
        assert_eq!(seconds(2026, 12, 3, 1, 2, 3), 1_796_259_723);
        assert_eq!(seconds(1601, 1, 1, 0, 0, 0), -11_644_473_600);
        assert_eq!(days_in_month(1900, 2), 28);
        assert_eq!(days_in_month(2000, 2), 29);
        assert_eq!(days_in_month(2024, 2), 29);
        assert_eq!(days_in_month(2023, 11), 30);
    }
}
