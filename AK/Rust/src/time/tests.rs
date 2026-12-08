/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

use super::*;

// Accepts a nanosecond part outside of [0, 1e9), like AK's Duration::from_timespec().
fn duration(seconds: i64, nanoseconds: i64) -> Duration {
    Duration::from_seconds(seconds) + Duration::from_nanoseconds(nanoseconds)
}

#[track_caller]
fn expect_duration(value: Duration, seconds: i64, nanoseconds: u32) {
    assert_eq!(
        (value.to_floored_seconds(), value.nanoseconds_within_second()),
        (seconds, nanoseconds)
    );
}

#[test]
fn is_sane() {
    let t0 = Duration::from_seconds(0);
    let t2 = Duration::from_seconds(2);
    let t5 = Duration::from_seconds(5);
    let tn3 = Duration::from_seconds(-3);
    assert!(t0 == t0);
    assert!(t2 == t2);
    assert!(t5 == t5);
    assert!(t0 != t2);
    assert!(t2 != tn3);
    assert!(t2 != t5);
    expect_duration(t0, 0, 0);
    expect_duration(t2, 2, 0);
    expect_duration(t5, 5, 0);
    expect_duration(t2 + t5, 7, 0);
    expect_duration(tn3 + t2, -1, 0);
    expect_duration(tn3 + t5, 2, 0);
}

#[test]
fn limits() {
    expect_duration(Duration::min(), i64::MIN, 0);
    expect_duration(Duration::max(), i64::MAX, 999_999_999);
}

#[test]
fn seconds_parsing() {
    expect_duration(Duration::from_seconds(0), 0, 0);
    expect_duration(Duration::from_seconds(42), 42, 0);
    expect_duration(Duration::from_seconds(-1), -1, 0);
    expect_duration(Duration::from_seconds(-0x8000_0000), -0x8000_0000, 0);
    expect_duration(Duration::from_seconds(i64::MIN), i64::MIN, 0);
    expect_duration(Duration::from_seconds(i64::MAX), i64::MAX, 0);
}

#[test]
fn addition() {
    #[track_caller]
    fn expect_addition(s1: i64, ns1: i64, s2: i64, ns2: i64, sr: i64, nsr: u32) {
        expect_duration(duration(s1, ns1) + duration(s2, ns2), sr, nsr);
        expect_duration(duration(s2, ns2) + duration(s1, ns1), sr, nsr);
        let mut t = duration(s1, ns1);
        t += duration(s2, ns2);
        expect_duration(t, sr, nsr);
    }

    expect_addition(11, 123_456_789, 22, 900_000_000, 34, 23_456_789);

    expect_addition(0, 0, i64::MAX, 999_999_998, i64::MAX, 999_999_998);
    expect_addition(0, 1, i64::MAX, 999_999_998, i64::MAX, 999_999_999);
    expect_addition(0, 2, i64::MAX, 999_999_998, i64::MAX, 999_999_999);

    expect_addition(0x80, 40, 0x7fff_ffff_ffff_ff7f, 999_999_958, i64::MAX, 999_999_998);
    expect_addition(0x80, 41, 0x7fff_ffff_ffff_ff7f, 999_999_958, i64::MAX, 999_999_999);
    expect_addition(0x80, 42, 0x7fff_ffff_ffff_ff7f, 999_999_958, i64::MAX, 999_999_999);

    expect_addition(-2, 5, -3, 7, -5, 12);
    expect_addition(-2, 999_999_995, -3, 999_999_997, -4, 999_999_992);

    expect_addition(-0x7fff_ffff_ffff_ffff, 999_999_995, -1, 6, -0x7fff_ffff_ffff_ffff, 1);
    expect_addition(-0x7fff_ffff_ffff_ffff, 999_999_995, -2, 6, i64::MIN, 1);
    expect_addition(-0x7fff_ffff_ffff_ffff, 999_999_995, -2, 5, i64::MIN, 0);
    expect_addition(-0x7fff_ffff_ffff_ffff, 999_999_995, -2, 4, i64::MIN, 0);

    expect_addition(i64::MIN, 999_999_995, i64::MAX, 4, -1, 999_999_999);
    expect_addition(i64::MIN, 999_999_995, i64::MAX, 5, 0, 0);
    expect_addition(i64::MIN, 999_999_995, i64::MAX, 6, 0, 1);
}

