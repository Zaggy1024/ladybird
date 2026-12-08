/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

use ak::time::Duration;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

pub use libcore_rust::event_loop_handle::EventLoopHandle;
pub use libcore_rust::test_support::ManuallyPumpedEventLoop;
pub use libmedia_rust::test_support::*;

// The helpers that load test media into a stream, create its demuxer and decode it.
pub mod streams;
#[cfg(not(cpp_media_libraries))]
pub mod video_frame_pool_stand_in;
pub mod withholding_video_decoder;

// The directory that holds the test media.
pub fn test_media_directory() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../Tests/LibMedia")
}

// The path of a test media file named relative to the test media directory.
pub fn test_media_path(path: &str) -> PathBuf {
    test_media_directory().join(path.strip_prefix("./").unwrap_or(path))
}

pub fn read_test_file(path: &str) -> Vec<u8> {
    let path = test_media_path(path);
    std::fs::read(&path).unwrap_or_else(|error| panic!("Reading {}: {error}", path.display()))
}

pub fn hexadecimal(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

// Lets a test see that something it handed over was dropped.
pub struct SetsFlagWhenDropped(pub Arc<AtomicBool>);

impl Drop for SetsFlagWhenDropped {
    fn drop(&mut self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ExpectedScenePeak {
    pub milliseconds: i64,
    pub luminance: Option<f64>,
}

// The frames of these files were given scene peaks in decoding order, so a peak that does not follow its frame through
// reordering lands on a frame expecting another.
pub const HEVC_HDR10_PLUS_IN_SEI_SCENE_PEAKS: [ExpectedScenePeak; 6] = [
    ExpectedScenePeak {
        milliseconds: 0,
        luminance: Some(100.0),
    },
    ExpectedScenePeak {
        milliseconds: 33,
        luminance: Some(400.0),
    },
    ExpectedScenePeak {
        milliseconds: 67,
        luminance: Some(500.0),
    },
    ExpectedScenePeak {
        milliseconds: 100,
        luminance: Some(300.0),
    },
    ExpectedScenePeak {
        milliseconds: 133,
        luminance: Some(600.0),
    },
    ExpectedScenePeak {
        milliseconds: 167,
        luminance: Some(200.0),
    },
];
// Each frame's RPU takes another path through the syntax: a polynomial mapping, floating point coefficients, a reused
// mapping with compressed display management, nonlinear quantization, no display management at all, and MMR.
pub const HEVC_DOLBY_VISION_RPUS_SCENE_PEAKS: [ExpectedScenePeak; 6] = [
    ExpectedScenePeak {
        milliseconds: 0,
        luminance: Some(100.1),
    },
    ExpectedScenePeak {
        milliseconds: 33,
        luminance: Some(300.33),
    },
    ExpectedScenePeak {
        milliseconds: 67,
        luminance: Some(599.56),
    },
    ExpectedScenePeak {
        milliseconds: 100,
        luminance: Some(500.44),
    },
    ExpectedScenePeak {
        milliseconds: 133,
        luminance: None,
    },
    ExpectedScenePeak {
        milliseconds: 167,
        luminance: Some(399.72),
    },
];

// Each expected frame has to be checked exactly once, whatever order the frames come in.
pub struct ScenePeakChecker<'a> {
    expected_scene_peaks: &'a [ExpectedScenePeak],
    checked: Vec<bool>,
}

impl<'a> ScenePeakChecker<'a> {
    pub fn new(expected_scene_peaks: &'a [ExpectedScenePeak]) -> Self {
        Self {
            expected_scene_peaks,
            checked: vec![false; expected_scene_peaks.len()],
        }
    }

    pub fn check(&mut self, timestamp: Duration, maximum_scene_luminance: Option<f32>) {
        let mut expected_index = None;
        for (index, expected) in self.expected_scene_peaks.iter().enumerate() {
            if expected.milliseconds == timestamp.to_milliseconds() {
                expected_index = Some(index);
            }
        }
        assert!(expected_index.is_some());
        let expected_index = expected_index.unwrap();
        assert!(!self.checked[expected_index]);
        self.checked[expected_index] = true;

        let expected = &self.expected_scene_peaks[expected_index];
        assert_eq!(maximum_scene_luminance.is_some(), expected.luminance.is_some());
        let (Some(maximum_scene_luminance), Some(expected_luminance)) = (maximum_scene_luminance, expected.luminance)
        else {
            return;
        };
        assert!(maximum_scene_luminance.is_finite());
        assert!((f64::from(maximum_scene_luminance) - expected_luminance).abs() <= 0.5);
    }

    pub fn expect_every_frame_checked(&self) {
        for checked in &self.checked {
            assert!(checked);
        }
    }
}

#[test]
fn test_media_is_found_by_relative_paths() {
    assert!(test_media_path("./vp9_in_webm.webm").is_file());
    assert_eq!(&read_test_file("vp9_in_webm.webm")[..4], [0x1a, 0x45, 0xdf, 0xa3]);
}

#[test]
fn scene_peaks_are_checked_once_each() {
    let mut checker = ScenePeakChecker::new(&HEVC_DOLBY_VISION_RPUS_SCENE_PEAKS);
    for expected in HEVC_DOLBY_VISION_RPUS_SCENE_PEAKS.iter().rev() {
        checker.check(
            Duration::from_milliseconds(expected.milliseconds),
            expected.luminance.map(|luminance| luminance as f32),
        );
    }
    checker.expect_every_frame_checked();
}
