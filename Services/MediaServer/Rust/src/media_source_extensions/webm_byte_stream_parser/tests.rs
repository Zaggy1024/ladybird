/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

use super::*;
use crate::tests::read_counting_cursor::ReadCountingCursor;
use crate::tests::{HEVC_HDR10_PLUS_IN_SEI_SCENE_PEAKS, ScenePeakChecker, read_test_file};
use libmedia_rust::frame_flags::has_flag;
use libmedia_rust::readonly_bytes_cursor::ReadonlyBytesCursor;

fn parse_every_coded_frame(path: &str) -> Vec<CodedFrame> {
    let data = read_test_file(path);
    let mut cursor = ReadonlyBytesCursor::new(&data);
    let mut parser = WebMByteStreamParser::new();

    let mut coded_frames = Vec::new();
    loop {
        // The segment parser loop waits for more data where the bytes run out.
        if let Err(error) = parser.skip_ignored_bytes(&mut cursor) {
            assert_eq!(error.category(), DecoderErrorCategory::EndOfStream);
            return coded_frames;
        }
        if cursor.position() >= data.len() {
            return coded_frames;
        }

        let segment_type = parser.sniff_segment_type(&mut cursor).unwrap();
        if segment_type == SegmentType::InitializationSegment {
            parser.parse_initialization_segment(&mut cursor).unwrap();
            continue;
        }
        assert!(segment_type == SegmentType::MediaSegment);
        loop {
            let position = cursor.position();
            let result = parser.parse_media_segment(&mut cursor).unwrap();
            let made_progress = !result.coded_frames.is_empty() || cursor.position() != position;
            for demuxed_coded_frame in result.coded_frames {
                coded_frames.push(demuxed_coded_frame.coded_frame);
            }
            if result.completed_segment {
                break;
            }
            // All of the file is already given to the parser, so a cluster it cannot finish will never finish.
            assert!(made_progress, "The file ends inside a cluster");
        }
    }
}

// The initialization segment of vp9_in_webm.webm, which describes VP9 as track 1 and Opus as track 2.
fn vp9_in_webm_initialization_segment() -> Vec<u8> {
    let data = read_test_file("./vp9_in_webm.webm");
    let mut cursor = ReadonlyBytesCursor::new(&data);
    let mut parser = WebMByteStreamParser::new();
    parser.skip_ignored_bytes(&mut cursor).unwrap();
    parser.parse_initialization_segment(&mut cursor).unwrap();
    parser.skip_ignored_bytes(&mut cursor).unwrap();
    data[..cursor.position()].to_vec()
}

fn append_cluster(data: &mut Vec<u8>, declared_size: u64, contents: &[u8]) {
    data.extend_from_slice(&[0x1f, 0x43, 0xb6, 0x75]);
    data.push(0x01);
    data.extend_from_slice(&declared_size.to_be_bytes()[1..]);
    data.extend_from_slice(contents);
}

fn timecode_element(timecode: u64) -> Vec<u8> {
    let mut element = vec![0xe7, 0x88];
    element.extend_from_slice(&timecode.to_be_bytes());
    element
}

// A keyframe at the timecode of its cluster, with four bytes of data.
fn simple_block_element(track_number: u8) -> Vec<u8> {
    let mut element = vec![0xa3, 0x88, 0x80 | track_number];
    element.extend_from_slice(&[0x00, 0x00, 0x80, 0x00, 0x00, 0x00, 0x00]);
    element
}

fn parse_media_segment_after_initialization_segment(data: &[u8]) -> DecoderErrorOr<ParseMediaSegmentResult> {
    let mut cursor = ReadonlyBytesCursor::new(data);
    let mut parser = WebMByteStreamParser::new();
    parser.skip_ignored_bytes(&mut cursor).unwrap();
    parser.parse_initialization_segment(&mut cursor).unwrap();
    parser.skip_ignored_bytes(&mut cursor).unwrap();
    assert!(parser.sniff_segment_type(&mut cursor).unwrap() == SegmentType::MediaSegment);
    parser.parse_media_segment(&mut cursor)
}

// The codec delay of the Opus track puts its blocks before VP9 blocks of the same timecode.
fn cluster_contents_with_a_block_of_each_track(timecode: u64) -> Vec<u8> {
    let mut contents = timecode_element(timecode);
    contents.extend(simple_block_element(2));
    contents.extend(simple_block_element(1));
    contents
}

fn append_valid_cluster(data: &mut Vec<u8>) {
    let contents = cluster_contents_with_a_block_of_each_track(0);
    append_cluster(data, contents.len() as u64, &contents);
}