#[test]
fn subtraction() {
    #[track_caller]
    fn expect_subtraction(s1: i64, ns1: i64, s2: i64, ns2: i64, sr: i64, nsr: u32) {
        expect_duration(duration(s1, ns1) - duration(s2, ns2), sr, nsr);
        let mut t = duration(s1, ns1);
        t -= duration(s2, ns2);
        expect_duration(t, sr, nsr);
    }

    expect_subtraction(5, 0, 3, 0, 2, 0);
    expect_subtraction(0, 0, 0, 0, 0, 0);
    expect_subtraction(0, 5, 0, 3, 0, 2);
    expect_subtraction(i64::MAX, 999_999_999, 8, 123, 0x7fff_ffff_ffff_fff7, 999_999_876);

    expect_subtraction(1, 0, 0, 999_999_999, 0, 1);
    expect_subtraction(i64::MAX, 0, 1, 999_999_999, 0x7fff_ffff_ffff_fffd, 1);

    expect_subtraction(3, 0, 5, 0, -2, 0);
    expect_subtraction(0, 3, 0, 5, -1, 999_999_998);
    expect_subtraction(0, 0, i64::MAX, 999_999_999, i64::MIN, 1);
    expect_subtraction(0, 0, i64::MIN, 0, i64::MAX, 999_999_999);
    expect_subtraction(-1, 999_999_999, i64::MIN, 0, i64::MAX, 999_999_999);
    expect_subtraction(-1, 999_999_998, i64::MIN, 0, i64::MAX, 999_999_998);

    expect_subtraction(123, 456, 123, 455, 0, 1);
    expect_subtraction(123, 456, 123, 456, 0, 0);
    expect_subtraction(123, 456, 123, 457, -1, 999_999_999);

    expect_subtraction(124, 456, 123, 455, 1, 1);
    expect_subtraction(124, 456, 123, 456, 1, 0);
    expect_subtraction(124, 456, 123, 457, 0, 999_999_999);

    expect_subtraction(-0x7fff_ffff_ffff_ffff, 999_999_995, 1, 999_999_994, i64::MIN, 1);
    expect_subtraction(-0x7fff_ffff_ffff_ffff, 999_999_995, 1, 999_999_995, i64::MIN, 0);
    expect_subtraction(-0x7fff_ffff_ffff_ffff, 999_999_995, 1, 999_999_996, i64::MIN, 0);
}

#[test]
fn arithmetic_saturates_at_both_ends() {
    assert_eq!(Duration::max() + Duration::from_nanoseconds(1), Duration::max());
    assert_eq!(Duration::max() + Duration::max(), Duration::max());
    assert_eq!(Duration::min() - Duration::from_nanoseconds(1), Duration::min());
    assert_eq!(Duration::min() + Duration::min(), Duration::min());
    assert_eq!(Duration::max() - Duration::min(), Duration::max());
    assert_eq!(Duration::min() - Duration::max(), Duration::min());
    assert_eq!(Duration::zero() - Duration::min(), Duration::max());
    assert_eq!(Duration::zero() - Duration::max(), duration(i64::MIN, 1));

    let mut accumulated = Duration::max();
    accumulated += Duration::from_seconds(1);
    assert_eq!(accumulated, Duration::max());
    accumulated = Duration::min();
    accumulated -= Duration::from_seconds(1);
    assert_eq!(accumulated, Duration::min());
}

#[test]
fn rounding() {
    assert_eq!(duration(2, 800_800_800).to_seconds(), 2);
    assert_eq!(duration(2, 800_800_800).to_milliseconds(), 2_800);
    assert_eq!(duration(2, 800_800_800).to_microseconds(), 2_800_800);
    assert_eq!(duration(2, 800_800_800).to_nanoseconds(), 2_800_800_800);
    assert_eq!(duration(-2, 800_800_800).to_seconds(), -1);
    assert_eq!(duration(-2, 800_800_800).to_milliseconds(), -1_199);
    assert_eq!(duration(-2, 800_800_800).to_microseconds(), -1_199_199);
    assert_eq!(duration(-2, 800_800_800).to_nanoseconds(), -1_199_199_200);

    assert_eq!(duration(0, 0).to_seconds(), 0);
    assert_eq!(duration(0, 0).to_milliseconds(), 0);
    assert_eq!(duration(0, 0).to_microseconds(), 0);
    assert_eq!(duration(0, 0).to_nanoseconds(), 0);

    assert_eq!(duration(0, 1).to_seconds(), 0);
    assert_eq!(duration(0, 1).to_milliseconds(), 0);
    assert_eq!(duration(0, 1).to_microseconds(), 0);
    assert_eq!(duration(0, 1).to_nanoseconds(), 1);
    assert_eq!(duration(0, -1).to_seconds(), 0);
    assert_eq!(duration(0, -1).to_milliseconds(), 0);
    assert_eq!(duration(0, -1).to_microseconds(), 0);
    assert_eq!(duration(0, -1).to_nanoseconds(), -1);

    assert_eq!(duration(-9223372037, 145_224_191).to_nanoseconds(), i64::MIN);
    assert_eq!(duration(-9223372037, 145_224_192).to_nanoseconds(), i64::MIN);
    assert_eq!(
        duration(-9223372037, 145_224_193).to_nanoseconds(),
        -0x7fff_ffff_ffff_ffff
    );
    assert_eq!(
        duration(9223372036, 854_775_806).to_nanoseconds(),
        0x7fff_ffff_ffff_fffe
    );
    assert_eq!(duration(9223372036, 854_775_807).to_nanoseconds(), i64::MAX);
    assert_eq!(duration(9223372036, 854_775_808).to_nanoseconds(), i64::MAX);
}

