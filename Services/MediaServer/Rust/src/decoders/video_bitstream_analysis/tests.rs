/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

use super::*;
use crate::tests::streams::{create_demuxer, load_test_file};
use ak::time::Duration;
use libmedia_rust::frame_flags::FrameFlags;
use libmedia_rust::track_type::TrackType;

#[cfg(cpp_media_libraries)]
mod compared_with_the_cpp_tracker {
    use super::*;
    use crate::decoders::ffi::{FfiCodedFrame, coded_frame_to_ffi};
    use libmedia_rust::video_bitstream_metadata::FfiBitstreamMetadata;

    #[repr(C)]
    struct CppVideoBitstreamMetadataTracker {
        opaque: [u8; 0],
    }

    unsafe extern "C" {
        fn ladybird_media_video_bitstream_metadata_tracker_create(
            codec_id: CodecID,
            configuration: ak::Span<'_, u8>,
        ) -> *mut CppVideoBitstreamMetadataTracker;
        fn ladybird_media_video_bitstream_metadata_tracker_destroy(tracker: *mut CppVideoBitstreamMetadataTracker);
        fn ladybird_media_video_bitstream_metadata_tracker_apply_coded_frame(
            tracker: *mut CppVideoBitstreamMetadataTracker,
            coded_frame: *const FfiCodedFrame<'_>,
            metadata: *mut FfiBitstreamMetadata,
        );
        fn ladybird_media_video_bitstream_metadata_tracker_forget_stream(
            tracker: *mut CppVideoBitstreamMetadataTracker,
        );
    }

    struct CppTracker(*mut CppVideoBitstreamMetadataTracker);

    impl CppTracker {
        fn new(codec_id: CodecID, configuration: &[u8]) -> Self {
            // SAFETY: The configuration outlives the call.
            Self(unsafe {
                ladybird_media_video_bitstream_metadata_tracker_create(codec_id, ak::Span::new(configuration))
            })
        }

        fn apply_coded_frame(&mut self, coded_frame: &CodedFrame) -> FfiBitstreamMetadata {
            let ffi_frame = coded_frame_to_ffi(coded_frame);
            let mut metadata = FfiBitstreamMetadata::default();
            // SAFETY: The tracker is alive, and the frame and the metadata outlive the call.
            unsafe {
                ladybird_media_video_bitstream_metadata_tracker_apply_coded_frame(
                    self.0,
                    &raw const ffi_frame,
                    &raw mut metadata,
                );
            }
            metadata
        }

        fn forget_stream(&mut self) {
            // SAFETY: The tracker is alive.
            unsafe { ladybird_media_video_bitstream_metadata_tracker_forget_stream(self.0) };
        }
    }

    impl Drop for CppTracker {
        fn drop(&mut self) {
            // SAFETY: The handle owns the tracker.
            unsafe { ladybird_media_video_bitstream_metadata_tracker_destroy(self.0) };
        }
    }

    // Reads every frame of each file's video track with both trackers, forgetting the stream halfway through as a
    // seek does, and returns how many frames said something.
    fn compare_the_trackers_over(paths: &[&str]) -> usize {
        let mut frames_with_metadata: usize = 0;
        for path in paths {
            let stream = load_test_file(path);
            let demuxer = create_demuxer(&stream);
            let track = demuxer.get_preferred_track_for_type(TrackType::Video).unwrap().unwrap();
            let mut reader = demuxer.create_context_for_track(&track).unwrap();
            let mut samples = Vec::new();
            while let Ok(sample) = reader.get_next_sample_for_track() {
                samples.push(sample);
            }
            assert!(!samples.is_empty(), "{path}");

            let codec_id = samples[0].codec_id();
            let configuration = samples[0].new_codec_configuration().unwrap_or_default();
            let mut analysis = VideoBitstreamAnalysis::new(codec_id, configuration, false).unwrap();
            let mut cpp_tracker = CppTracker::new(codec_id, configuration);
            let halfway = samples.len() / 2;
            for (index, sample) in samples.iter().enumerate() {
                if index == halfway {
                    analysis.forget_stream();
                    cpp_tracker.forget_stream();
                }
                let rust_metadata = analysis.analyze(sample).unwrap().bitstream_metadata;
                let rust_metadata = FfiBitstreamMetadata::from_bitstream_metadata(&rust_metadata);
                let cpp_metadata = cpp_tracker.apply_coded_frame(sample);
                assert_eq!(rust_metadata, cpp_metadata, "{path}, frame {index}");
                if rust_metadata != FfiBitstreamMetadata::from_bitstream_metadata(&VideoBitstreamMetadata::default()) {
                    frames_with_metadata = frames_with_metadata.wrapping_add(1);
                }
            }
        }
        frames_with_metadata
    }