#[test]
fn a_timecode_that_extends_past_the_end_of_its_cluster_is_an_error() {
    let mut data = vp9_in_webm_initialization_segment();
    let contents = cluster_contents_with_a_block_of_each_track(0);
    append_cluster(&mut data, 4, &contents);
    append_valid_cluster(&mut data);

    let Err(error) = parse_media_segment_after_initialization_segment(&data) else {
        panic!("The media segment was parsed");
    };
    assert_eq!(error.category(), DecoderErrorCategory::Corrupted);
}

#[test]
fn a_block_that_extends_past_the_end_of_its_cluster_is_an_error() {
    let mut data = vp9_in_webm_initialization_segment();
    let contents = cluster_contents_with_a_block_of_each_track(0);
    let declared_size = timecode_element(0).len() + 1;
    append_cluster(&mut data, declared_size as u64, &contents);
    append_valid_cluster(&mut data);

    let Err(error) = parse_media_segment_after_initialization_segment(&data) else {
        panic!("The media segment was parsed");
    };
    assert_eq!(error.category(), DecoderErrorCategory::Corrupted);
}

#[test]
fn cluster_timecodes_saturate_when_the_timestamp_scale_overflows_them() {
    let mut data = vp9_in_webm_initialization_segment();
    let contents = cluster_contents_with_a_block_of_each_track(1u64 << 62);
    append_cluster(&mut data, contents.len() as u64, &contents);

    let result = parse_media_segment_after_initialization_segment(&data).unwrap();
    assert!(result.completed_segment);
    let video_frame = result
        .coded_frames
        .iter()
        .find(|frame| frame.track_number == 1)
        .unwrap();
    assert_eq!(
        video_frame.coded_frame.presentation_timestamp(),
        Duration::from_nanoseconds(i64::MAX)
    );
}

#[test]
fn a_cluster_before_any_initialization_segment_is_an_error() {
    let mut data = Vec::new();
    append_valid_cluster(&mut data);

    let mut cursor = ReadonlyBytesCursor::new(&data);
    let mut parser = WebMByteStreamParser::new();
    assert!(parser.sniff_segment_type(&mut cursor).unwrap() == SegmentType::MediaSegment);
    let Err(error) = parser.parse_media_segment(&mut cursor) else {
        panic!("The media segment was parsed");
    };
    assert_eq!(error.category(), DecoderErrorCategory::Corrupted);
}

#[test]
fn a_cluster_whose_header_is_incomplete_waits_for_more_data() {
    let data = read_test_file("./vp9_alpha_ramp.webm");

    let parse_up_to_the_first_cluster = |parser: &mut WebMByteStreamParser, cursor: &mut ReadonlyBytesCursor<'_>| loop {
        if parser.skip_ignored_bytes(cursor).is_err() {
            return SegmentType::Incomplete;
        }
        let segment_type = parser.sniff_segment_type(cursor).unwrap();
        if segment_type != SegmentType::InitializationSegment {
            return segment_type;
        }
        parser.parse_initialization_segment(cursor).unwrap();
    };

    let cluster_position;
    {
        let mut cursor = ReadonlyBytesCursor::new(&data);
        let mut parser = WebMByteStreamParser::new();
        assert!(parse_up_to_the_first_cluster(&mut parser, &mut cursor) == SegmentType::MediaSegment);
        cluster_position = cursor.position();
    }

    let mut incomplete_clusters_parsed: usize = 0;
    for bytes_of_cluster in 1..=32 {
        let mut cursor = ReadonlyBytesCursor::new(&data[..cluster_position + bytes_of_cluster]);
        let mut parser = WebMByteStreamParser::new();
        if parse_up_to_the_first_cluster(&mut parser, &mut cursor) != SegmentType::MediaSegment {
            continue;
        }

        let result = parser.parse_media_segment(&mut cursor);
        let result = match result {
            Ok(result) => result,
            Err(error) => {
                panic!(
                    "Parsing {} bytes of a cluster failed: {}",
                    bytes_of_cluster,
                    error.description()
                );
            }
        };
        assert!(!result.completed_segment);
        incomplete_clusters_parsed += 1;
    }
    assert!(incomplete_clusters_parsed > 0);
}

// The file was encoded from hevc_hdr10_plus_in_sei.mkv, so its frames carry the same HDR10+, in BlockAdditions.
#[test]
fn coded_frames_carry_the_hdr10_plus_scene_peaks_of_their_block_additions() {
    let mut scene_peaks = ScenePeakChecker::new(&HEVC_HDR10_PLUS_IN_SEI_SCENE_PEAKS);
    let coded_frames = parse_every_coded_frame("./vp9_hdr10_plus_in_block_additions.webm");
    assert_eq!(coded_frames.len(), HEVC_HDR10_PLUS_IN_SEI_SCENE_PEAKS.len());
    for coded_frame in &coded_frames {
        scene_peaks.check(
            coded_frame.presentation_timestamp(),
            coded_frame.maximum_scene_luminance(),
        );
    }
    scene_peaks.expect_every_frame_checked();
}