#[test]
fn truncation() {
    assert_eq!(duration(2, 0).to_seconds(), 2);
    assert_eq!(duration(-2, 0).to_seconds(), -2);
    assert_eq!(duration(2, 800_800_800).to_seconds(), 2);
    assert_eq!(duration(2, 800_800_800).to_milliseconds(), 2_800);
    assert_eq!(duration(2, 800_800_800).to_microseconds(), 2_800_800);
    assert_eq!(duration(-2, -800_800_800).to_seconds(), -2);
    assert_eq!(duration(-2, -800_800_800).to_milliseconds(), -2_800);
    assert_eq!(duration(-2, -800_800_800).to_microseconds(), -2_800_800);

    assert_eq!(Duration::min().to_seconds(), i64::MIN);
    assert_eq!(Duration::max().to_seconds(), i64::MAX);

    assert_eq!(duration(-9223372036854776, 191_000_000).to_milliseconds(), i64::MIN);
    assert_eq!(duration(-9223372036854776, 192_000_000).to_milliseconds(), i64::MIN);
    assert_eq!(
        duration(-9223372036854776, 192_000_001).to_milliseconds(),
        -0x7fff_ffff_ffff_ffff
    );
    assert_eq!(
        duration(-9223372036854776, 193_000_000).to_milliseconds(),
        -0x7fff_ffff_ffff_ffff
    );
    assert_eq!(
        duration(9223372036854775, 806_000_000).to_milliseconds(),
        0x7fff_ffff_ffff_fffe
    );
    assert_eq!(
        duration(9223372036854775, 806_999_999).to_milliseconds(),
        0x7fff_ffff_ffff_fffe
    );
    assert_eq!(duration(9223372036854775, 807_000_000).to_milliseconds(), i64::MAX);
    assert_eq!(duration(9223372036854775, 808_000_000).to_milliseconds(), i64::MAX);

    assert_eq!(duration(-9223372036855, 224_191_000).to_microseconds(), i64::MIN);
    assert_eq!(duration(-9223372036855, 224_192_000).to_microseconds(), i64::MIN);
    assert_eq!(
        duration(-9223372036855, 224_192_001).to_microseconds(),
        -0x7fff_ffff_ffff_ffff
    );
    assert_eq!(
        duration(-9223372036855, 224_193_000).to_microseconds(),
        -0x7fff_ffff_ffff_ffff
    );
    assert_eq!(
        duration(9223372036854, 775_806_000).to_microseconds(),
        0x7fff_ffff_ffff_fffe
    );
    assert_eq!(
        duration(9223372036854, 775_806_999).to_microseconds(),
        0x7fff_ffff_ffff_fffe
    );
    assert_eq!(duration(9223372036854, 775_807_000).to_microseconds(), i64::MAX);
    assert_eq!(duration(9223372036854, 775_808_000).to_microseconds(), i64::MAX);
}

#[test]
fn flooring() {
    assert_eq!(duration(2, 800_800_800).to_floored_seconds(), 2);
    assert_eq!(duration(2, 800_800_800).to_floored_milliseconds(), 2_800);
    assert_eq!(duration(-2, -800_800_800).to_floored_seconds(), -3);
    assert_eq!(duration(-2, -800_800_800).to_floored_milliseconds(), -2_801);
    assert_eq!(duration(0, -1).to_floored_seconds(), -1);
    assert_eq!(duration(0, -1).to_floored_milliseconds(), -1);

    assert_eq!(Duration::min().to_floored_seconds(), i64::MIN);
    assert_eq!(Duration::max().to_floored_seconds(), i64::MAX);
    assert_eq!(Duration::min().to_floored_milliseconds(), i64::MIN);
    assert_eq!(Duration::max().to_floored_milliseconds(), i64::MAX);
    assert_eq!(
        Duration::from_milliseconds(i64::MIN + 1).to_floored_milliseconds(),
        i64::MIN + 1
    );

    let after_epoch = UnixDateTime::from_nanoseconds_since_epoch(2_800_800_800);
    assert_eq!(after_epoch.seconds_since_epoch(), 2);
    assert_eq!(after_epoch.milliseconds_since_epoch(), 2_800);
    let before_epoch = UnixDateTime::from_nanoseconds_since_epoch(-2_800_800_800);
    assert_eq!(before_epoch.seconds_since_epoch(), -3);
    assert_eq!(before_epoch.milliseconds_since_epoch(), -2_801);
}

#[test]
fn ceiling() {
    assert_eq!(duration(2, 800_800_800).to_ceiled_milliseconds(), 2_801);
    assert_eq!(duration(2, 800_000_000).to_ceiled_milliseconds(), 2_800);
    assert_eq!(duration(-2, -800_800_800).to_ceiled_milliseconds(), -2_800);
    assert_eq!(duration(0, 1).to_ceiled_milliseconds(), 1);
    assert_eq!(duration(0, -1).to_ceiled_milliseconds(), 0);

    assert_eq!(Duration::min().to_ceiled_milliseconds(), i64::MIN);
    assert_eq!(Duration::max().to_ceiled_milliseconds(), i64::MAX);
    assert_eq!(
        Duration::from_milliseconds(i64::MIN + 1).to_ceiled_milliseconds(),
        i64::MIN + 1
    );
}

#[test]
fn is_negative() {
    let small = Duration::from_nanoseconds(10);
    let large = Duration::from_nanoseconds(15);
    let mut result = small - large;
    assert_eq!(result.to_nanoseconds(), -5);
    assert!(result.is_negative());

    result = large - small;
    assert_eq!(result.to_nanoseconds(), 5);
    assert!(!result.is_negative());

    assert!(!Duration::zero().is_negative());
    assert!(Duration::zero().is_zero());
    assert!(!Duration::from_nanoseconds(-1).is_zero());
}

#[test]
fn comparisons() {
    assert_eq!(Duration::from_nanoseconds(123), duration(0, 123));
    assert!(Duration::from_milliseconds(100) > Duration::from_milliseconds(10));
    assert_eq!(Duration::from_nanoseconds(1000), Duration::from_microseconds(1));
    assert!(Duration::from_seconds(1) > Duration::from_milliseconds(1));
    assert!(Duration::from_milliseconds(100) >= Duration::from_microseconds(100_000));
    assert!(Duration::from_milliseconds(100) >= Duration::from_microseconds(99_999));
    assert!(Duration::from_milliseconds(100) <= Duration::from_microseconds(100_000));
    assert!(Duration::from_milliseconds(100) <= Duration::from_microseconds(100_001));
    assert_ne!(Duration::from_seconds(1), Duration::from_seconds(2));
    assert!(Duration::min() < duration(i64::MIN, 1));
    assert!(Duration::from_seconds(i64::MAX) < Duration::max());
    assert_eq!(Duration::default(), Duration::zero());
}

