/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

use super::*;
use libaudio_rust::channel_map::ChannelMap;
use libaudio_rust::sample_specification::SampleSpecification;
use libmedia_rust::codec_id::CodecID;
use libmedia_rust::frame_flags::FrameFlags;

const SAMPLE_RATE: u32 = 8_000;
const FRAMES_PER_PACKET: usize = 800;

fn frames(count: i64) -> Duration {
    Duration::from_time_units(count, 1, SAMPLE_RATE)
}

// A mono S16LE packet whose samples are numbered from the given value, so that output can be traced back to it.
fn numbered_pcm_frame(
    first_sample_value: i16,
    decoded_start: Duration,
    leading_discard: Duration,
    trailing_discard: Duration,
) -> CodedFrame {
    let mut data = vec![0u8; FRAMES_PER_PACKET * size_of::<i16>()].into_boxed_slice();
    for index in 0..FRAMES_PER_PACKET {
        let sample = first_sample_value + index as i16;
        data[index * 2] = (sample & 0xff) as u8;
        data[(index * 2) + 1] = ((sample >> 8) & 0xff) as u8;
    }
    let presentation_timestamp = decoded_start + leading_discard;
    let duration = frames(FRAMES_PER_PACKET as i64) - leading_discard - trailing_discard;
    let mut frame = CodedFrame::new(
        CodecID::S16LE,
        presentation_timestamp,
        presentation_timestamp,
        duration,
        FrameFlags::Keyframe,
        data,
        None,
    );
    frame.set_leading_discard(leading_discard);
    frame.set_trailing_discard(trailing_discard);
    frame
}

fn block_at(start: Duration, frame_count: usize) -> AudioBlock {
    let mut block = AudioBlock::default();
    block.initialize_at_media_time(
        SampleSpecification::new(SAMPLE_RATE, ChannelMap::mono()),
        start,
        frame_count,
    );
    block
}

#[test]
fn blocks_are_limited_to_end_at_discard_boundaries() {
    let mut intervals = AudioDiscardIntervals::default();
    intervals.add_intervals_for_frame(&numbered_pcm_frame(0, Duration::zero(), frames(200), frames(100)));

    // The leading discard ends 200 frames in, and the trailing discard starts 100 frames before the frame's end.
    assert_eq!(
        intervals.frames_until_next_boundary(Duration::zero(), SAMPLE_RATE, 4096),
        200
    );
    assert_eq!(
        intervals.frames_until_next_boundary(frames(200), SAMPLE_RATE, 4096),
        500
    );
    assert_eq!(
        intervals.frames_until_next_boundary(frames(700), SAMPLE_RATE, 4096),
        100
    );
    assert_eq!(
        intervals.frames_until_next_boundary(frames(800), SAMPLE_RATE, 4096),
        4096
    );
    assert_eq!(intervals.frames_until_next_boundary(frames(200), SAMPLE_RATE, 64), 64);
}

#[test]
fn blocks_inside_discarded_intervals_are_discarded() {
    let mut intervals = AudioDiscardIntervals::default();
    intervals.add_intervals_for_frame(&numbered_pcm_frame(0, Duration::zero(), frames(200), frames(100)));

    assert!(intervals.should_discard(&block_at(Duration::zero(), 200)));
    assert!(!intervals.should_discard(&block_at(frames(200), 500)));
    assert!(intervals.should_discard(&block_at(frames(700), 100)));
    assert!(!intervals.should_discard(&block_at(frames(800), 100)));
}

#[test]
fn intervals_behind_the_output_are_forgotten() {
    let mut intervals = AudioDiscardIntervals::default();
    intervals.add_intervals_for_frame(&numbered_pcm_frame(0, Duration::zero(), frames(200), Duration::zero()));

    assert!(!intervals.should_discard(&block_at(frames(200), 100)));
    // Output never goes backwards without a flush, so the passed interval no longer limits anything.
    assert_eq!(
        intervals.frames_until_next_boundary(Duration::zero(), SAMPLE_RATE, 4096),
        4096
    );
}

#[cfg(cpp_media_libraries)]
fn sample_value(sample: f32) -> i16 {
    ak::math::clamp_to::<i32, _>(sample * 32768.0) as i16
}

#[cfg(cpp_media_libraries)]
#[test]
fn decoder_drops_the_discarded_output_of_its_frames() {
    use crate::decoders::registry::create_audio_decoder;
    use crate::tests::streams::install_audio_decoders_for_test;
    use libmedia_rust::codec_parameters::ParsedCodec;
    use libmedia_rust::decoder_selection::AudioDecoderSelection;

    let _installed_decoders = install_audio_decoders_for_test();
    let mut decoder = create_audio_decoder(
        &ParsedCodec::new(CodecID::S16LE),
        &SampleSpecification::new(SAMPLE_RATE, ChannelMap::mono()),
        &[],
        AudioDecoderSelection::default(),
    )
    .unwrap()
    .decoder;

    // The first frame's output starts 200 frames before zero, and the second's last 300 frames are not presented.
    let first_frame = numbered_pcm_frame(0, frames(-200), frames(200), Duration::zero());
    let second_frame = numbered_pcm_frame(1000, frames(600), Duration::zero(), frames(300));

    let mut samples: Vec<f32> = Vec::new();
    let mut first_block_start: Option<Duration> = None;
    let mut write_available_blocks = |decoder: &mut dyn libmedia_rust::audio_decoder::AudioDecoder| {
        let mut block = AudioBlock::default();
        while decoder.write_next_block(&mut block).is_ok() {
            if first_block_start.is_none() {
                first_block_start = Some(block.media_time_start());
            }
            samples.extend_from_slice(block.channel_data(0));
        }
    };
    decoder.receive_coded_data(&first_frame).unwrap();
    write_available_blocks(&mut *decoder);
    decoder.receive_coded_data(&second_frame).unwrap();
    write_available_blocks(&mut *decoder);
    decoder.signal_end_of_stream();
    write_available_blocks(&mut *decoder);

    assert_eq!(first_block_start, Some(Duration::zero()));
    assert_eq!(samples.len(), 600 + 500);
    assert_eq!(sample_value(*samples.first().unwrap()), 200);
    assert_eq!(sample_value(samples[599]), 799);
    assert_eq!(sample_value(samples[600]), 1000);
    assert_eq!(sample_value(*samples.last().unwrap()), 1499);
}