#[test]
fn coded_frames_of_a_track_with_alpha_carry_the_alpha_of_their_block_additions() {
    let coded_frames = parse_every_coded_frame("./vp9_alpha_ramp.webm");
    assert_eq!(coded_frames.len(), 10);
    for coded_frame in &coded_frames {
        assert!(has_flag(coded_frame.flags(), FrameFlags::AlphaIsCodedBesidePictures));
        assert!(coded_frame.alpha_data().is_some());
    }
}

// Track number, timestamp, duration, flags, size and codec configuration.
type ExpectedFrame<'a> = (u64, i64, i64, FrameFlags, usize, Option<&'a [u8]>);

#[test]
fn vp9_in_webm_parses_to_the_reference_values() {
    let data = read_test_file("./vp9_in_webm.webm");
    let mut cursor = ReadonlyBytesCursor::new(&data);
    let mut parser = WebMByteStreamParser::new();
    parser.skip_ignored_bytes(&mut cursor).unwrap();
    assert!(parser.sniff_segment_type(&mut cursor).unwrap() == SegmentType::InitializationSegment);
    parser.parse_initialization_segment(&mut cursor).unwrap();
    assert_eq!(parser.duration(), Some(Duration::from_nanoseconds(1028000000)));
    assert_eq!(parser.video_tracks().len(), 1);
    assert_eq!(parser.video_tracks()[0].identifier(), 1);
    assert_eq!(parser.audio_tracks().len(), 1);
    assert_eq!(parser.audio_tracks()[0].identifier(), 2);
    assert!(parser.text_tracks().is_empty());
    assert!(codec_initialization_data_for_track(&parser.track_entries, 1).is_empty());
    let opus_head = [
        0x4f, 0x70, 0x75, 0x73, 0x48, 0x65, 0x61, 0x64, 0x01, 0x02, 0x38, 0x01, 0x80, 0xbb, 0x00, 0x00, 0x00, 0x00,
        0x00,
    ];
    assert_eq!(codec_initialization_data_for_track(&parser.track_entries, 2), opus_head);

    parser.skip_ignored_bytes(&mut cursor).unwrap();
    assert!(parser.sniff_segment_type(&mut cursor).unwrap() == SegmentType::MediaSegment);
    let result = parser.parse_media_segment(&mut cursor).unwrap();
    assert_eq!(result.coded_frames.len(), 76);
    let expected_frames: [ExpectedFrame<'_>; 3] = [
        (2, 500000, 20000000, FrameFlags::Keyframe, 3, Some(&opus_head)),
        (1, 11000000, 40000000, FrameFlags::Keyframe, 87867, Some(&[])),
        (2, 21500000, 20000000, FrameFlags::Keyframe, 214, None),
    ];
    for (frame, (track_number, pts, duration, flags, size, configuration)) in
        result.coded_frames.iter().zip(expected_frames)
    {
        assert_eq!(frame.track_number, track_number);
        assert_eq!(
            frame.coded_frame.presentation_timestamp(),
            Duration::from_nanoseconds(pts)
        );
        assert_eq!(frame.coded_frame.decode_timestamp(), Duration::from_nanoseconds(pts));
        assert_eq!(frame.coded_frame.duration(), Duration::from_nanoseconds(duration));
        assert_eq!(frame.coded_frame.flags(), flags);
        assert_eq!(frame.coded_frame.data().len(), size);
        assert_eq!(frame.coded_frame.new_codec_configuration(), configuration);
    }

    assert_eq!(parse_every_coded_frame("./vp9_in_webm.webm").len(), 76);
}

// The same initialization segment, with the VP9 track's DefaultDuration overwritten by a Void element of the same size.
fn vp9_in_webm_initialization_segment_without_a_default_duration() -> Vec<u8> {
    let mut data = vp9_in_webm_initialization_segment();
    let default_duration = [0x23, 0xe3, 0x83, 0x84];
    let offset = data
        .windows(default_duration.len())
        .position(|window| window == default_duration)
        .unwrap();
    data[offset..offset + 8].copy_from_slice(&[0xec, 0x86, 0, 0, 0, 0, 0, 0]);
    data
}