#[test]
fn from_milliseconds() {
    expect_duration(Duration::from_milliseconds(0), 0, 0);
    expect_duration(Duration::from_milliseconds(42), 0, 42_000_000);
    expect_duration(Duration::from_milliseconds(-1), -1, 999_000_000);
    expect_duration(Duration::from_milliseconds(-1_000_000_000), -1_000_000, 0);
    expect_duration(Duration::from_milliseconds(1_000_000_000), 1_000_000, 0);
    expect_duration(Duration::from_milliseconds(i64::MAX), 9223372036854775, 807_000_000);
    expect_duration(Duration::from_milliseconds(i64::MIN), -9223372036854776, 192_000_000);
}

#[test]
fn from_microseconds_and_nanoseconds() {
    expect_duration(Duration::from_microseconds(-1), -1, 999_999_000);
    expect_duration(Duration::from_microseconds(i64::MIN), -9223372036855, 224_192_000);
    expect_duration(Duration::from_nanoseconds(-1), -1, 999_999_999);
    expect_duration(Duration::from_nanoseconds(i64::MIN), -9223372037, 145_224_192);
    expect_duration(Duration::from_nanoseconds(i64::MAX), 9223372036, 854_775_807);
}

#[test]
fn maybe_from_seconds_and_nanoseconds() {
    assert_eq!(
        Duration::maybe_from_seconds_and_nanoseconds(i64::MAX, 999_999_999),
        Some(Duration::max())
    );
    assert_eq!(
        Duration::maybe_from_seconds_and_nanoseconds(i64::MIN, 0),
        Some(Duration::min())
    );
    assert_eq!(
        Duration::maybe_from_seconds_and_nanoseconds(-2, 500_000_000),
        Some(Duration::from_milliseconds(-1_500))
    );
    assert_eq!(Duration::maybe_from_seconds_and_nanoseconds(0, 1_000_000_000), None);
    assert_eq!(Duration::maybe_from_seconds_and_nanoseconds(0, u32::MAX), None);
}

#[test]
fn from_f64_seconds() {
    let max_seconds = Duration::from_seconds(i64::MAX);
    assert_eq!(Duration::from_seconds_f64(f64::from(f32::MAX)), max_seconds);
    let smaller_float = f32::from_bits(f32::MAX.to_bits() - 1);
    assert_eq!(Duration::from_seconds_f64(f64::from(smaller_float)), max_seconds);
    let max_representable_float = f32::from_bits((i64::MAX as f32).to_bits() - 1);
    let max_representable_float_as_integer = 9223371487098961920;
    assert_eq!(
        Duration::from_seconds_f64(f64::from(max_representable_float)),
        Duration::from_seconds(max_representable_float_as_integer)
    );

    let min_seconds = Duration::from_seconds(i64::MIN);
    assert_eq!(Duration::from_seconds_f64(f64::from(f32::MIN)), min_seconds);
    assert_eq!(Duration::from_seconds_f64(f64::from(-smaller_float)), min_seconds);
    assert_eq!(
        Duration::from_seconds_f64(f64::from(-max_representable_float)),
        Duration::from_seconds(-max_representable_float_as_integer)
    );

    assert_eq!(Duration::from_seconds_f64(1.5), Duration::from_milliseconds(1500));
    assert_eq!(
        Duration::from_seconds_f64(f64::from(205321.25f32)),
        Duration::from_milliseconds(205321250)
    );
    assert_eq!(Duration::from_seconds_f64(-0.25), Duration::from_milliseconds(-250));
    assert_eq!(Duration::from_seconds_f64(-1.75), Duration::from_milliseconds(-1750));

    assert_eq!(
        Duration::from_seconds_f64(6.548117914),
        Duration::from_nanoseconds(6_548_117_914)
    );
    assert_eq!(Duration::from_seconds_f64(6.548117914).to_seconds_f64(), 6.548117914);
    assert_eq!(
        Duration::from_seconds_f64(-6.548117914),
        Duration::from_nanoseconds(-6_548_117_914)
    );
    assert_eq!(Duration::from_seconds_f64(0.9999999996), Duration::from_seconds(1));
}

#[test]
fn from_f64_seconds_edge_cases() {
    assert_eq!(
        Duration::from_seconds_f64(f64::INFINITY),
        Duration::from_seconds(i64::MAX)
    );
    assert_eq!(
        Duration::from_seconds_f64(f64::NEG_INFINITY),
        Duration::from_seconds(i64::MIN)
    );
    assert_eq!(Duration::from_seconds_f64(-0.0), Duration::zero());
    assert_eq!(Duration::from_seconds_f64(-1e-20), Duration::zero());
    assert_eq!(Duration::from_seconds_f64(-0.9999999996), Duration::from_seconds(-1));
    assert_eq!(Duration::from_seconds_f64(0.5e-9), Duration::from_nanoseconds(1));
    assert_eq!(Duration::from_seconds_f64(0.4e-9), Duration::zero());
    assert_eq!(Duration::from_seconds_f64(-0.4e-9), Duration::zero());
    assert_eq!(Duration::from_seconds_f64(-0.6e-9), Duration::from_nanoseconds(-1));
    assert_eq!(
        Duration::from_seconds_f64(i64::MIN as f64),
        Duration::from_seconds(i64::MIN)
    );

    assert_eq!(Duration::max().to_seconds_f64(), i64::MAX as f64 + 0.999999999);
    assert_eq!(Duration::min().to_seconds_f64(), i64::MIN as f64);
    assert_eq!(Duration::from_milliseconds(-1500).to_seconds_f64(), -1.5);
}