    #[test]
    fn h264_metadata_is_what_the_cpp_tracker_reads() {
        compare_the_trackers_over(&[
            "./avc.mp4",
            "./avc_in_matroska.mkv",
            "./h264_422.mp4",
            "./h264_keyframe_resize.mkv",
        ]);
    }

    #[test]
    fn h265_metadata_is_what_the_cpp_tracker_reads() {
        let frames_with_metadata = compare_the_trackers_over(&[
            "./h265_keyframe_resize.mkv",
            "./hevc_10bit.mp4",
            "./hevc_alpha_ramp_premultiplied.mp4",
            "./hevc_dolby_vision_rpus.mkv",
            "./hevc_gray_128.mp4",
            "./hevc_hdr10_plus_in_sei.mkv",
            "./hevc_hdr_metadata_in_sei.mp4",
            "./hevc_open_gop.mp4",
            "./hevc_shrink_below_texture_size.mkv",
        ]);
        assert!(frames_with_metadata > 0);
    }

    #[test]
    fn av1_metadata_is_what_the_cpp_tracker_reads() {
        let frames_with_metadata = compare_the_trackers_over(&[
            "./av1_gray_12_bit.webm",
            "./av1_gray_8_bit.webm",
            "./av1_hdr_metadata_in_webm.webm",
            "./av1_in_webm.webm",
            "./av1_odd_size.webm",
            "./av1_sequence_size_increase.webm",
        ]);
        assert!(frames_with_metadata > 0);
    }

    #[test]
    fn vp9_metadata_is_what_the_cpp_tracker_reads() {
        let frames_with_metadata = compare_the_trackers_over(&[
            "./vp9_alpha_ramp.webm",
            "./vp9_hdr10_plus_in_block_additions.webm",
            "./vp9_in_webm.webm",
            "./vp9_profile_change.webm",
        ]);
        assert!(frames_with_metadata > 0);
    }
}

#[test]
fn a_decoder_that_restricts_to_the_base_layer_is_given_a_restricted_copy_of_frames_that_need_it() {
    let stream = load_test_file("./hevc_alpha_ramp_premultiplied.mp4");
    let demuxer = create_demuxer(&stream);
    let track = demuxer.get_preferred_track_for_type(TrackType::Video).unwrap().unwrap();
    let mut reader = demuxer.create_context_for_track(&track).unwrap();
    let first_sample = reader.get_next_sample_for_track().unwrap();
    let configuration = first_sample.new_codec_configuration().unwrap();

    let mut unrestricted = VideoBitstreamAnalysis::new(CodecID::H265, configuration, false).unwrap();
    assert!(unrestricted.analyze(&first_sample).unwrap().restricted_frame.is_none());

    let mut restricted = VideoBitstreamAnalysis::new(CodecID::H265, configuration, true).unwrap();
    let analyzed_frame = restricted.analyze(&first_sample).unwrap();
    assert!(analyzed_frame.restricted_frame.is_some());
    // The alpha type is read from the frame either way.
    assert_eq!(
        analyzed_frame.bitstream_metadata,
        unrestricted.analyze(&first_sample).unwrap().bitstream_metadata
    );

    let second_sample = reader.get_next_sample_for_track().unwrap();
    assert!(restricted.analyze(&second_sample).unwrap().restricted_frame.is_none());
}

#[test]
fn a_flush_forgets_the_high_dynamic_range_metadata_of_earlier_frames() {
    #[rustfmt::skip]
    let metadata_obus: [u8; 8] = [
        0x2a, 0x06, // metadata
        0x01, 0x03, 0xed, 0x01, 0x3b, // HDR_CLL: 1005 and 315
        0x80, // trailing bits
    ];
    let temporal_delimiter: [u8; 2] = [0x12, 0x00];
    let coded_frame = |data: &[u8], milliseconds: i64| {
        let timestamp = Duration::from_milliseconds(milliseconds);
        CodedFrame::new(
            CodecID::AV1,
            timestamp,
            timestamp,
            Duration::from_milliseconds(33),
            FrameFlags::Keyframe,
            data.into(),
            None,
        )
    };
    let content_light_level_of = |analysis: &mut VideoBitstreamAnalysis, frame: &CodedFrame| {
        analysis
            .analyze(frame)
            .unwrap()
            .bitstream_metadata
            .high_dynamic_range_metadata
            .content_light_level_information
    };

    let mut analysis = VideoBitstreamAnalysis::new(CodecID::AV1, &[], false).unwrap();
    assert!(content_light_level_of(&mut analysis, &coded_frame(&metadata_obus, 0)).is_some());
    assert!(content_light_level_of(&mut analysis, &coded_frame(&temporal_delimiter, 33)).is_some());

    analysis.forget_stream();
    assert!(content_light_level_of(&mut analysis, &coded_frame(&temporal_delimiter, 0)).is_none());
}