fn vp9_in_webm_initialization_segment_with_a_default_duration_of_nanoseconds(default_duration: u32) -> Vec<u8> {
    let mut data = vp9_in_webm_initialization_segment();
    let default_duration_header = [0x23, 0xe3, 0x83, 0x84];
    let offset = data
        .windows(default_duration_header.len())
        .position(|window| window == default_duration_header)
        .unwrap();
    data[offset + 4..offset + 8].copy_from_slice(&default_duration.to_be_bytes());
    data
}

// A keyframe at an offset from the timecode of its cluster, with four bytes of data, which Opus reads as a 10ms packet.
fn simple_block_element_at(track_number: u8, timestamp_offset: i16) -> Vec<u8> {
    let [offset_high, offset_low] = timestamp_offset.to_be_bytes();
    let mut element = vec![0xa3, 0x88, 0x80 | track_number, offset_high, offset_low, 0x80];
    element.extend_from_slice(&[0x00, 0x00, 0x00, 0x00]);
    element
}

fn append_cluster_of_blocks(data: &mut Vec<u8>, timecode: u64, blocks: &[(u8, i16)]) {
    let mut contents = timecode_element(timecode);
    for &(track_number, timestamp_offset) in blocks {
        contents.extend(simple_block_element_at(track_number, timestamp_offset));
    }
    append_cluster(data, contents.len() as u64, &contents);
}

fn timestamps_and_durations(coded_frames: &[DemuxedCodedFrame]) -> Vec<(u64, Duration, Duration)> {
    coded_frames
        .iter()
        .map(|demuxed_frame| {
            (
                demuxed_frame.track_number,
                demuxed_frame.coded_frame.presentation_timestamp(),
                demuxed_frame.coded_frame.duration(),
            )
        })
        .collect()
}

fn parse_every_media_segment(parser: &mut WebMByteStreamParser, data: &[u8]) -> Vec<ParseMediaSegmentResult> {
    let mut cursor = ReadonlyBytesCursor::new(data);
    parser.skip_ignored_bytes(&mut cursor).unwrap();
    parser.parse_initialization_segment(&mut cursor).unwrap();
    let mut results = Vec::new();
    while cursor.position() < data.len() {
        parser.skip_ignored_bytes(&mut cursor).unwrap();
        assert!(parser.sniff_segment_type(&mut cursor).unwrap() == SegmentType::MediaSegment);
        results.push(parser.parse_media_segment(&mut cursor).unwrap());
    }
    results
}

const OPUS_CODEC_DELAY: Duration = Duration::from_nanoseconds(6_500_000);

#[test]
fn a_block_without_a_duration_lasts_until_the_next_block_of_its_track() {
    let mut data = vp9_in_webm_initialization_segment_without_a_default_duration();
    append_cluster_of_blocks(&mut data, 0, &[(2, 0), (1, 0), (2, 10), (1, 40)]);
    let mut parser = WebMByteStreamParser::new();

    let results = parse_every_media_segment(&mut parser, &data);
    assert_eq!(
        timestamps_and_durations(&results[0].coded_frames),
        [
            (2, Duration::zero() - OPUS_CODEC_DELAY, Duration::from_milliseconds(10)),
            (
                2,
                Duration::from_milliseconds(10) - OPUS_CODEC_DELAY,
                Duration::from_milliseconds(10)
            ),
            (1, Duration::zero(), Duration::from_milliseconds(40)),
        ]
    );
    // The last block has no next block to end it.
    assert_eq!(
        timestamps_and_durations(&parser.take_withheld_coded_frames()),
        [(1, Duration::from_milliseconds(40), Duration::zero())]
    );
    assert!(parser.take_withheld_coded_frames().is_empty());
}

#[test]
fn a_block_without_a_duration_waits_for_the_next_block_of_its_track_in_a_later_cluster() {
    let mut data = vp9_in_webm_initialization_segment_without_a_default_duration();
    append_cluster_of_blocks(&mut data, 0, &[(2, 0), (1, 0)]);
    append_cluster_of_blocks(&mut data, 33, &[(2, 0), (1, 0)]);
    let mut parser = WebMByteStreamParser::new();

    let results = parse_every_media_segment(&mut parser, &data);
    assert_eq!(
        timestamps_and_durations(&results[0].coded_frames),
        [(2, Duration::zero() - OPUS_CODEC_DELAY, Duration::from_milliseconds(10))]
    );
    assert_eq!(
        timestamps_and_durations(&results[1].coded_frames),
        [
            (
                2,
                Duration::from_milliseconds(33) - OPUS_CODEC_DELAY,
                Duration::from_milliseconds(10)
            ),
            (1, Duration::zero(), Duration::from_milliseconds(33)),
        ]
    );
}