#[test]
#[should_panic(expected = "Converting float NaN seconds")]
fn from_f64_seconds_refuses_nan() {
    let _ = Duration::from_seconds_f64(f64::NAN);
}

#[test]
fn time_units() {
    assert_eq!(Duration::from_time_units(1, 1, 1), Duration::from_seconds(1));
    assert_eq!(
        Duration::from_time_units(-312, 1, 48_000),
        Duration::from_microseconds(-6_500)
    );
    assert_eq!(
        Duration::from_time_units(960, 1, 48_000),
        Duration::from_microseconds(20_000)
    );
    assert_eq!(Duration::from_time_units(8, 4, 1), Duration::from_seconds(32));
    assert_eq!(
        Duration::from_time_units(3, 3, 2_000_000_000),
        Duration::from_nanoseconds(5)
    );
    assert_eq!(
        Duration::from_time_units(4, 3, 2_000_000_000),
        Duration::from_nanoseconds(6)
    );
    assert_eq!(
        Duration::from_time_units(999_999_998, 1, 2_000_000_000),
        Duration::from_nanoseconds(499_999_999)
    );
    assert_eq!(
        Duration::from_time_units(999_999_999, 1, 2_000_000_000),
        Duration::from_nanoseconds(500_000_000)
    );
    assert_eq!(
        Duration::from_time_units(1_000_000_000, 1, 2_000_000_000),
        Duration::from_nanoseconds(500_000_000)
    );

    assert_eq!(
        Duration::from_time_units(i64::MAX, 1, 2),
        Duration::from_seconds(i64::MAX / 2) + Duration::from_milliseconds(500)
    );
    assert_eq!(
        Duration::from_time_units(i64::MAX / 2, 2, 1),
        Duration::from_seconds(i64::MAX - 1)
    );
    assert_eq!(Duration::from_time_units((i64::MAX / 2) + 1, 2, 1), Duration::max());
    assert_eq!(
        Duration::from_time_units(i64::MIN / 2, 2, 1),
        Duration::from_seconds(i64::MIN)
    );
    assert_eq!(Duration::from_time_units((i64::MIN / 2) - 1, 2, 1), Duration::min());

    assert_eq!(Duration::from_time_units(-43776, 1, 14592), Duration::from_seconds(-3));

    assert_eq!(
        Duration::from_time_units(i64::MIN, 1, 2),
        Duration::from_seconds(i64::MIN / 2)
    );
    assert_eq!(
        Duration::from_time_units(i64::MIN + 1, 1, 2),
        Duration::from_seconds(i64::MIN / 2) + Duration::from_milliseconds(500)
    );
    assert_eq!(
        Duration::from_time_units(i64::MIN, 1, 3),
        Duration::from_seconds(i64::MIN / 3) - Duration::from_nanoseconds(666_666_667)
    );

    assert_eq!(Duration::from_time_units(-1, 1, 2_000_000_000), Duration::zero());
    assert_eq!(
        Duration::from_time_units(-2, 1, 2_000_000_000),
        Duration::from_nanoseconds(-1)
    );

    assert_eq!(Duration::from_milliseconds(999).to_time_units(1, 48_000), 47_952);
    assert_eq!(Duration::from_milliseconds(-12_500).to_time_units(1, 1_000), -12_500);

    assert_eq!(Duration::from_nanoseconds(154_489_696).to_time_units(1, 48_000), 7_416);
    assert_eq!(Duration::from_nanoseconds(154_489_375).to_time_units(1, 48_000), 7_415);
    assert_eq!(
        Duration::from_nanoseconds(-154_489_696).to_time_units(1, 48_000),
        -7_416
    );
    assert_eq!(
        Duration::from_nanoseconds(-154_489_375).to_time_units(1, 48_000),
        -7_415
    );
    assert_eq!(Duration::from_nanoseconds(1_900_000_000).to_time_units(3, 2), 1);
    assert_eq!(Duration::from_nanoseconds(1_800_000_000).to_time_units(3, 1), 1);
    assert_eq!(Duration::from_seconds(3).to_time_units(4, 1), 1);
    assert_eq!(Duration::from_seconds(4).to_time_units(4, 1), 1);
    assert_eq!(Duration::from_seconds(5).to_time_units(4, 1), 1);
    assert_eq!(Duration::from_seconds(6).to_time_units(4, 1), 2);

    assert_eq!(
        Duration::from_seconds(2_147_483_649).to_time_units(1, u32::MAX),
        i64::MAX
    );
    assert_eq!(
        Duration::from_seconds(2_147_483_648).to_time_units(1, u32::MAX),
        i64::MAX - i64::from(u32::MAX / 2)
    );

    assert_eq!(
        (Duration::from_seconds(1) + Duration::from_nanoseconds(999_999_999)).to_time_units(u32::MAX, u32::MAX - 1),
        2
    );
}

#[test]
fn time_units_round_negative_values_to_the_nearest_unit() {
    assert_eq!(Duration::from_seconds(-2).to_time_units(3, 1), -1);
    assert_eq!(Duration::from_seconds(-1).to_time_units(3, 1), 0);
    assert_eq!(Duration::from_seconds(-3).to_time_units(4, 1), -1);
    assert_eq!(Duration::from_seconds(-5).to_time_units(4, 1), -1);
    assert_eq!(Duration::from_nanoseconds(-1_900_000_000).to_time_units(3, 2), -1);
    assert_eq!(Duration::from_nanoseconds(-1_800_000_000).to_time_units(3, 1), -1);
    assert_eq!(Duration::from_nanoseconds(-1).to_time_units(1, 1), 0);
    assert_eq!(Duration::from_nanoseconds(-500_000_001).to_time_units(1, 1), -1);

    // Ties go towards +inf whatever the sign.
    assert_eq!(Duration::from_seconds(6).to_time_units(4, 1), 2);
    assert_eq!(Duration::from_seconds(-6).to_time_units(4, 1), -1);
    assert_eq!(Duration::from_milliseconds(500).to_time_units(1, 1), 1);
    assert_eq!(Duration::from_milliseconds(-500).to_time_units(1, 1), 0);
    assert_eq!(Duration::from_milliseconds(-1500).to_time_units(1, 1), -1);
}

#[test]
fn time_units_saturate_at_both_ends() {
    assert_eq!(Duration::max().to_time_units(1, 2), i64::MAX);
    assert_eq!(Duration::min().to_time_units(1, 2), i64::MIN);
    assert_eq!(
        Duration::from_seconds(-2_147_483_649).to_time_units(1, u32::MAX),
        i64::MIN
    );
    assert_eq!(
        Duration::max().to_time_units(u32::MAX, 1),
        i64::MAX / i64::from(u32::MAX) + 1
    );
    assert_eq!(
        Duration::min().to_time_units(u32::MAX, 1),
        i64::MIN / i64::from(u32::MAX) - 1
    );

    assert_eq!(Duration::from_time_units(i64::MAX, 2, 1), Duration::max());
    assert_eq!(Duration::from_time_units(i64::MIN, 2, 1), Duration::min());
    assert_eq!(Duration::from_time_units(i64::MAX, u32::MAX, u32::MAX), Duration::max());
    assert_eq!(
        Duration::from_time_units(i64::MAX, 1, 1),
        Duration::from_seconds(i64::MAX)
    );
    assert_eq!(Duration::from_time_units(i64::MIN, 1, 1), Duration::min());
}

#[test]
#[should_panic(expected = "From time units with zero numerator")]
fn from_time_units_refuses_a_zero_numerator() {
    let _ = Duration::from_time_units(1, 0, 1);
}

#[test]
#[should_panic(expected = "From time units with zero denominator")]
fn from_time_units_refuses_a_zero_denominator() {
    let _ = Duration::from_time_units(1, 1, 0);
}

#[test]
#[should_panic(expected = "To time units with zero numerator")]
fn to_time_units_refuses_a_zero_numerator() {
    let _ = Duration::from_seconds(1).to_time_units(0, 1);
}

#[test]
fn scaled_by() {
    assert_eq!(Duration::zero().scaled_by(5, 7), Duration::zero());
    assert_eq!(Duration::from_seconds(7).scaled_by(0, 1), Duration::zero());
    assert_eq!(Duration::from_seconds(7).scaled_by(1, 1), Duration::from_seconds(7));
    assert_eq!(
        Duration::from_milliseconds(2_500).scaled_by(5, 5),
        Duration::from_milliseconds(2_500)
    );

    assert_eq!(Duration::from_seconds(2).scaled_by(1, 2), Duration::from_seconds(1));
    assert_eq!(Duration::from_seconds(1).scaled_by(2, 1), Duration::from_seconds(2));
    assert_eq!(
        Duration::from_milliseconds(500).scaled_by(2, 1),
        Duration::from_seconds(1)
    );
    assert_eq!(
        Duration::from_seconds(1).scaled_by(1, 2),
        Duration::from_milliseconds(500)
    );

    assert_eq!(
        Duration::from_milliseconds(2_500).scaled_by(1, 3),
        Duration::from_nanoseconds(833_333_333)
    );
    assert_eq!(
        Duration::from_milliseconds(2_500).scaled_by(2, 3),
        Duration::from_nanoseconds(1_666_666_667)
    );
    assert_eq!(
        Duration::from_seconds(3).scaled_by(7, 2),
        Duration::from_milliseconds(10_500)
    );
    assert_eq!(
        Duration::from_milliseconds(1).scaled_by(48_000, 1_000),
        Duration::from_milliseconds(48)
    );

    assert_eq!(
        Duration::from_milliseconds(-1_500).scaled_by(2, 3),
        Duration::from_seconds(-1)
    );
    assert_eq!(Duration::from_seconds(-3).scaled_by(2, 3), Duration::from_seconds(-2));
    assert_eq!(
        Duration::from_milliseconds(-500).scaled_by(3, 2),
        Duration::from_milliseconds(-750)
    );
    assert_eq!(
        Duration::from_nanoseconds(-1).scaled_by(1, 1),
        Duration::from_nanoseconds(-1)
    );

    assert_eq!(
        Duration::from_nanoseconds(1).scaled_by(1, 2),
        Duration::from_nanoseconds(1)
    );
    assert_eq!(
        Duration::from_nanoseconds(1).scaled_by(1, 3),
        Duration::from_nanoseconds(0)
    );
    assert_eq!(
        Duration::from_nanoseconds(2).scaled_by(1, 3),
        Duration::from_nanoseconds(1)
    );
    assert_eq!(
        Duration::from_nanoseconds(3).scaled_by(2, 3),
        Duration::from_nanoseconds(2)
    );
    assert_eq!(
        Duration::from_nanoseconds(-1).scaled_by(1, 2),
        Duration::from_nanoseconds(0)
    );

    assert_eq!(
        Duration::from_nanoseconds(999_999_999).scaled_by(1, 1),
        Duration::from_nanoseconds(999_999_999)
    );
    assert_eq!(
        (Duration::from_seconds(0) + Duration::from_nanoseconds(999_999_999)).scaled_by(2, 1),
        Duration::from_seconds(1) + Duration::from_nanoseconds(999_999_998)
    );

    assert_eq!(Duration::from_seconds(i64::MAX).scaled_by(2, 1), Duration::max());
    assert_eq!(Duration::from_seconds(i64::MIN).scaled_by(2, 1), Duration::min());
}