#[test]
fn a_block_with_a_default_duration_is_not_withheld() {
    let mut data = vp9_in_webm_initialization_segment();
    append_cluster_of_blocks(&mut data, 0, &[(2, 0), (1, 0)]);
    let mut parser = WebMByteStreamParser::new();

    let results = parse_every_media_segment(&mut parser, &data);
    assert_eq!(
        timestamps_and_durations(&results[0].coded_frames),
        [
            (2, Duration::zero() - OPUS_CODEC_DELAY, Duration::from_milliseconds(10)),
            (1, Duration::zero(), Duration::from_milliseconds(40)),
        ]
    );
    assert!(parser.take_withheld_coded_frames().is_empty());
}

#[test]
fn a_default_duration_is_rounded_down_to_a_whole_timestamp_tick() {
    let mut data = vp9_in_webm_initialization_segment_with_a_default_duration_of_nanoseconds(33_366_666);
    append_cluster_of_blocks(&mut data, 0, &[(2, 0), (1, 0), (1, 34)]);
    let mut parser = WebMByteStreamParser::new();

    let results = parse_every_media_segment(&mut parser, &data);
    assert_eq!(
        timestamps_and_durations(&results[0].coded_frames),
        [
            (2, Duration::zero() - OPUS_CODEC_DELAY, Duration::from_milliseconds(10)),
            (1, Duration::zero(), Duration::from_milliseconds(33)),
            (1, Duration::from_milliseconds(34), Duration::from_milliseconds(33)),
        ]
    );
}

#[test]
fn resetting_the_parser_state_discards_a_withheld_block() {
    let mut data = vp9_in_webm_initialization_segment_without_a_default_duration();
    append_cluster_of_blocks(&mut data, 0, &[(2, 0), (1, 0)]);
    let mut parser = WebMByteStreamParser::new();

    parse_every_media_segment(&mut parser, &data);
    parser.reset_parser_state();
    assert!(parser.take_withheld_coded_frames().is_empty());
}

// Where the data of the Track element starts in the initialization segment, after its two-octet size. The SeekHead
// holds the Track element ID earlier on, so the last occurrence is the element.
fn track_element_data_position(initialization_segment: &[u8]) -> usize {
    let track_element_id = [0x16, 0x54, 0xae, 0x6b];
    let position = initialization_segment
        .windows(track_element_id.len())
        .rposition(|window| window == track_element_id)
        .unwrap();
    assert_eq!(initialization_segment[position + 4] & 0xc0, 0x40);
    position + 6
}

#[test]
fn a_track_element_is_not_parsed_until_it_is_buffered_to_its_declared_end() {
    let mut data = vp9_in_webm_initialization_segment();
    let track_data_position = track_element_data_position(&data);
    // The largest size that two octets can declare.
    data[track_data_position - 2..track_data_position].copy_from_slice(&[0x7f, 0xfe]);

    for buffered_size in track_data_position..=data.len() {
        let mut parser = WebMByteStreamParser::new();
        let mut cursor = ReadCountingCursor::new(&data[..buffered_size]);
        let error = parser.parse_initialization_segment(&mut cursor).unwrap_err();
        assert_eq!(error.category(), DecoderErrorCategory::EndOfStream);
        assert_eq!(cursor.position(), 0);
        assert!(cursor.bytes_read <= track_data_position);
    }
}

#[test]
fn a_corrupt_track_element_is_an_error_once_it_is_buffered_to_its_declared_end() {
    let mut data = vp9_in_webm_initialization_segment();
    let track_data_position = track_element_data_position(&data);
    let track_data_size = usize::from(u16::from_be_bytes([
        data[track_data_position - 2] & 0x3f,
        data[track_data_position - 1],
    ]));
    let track_element_end = track_data_position + track_data_size;
    // Give the Opus track the track number of the VP9 track.
    let second_track_number = [0xd7, 0x81, 0x02];
    let offset = data
        .windows(second_track_number.len())
        .position(|window| window == second_track_number)
        .unwrap();
    data[offset + 2] = 0x01;

    let mut parser = WebMByteStreamParser::new();
    let mut cursor = ReadonlyBytesCursor::new(&data[..track_element_end - 1]);
    let error = parser.parse_initialization_segment(&mut cursor).unwrap_err();
    assert_eq!(error.category(), DecoderErrorCategory::EndOfStream);

    let mut cursor = ReadonlyBytesCursor::new(&data[..track_element_end]);
    let error = parser.parse_initialization_segment(&mut cursor).unwrap_err();
    assert_eq!(error.category(), DecoderErrorCategory::Corrupted);
    assert_eq!(cursor.position(), 0);
}