#[test]
fn scaled_by_saturates_at_both_ends() {
    assert_eq!(Duration::max().scaled_by(3, 2), Duration::max());
    assert_eq!(Duration::min().scaled_by(3, 2), Duration::min());
    assert_eq!(Duration::max().scaled_by(1, 1), Duration::max());
    assert_eq!(Duration::max().scaled_by(1, 2), duration(i64::MAX / 2, 1_000_000_000));
    assert_eq!(duration(i64::MAX / 3, 999_999_999).scaled_by(3, 1), Duration::max());
    assert_eq!(
        duration(i64::MAX / 2, 999_999_999).scaled_by(2, 1),
        duration(i64::MAX, 999_999_998)
    );
}

#[test]
#[should_panic(expected = "Scaled by with zero denominator")]
fn scaled_by_refuses_a_zero_denominator() {
    let _ = Duration::from_seconds(1).scaled_by(1, 0);
}

#[test]
fn format_duration() {
    assert_eq!(format!("{}", Duration::from_seconds(0)), "0");
    assert_eq!(format!("{}", Duration::from_seconds(i64::MAX)), "9223372036854775807");
    assert_eq!(format!("{}", Duration::from_seconds(i64::MIN)), "-9223372036854775808");

    assert_eq!(format!("{}", Duration::from_microseconds(6_500)), "0.0065");
    assert_eq!(format!("{}", Duration::from_microseconds(-6_500)), "-0.0065");
    assert_eq!(format!("{}", Duration::from_milliseconds(-1_500)), "-1.5");

    assert_eq!(format!("{}", Duration::from_nanoseconds(1)), "0.000000001");
    assert_eq!(format!("{}", Duration::from_nanoseconds(999_999_999)), "0.999999999");
    assert_eq!(format!("{}", Duration::from_nanoseconds(-999_999_999)), "-0.999999999");

    assert_eq!(format!("{:05}", Duration::from_seconds(1)), "00001");
    assert_eq!(format!("{:8}", Duration::from_milliseconds(1_250)), "    1.25");
    assert_eq!(format!("{:|>4}", Duration::from_seconds(1)), "|||1");
    assert_eq!(
        format!("{:.<20}", Duration::from_nanoseconds(1_050_250_000_001)),
        "1050.250000001......"
    );
    assert_eq!(format!("{:^5}", Duration::from_milliseconds(1_500)), " 1.5 ");
    assert_eq!(format!("{:^+6}", Duration::from_milliseconds(1_500)), " +1.5 ");

    assert_eq!(
        format!("{:.10}", Duration::from_milliseconds(100_000_500)),
        "100000.5000000000"
    );
    assert_eq!(format!("{:.0}", Duration::from_milliseconds(67_500)), "67");
    assert_eq!(format!("{:.0}", Duration::from_nanoseconds(123_456_789)), "0");
    assert_eq!(format!("{:.3}", Duration::from_nanoseconds(123_456_789)), "0.123");
    assert_eq!(format!("{:.9}", Duration::from_milliseconds(500)), "0.500000000");
    assert_eq!(
        format!("{:.21}", Duration::from_milliseconds(500)),
        "0.500000000000000000000"
    );

    assert_eq!(format!("{:#}", Duration::from_milliseconds(12_054)), "12.054s");
    assert_eq!(format!("{:^#8}", Duration::from_milliseconds(1_512)), " 1.512s ");
}

#[test]
fn format_duration_limits() {
    assert_eq!(format!("{}", Duration::max()), "9223372036854775807.999999999");
    assert_eq!(format!("{}", Duration::min()), "-9223372036854775808");
    assert_eq!(format!("{}", duration(i64::MIN, 1)), "-9223372036854775807.999999999");
    assert_eq!(format!("{:+}", Duration::zero()), "+0");
    assert_eq!(format!("{:8}", Duration::from_milliseconds(-1_250)), "   -1.25");
}

#[test]
fn monotonic_time() {
    let time = MonotonicTime::from_nanoseconds(-2_800_800_800);
    assert_eq!(time.seconds(), -3);
    assert_eq!(time.milliseconds(), -2_801);
    assert_eq!(time.nanoseconds(), -2_800_800_800);
    assert_eq!(time.nanoseconds_within_second(), 199_199_200);
    assert_eq!(time.to_seconds_f64(), -3.0 + 0.1991992);

    assert_eq!(MonotonicTime::default().nanoseconds(), 0);
    assert_eq!(
        time + Duration::from_nanoseconds(800_800_800),
        MonotonicTime::from_nanoseconds(-2_000_000_000)
    );
    assert_eq!(
        time - Duration::from_seconds(1),
        MonotonicTime::from_nanoseconds(-3_800_800_800)
    );
    assert_eq!(
        MonotonicTime::from_nanoseconds(5) - MonotonicTime::from_nanoseconds(7),
        Duration::from_nanoseconds(-2)
    );
    let mut advanced = time;
    advanced += Duration::from_seconds(3);
    assert_eq!(advanced, MonotonicTime::from_nanoseconds(199_199_200));
    assert!(time < advanced);

    let far_future = MonotonicTime::default() + Duration::max();
    assert_eq!(far_future + Duration::from_seconds(1), far_future);
    assert_eq!(far_future.nanoseconds(), i64::MAX);
    assert_eq!(
        far_future - (MonotonicTime::default() + Duration::min()),
        Duration::max()
    );
}

#[cfg(unix)]
#[test]
fn monotonic_time_reads_clock_monotonic() {
    let read_clock_monotonic = || {
        let mut now = libc::timespec { tv_sec: 0, tv_nsec: 0 };
        // SAFETY: now is a local that the call writes to.
        unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &raw mut now) };
        now.tv_sec * 1_000_000_000 + now.tv_nsec
    };
    let before = read_clock_monotonic();
    let now = MonotonicTime::now().nanoseconds();
    let after = read_clock_monotonic();
    assert!(before <= now && now <= after);
}

#[test]
fn coarse_monotonic_time_follows_monotonic_time_within_a_tick() {
    let before = MonotonicTime::now();
    let first = MonotonicTime::now_coarse();
    let second = MonotonicTime::now_coarse();
    let after = MonotonicTime::now();
    assert!(first <= second);
    assert!(second <= after);
    assert!(before - first <= Duration::from_milliseconds(100));
}

#[test]
fn unix_date_time() {
    assert_eq!(UnixDateTime::default(), UnixDateTime::epoch());
    assert_eq!(UnixDateTime::earliest().offset_to_epoch(), Duration::min());
    assert_eq!(UnixDateTime::latest().offset_to_epoch(), Duration::max());
    assert_eq!(
        UnixDateTime::from_seconds_since_epoch(-2).offset_to_epoch(),
        Duration::from_seconds(-2)
    );
    assert_eq!(
        UnixDateTime::from_milliseconds_since_epoch(-1).milliseconds_since_epoch(),
        -1
    );
    assert_eq!(
        UnixDateTime::from_milliseconds_since_epoch(-1).seconds_since_epoch(),
        -1
    );
    assert_eq!(UnixDateTime::latest().nanoseconds_since_epoch(), i64::MAX);
    assert_eq!(UnixDateTime::earliest().nanoseconds_since_epoch(), i64::MIN);
    assert_eq!(UnixDateTime::from_milliseconds_since_epoch(1500).to_seconds_f64(), 1.5);

    let time = UnixDateTime::from_seconds_since_epoch(10);
    assert_eq!(
        time + Duration::from_milliseconds(5),
        UnixDateTime::from_milliseconds_since_epoch(10_005)
    );
    assert_eq!(
        time - Duration::from_seconds(12),
        UnixDateTime::from_seconds_since_epoch(-2)
    );
    assert_eq!(
        time - UnixDateTime::from_milliseconds_since_epoch(12_000),
        Duration::from_seconds(-2)
    );
    let mut moved = time;
    moved += Duration::from_seconds(5);
    moved -= Duration::from_seconds(1);
    assert_eq!(moved, UnixDateTime::from_seconds_since_epoch(14));

    assert_eq!(
        UnixDateTime::latest() + Duration::from_seconds(1),
        UnixDateTime::latest()
    );
    assert_eq!(
        UnixDateTime::earliest() - Duration::from_seconds(1),
        UnixDateTime::earliest()
    );
    assert_eq!(UnixDateTime::latest() - UnixDateTime::earliest(), Duration::max());
    assert!(UnixDateTime::earliest() < UnixDateTime::from_seconds_since_epoch(i64::MIN + 1));
}

#[test]
fn unix_date_time_now_reads_the_system_clock() {
    let since_epoch = |time: std::time::SystemTime| {
        time.duration_since(std::time::UNIX_EPOCH)
            .map(|offset| i64::try_from(offset.as_nanos()).unwrap())
            .unwrap()
    };
    let before = since_epoch(std::time::SystemTime::now());
    let now = UnixDateTime::now().nanoseconds_since_epoch();
    let after = since_epoch(std::time::SystemTime::now());
    assert!(before <= now && now <= after);
}

#[test]
fn std_duration() {
    assert_eq!(
        Duration::from_nanoseconds(1_500_000_001).to_std_duration(),
        std::time::Duration::new(1, 500_000_001)
    );
    assert_eq!(Duration::zero().to_std_duration(), std::time::Duration::ZERO);
    assert_eq!(
        Duration::from_nanoseconds(-1).to_std_duration(),
        std::time::Duration::ZERO
    );
    assert_eq!(Duration::min().to_std_duration(), std::time::Duration::ZERO);
    assert_eq!(
        Duration::max().to_std_duration(),
        std::time::Duration::from_nanos(i64::MAX as u64)
    );
}
