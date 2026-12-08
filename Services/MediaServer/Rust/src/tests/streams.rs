/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

use super::{ManuallyPumpedEventLoop, read_test_file, spin_until};
use crate::containers::matroska::document::{
    TrackEntry, TrackType as TrackEntryType, codec_id_from_matroska_track_entry,
};
use crate::containers::matroska::reader::Reader as MatroskaReader;
use crate::demuxer::Demuxer;
use crate::incrementally_populated_stream::IncrementallyPopulatedStream;
use crate::media_stream::{
    Availability, ByteRange, MediaStream, MediaStreamCursor, MediaStreamCursorControl, NoMediaStreamCursorControl,
    StreamSeekMode,
};
use crate::readonly_bytes_cursor::ReadonlyBytesCursor;
use ak::time::Duration;
use libmedia_rust::coded_frame::CodedFrame;
use libmedia_rust::color::color_metadata::ColorMetadata;
use libmedia_rust::decoder_error::{DecoderError, DecoderErrorCategory, DecoderErrorOr};
use libmedia_rust::frame_flags::FrameFlags;
use libmedia_rust::time_ranges::TimeRanges;
use libmedia_rust::video_decoder::{DecodeIntent, VideoDecoder};
use std::ops::ControlFlow;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Weak};

pub fn load_test_file(path: &str) -> Arc<IncrementallyPopulatedStream> {
    IncrementallyPopulatedStream::create_from_buffer(&read_test_file(path))
}

pub fn create_demuxer(stream: &Arc<IncrementallyPopulatedStream>) -> Arc<dyn Demuxer> {
    let stream: Arc<dyn MediaStream> = stream.clone();
    crate::demuxer_registry::create_demuxer(&stream).unwrap()
}

// Fails the first blocking read that starts at or after a position the way an abort would, but leaves no abort flag
// set behind it, as when the abort is reset before the reading thread could look at it. A count of such reads to let
// through first can be given.
pub struct TransientlyAbortingStream {
    weak_self: Weak<TransientlyAbortingStream>,
    data: Vec<u8>,
    aborted_read_position: usize,
    read_count_before_abort: AtomicI64,
    has_aborted_a_read: AtomicBool,
}

impl TransientlyAbortingStream {
    pub fn create(
        data: Vec<u8>,
        aborted_read_position: usize,
        read_count_before_abort: usize,
    ) -> Arc<TransientlyAbortingStream> {
        Arc::new_cyclic(|weak_self| TransientlyAbortingStream {
            weak_self: weak_self.clone(),
            data,
            aborted_read_position,
            read_count_before_abort: AtomicI64::new(read_count_before_abort as i64),
            has_aborted_a_read: AtomicBool::new(false),
        })
    }

    pub fn has_aborted_a_read(&self) -> bool {
        self.has_aborted_a_read.load(Ordering::SeqCst)
    }
}

impl MediaStream for TransientlyAbortingStream {
    fn create_cursor(&self) -> Box<dyn MediaStreamCursor> {
        Box::new(TransientlyAbortingCursor {
            stream: self.weak_self.upgrade().unwrap(),
            position: 0,
            is_blocking: true,
        })
    }

    fn availability(&self) -> Availability {
        Availability {
            byte_ranges: vec![ByteRange {
                start: 0,
                end: self.data.len(),
            }],
            expected_size: Some(self.data.len() as u64),
            is_closed: true,
        }
    }

    fn expected_size(&self) -> Option<u64> {
        Some(self.data.len() as u64)
    }

    fn is_closed(&self) -> bool {
        true
    }
}

struct TransientlyAbortingCursor {
    stream: Arc<TransientlyAbortingStream>,
    position: usize,
    is_blocking: bool,
}

impl TransientlyAbortingCursor {
    fn with_bytes<T>(&mut self, function: impl FnOnce(&mut ReadonlyBytesCursor<'_>) -> T) -> T {
        let stream = self.stream.clone();
        let mut bytes = ReadonlyBytesCursor::new(&stream.data);
        bytes.seek(self.position as i64, StreamSeekMode::SetPosition).unwrap();
        let result = function(&mut bytes);
        self.position = bytes.position();
        result
    }

    fn abort_if_reading_the_aborted_position(&self) -> DecoderErrorOr<()> {
        if !self.is_blocking
            || self.position() < self.stream.aborted_read_position
            || self.stream.has_aborted_a_read.load(Ordering::SeqCst)
        {
            return Ok(());
        }
        if self.stream.read_count_before_abort.fetch_sub(1, Ordering::SeqCst) > 0 {
            return Ok(());
        }
        self.stream.has_aborted_a_read.store(true, Ordering::SeqCst);
        Err(DecoderError::with_description(
            DecoderErrorCategory::Aborted,
            "Read aborted",
        ))
    }
}

impl MediaStreamCursor for TransientlyAbortingCursor {
    fn set_is_blocking(&mut self, is_blocking: bool) {
        self.is_blocking = is_blocking;
    }

    fn seek(&mut self, offset: i64, mode: StreamSeekMode) -> DecoderErrorOr<()> {
        self.with_bytes(|bytes| bytes.seek(offset, mode))
    }

    fn read_into(&mut self, bytes: &mut [u8]) -> DecoderErrorOr<usize> {
        self.abort_if_reading_the_aborted_position()?;
        self.with_bytes(|cursor| cursor.read_into(bytes))
    }

    fn read_bytes(&mut self, size: usize) -> DecoderErrorOr<Box<[u8]>> {
        self.abort_if_reading_the_aborted_position()?;
        self.with_bytes(|bytes| bytes.read_bytes(size))
    }

    fn read_and_discard(&mut self, size: usize) -> DecoderErrorOr<()> {
        self.abort_if_reading_the_aborted_position()?;
        self.with_bytes(|bytes| bytes.read_and_discard(size))
    }

    fn position(&self) -> usize {
        self.position
    }

    fn size(&self) -> Option<u64> {
        Some(self.stream.data.len() as u64)
    }

    fn blocking_size(&self) -> usize {
        self.stream.data.len()
    }

    fn control(&self) -> Arc<dyn MediaStreamCursorControl> {
        Arc::new(NoMediaStreamCursorControl)
    }
}

#[test]
fn test_files_load_into_closed_streams() {
    let stream = load_test_file("./vp9_in_webm.webm");
    assert!(stream.is_closed());
    assert_eq!(
        stream.expected_size(),
        Some(read_test_file("vp9_in_webm.webm").len() as u64)
    );
}

#[test]
fn transiently_aborting_streams_abort_one_read_at_the_position() {
    let stream = TransientlyAbortingStream::create((0..100).collect(), 50, 1);
    let mut cursor = stream.create_cursor();
    let mut buffer = [0u8; 10];
    assert_eq!(cursor.read_into(&mut buffer).unwrap(), 10);
    cursor.seek(50, StreamSeekMode::SetPosition).unwrap();
    assert_eq!(cursor.read_into(&mut buffer).unwrap(), 10);
    assert!(!stream.has_aborted_a_read());
    let result = cursor.read_into(&mut buffer);
    assert!(matches!(result, Err(error) if error.category() == DecoderErrorCategory::Aborted));
    assert!(stream.has_aborted_a_read());
    assert!(!cursor.control().is_aborted());
    assert_eq!(cursor.position(), 60);
    assert_eq!(&*cursor.read_bytes(2).unwrap(), [60, 61]);
}

pub fn decode_video(
    path: &str,
    expected_frame_count: usize,
    create_decoder: impl FnOnce(&TrackEntry) -> Box<dyn VideoDecoder>,
) {
    let stream = load_test_file(path);
    let matroska_reader = MatroskaReader::from_stream(&mut *stream.create_cursor()).unwrap();
    let mut video_track_entry: Option<TrackEntry> = None;
    matroska_reader
        .for_each_track_of_type(TrackEntryType::Video, &mut |track_entry| {
            video_track_entry = Some(track_entry.clone());
            Ok(ControlFlow::Break(()))
        })
        .unwrap();
    assert!(video_track_entry.is_some());
    let video_track_entry = video_track_entry.unwrap();

    let codec_id = codec_id_from_matroska_track_entry(&video_track_entry);
    let mut cursor = stream.create_cursor();
    let mut iterator = matroska_reader
        .create_sample_iterator(Some(video_track_entry.track_number()))
        .unwrap();
    let mut frame_count: usize = 0;
    let mut decoder = create_decoder(&video_track_entry);

    let mut last_timestamp = Duration::min();

    while frame_count <= expected_frame_count {
        let block_result = iterator.next_block(&mut *cursor);
        if let Err(error) = &block_result
            && error.category() == DecoderErrorCategory::EndOfStream
        {
            assert_eq!(frame_count, expected_frame_count);
            return;
        }

        let block = block_result.unwrap();
        assert!(block.timestamp().is_some());
        let timestamp = block.timestamp().unwrap();
        let duration = block.duration().unwrap_or(Duration::zero());
        let flags = if block.only_keyframes() {
            FrameFlags::Keyframe
        } else {
            FrameFlags::None
        };
        let frames = iterator.get_frames(&mut *cursor, block).unwrap();
        for frame in frames {
            let coded_frame = CodedFrame::new(codec_id, timestamp, timestamp, duration, flags, frame, None);
            decoder.receive_coded_data(&coded_frame, DecodeIntent::Output).unwrap();
            loop {
                let decoded_frame_result = decoder.take_next_output(&ColorMetadata::default(), None);
                let decoded_frame = match decoded_frame_result {
                    Ok(decoded_frame) => decoded_frame,
                    Err(error) if error.category() == DecoderErrorCategory::NeedsMoreInput => break,
                    Err(_) => unreachable!(),
                };

                assert!(last_timestamp <= decoded_frame.timestamp());
                last_timestamp = decoded_frame.timestamp();
            }
            frame_count += 1;
        }
    }

    unreachable!();
}

#[cfg(cpp_media_libraries)]
pub use audio_decoding::*;

// The helpers that decode audio, which need the C++ decoders.
#[cfg(cpp_media_libraries)]
mod audio_decoding {
    use super::load_test_file;
    use crate::decoder_registrations::audio_decoders;
    use crate::decoders::ffi::load_bundled_ffmpeg;
    use crate::decoders::registry::install_audio_decoders;
    use crate::decoders::registry::tests::lock_installed_decoders_for_test;
    use crate::demuxer_registry::create_demuxer;
    use crate::media_stream::MediaStream;
    use crate::producers::decoded_audio_producer::{DEFAULT_AUTO_SUSPEND_IDLE_TIMEOUT, DecodedAudioProducer};
    use crate::tests::{ManuallyPumpedEventLoop, TimeLimit, pump_until};
    use ak::time::Duration;
    use libaudio_rust::channel_map::ChannelMap;
    use libaudio_rust::sample_specification::SampleSpecification;
    use libmedia_rust::pipeline_status::PipelineStatus;
    use libmedia_rust::producers::audio_producer::AudioProducer;
    use libmedia_rust::track_type::TrackType;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, MutexGuard};

    // The installed decoders belong to the process, so the test holds the lock that is returned for as long as it
    // decodes.
    pub fn install_audio_decoders_for_test() -> MutexGuard<'static, ()> {
        let installed_decoders_lock = lock_installed_decoders_for_test();
        load_bundled_ffmpeg().unwrap();
        install_audio_decoders(vec![audio_decoders()]);
        installed_decoders_lock
    }

    pub fn decode_audio(
        path: &str,
        sample_rate: u32,
        channel_count: u8,
        expected_frame_count: usize,
        expected_channel_map: Option<ChannelMap>,
        converted_sample_specification: Option<SampleSpecification>,
    ) {
        let event_loop = ManuallyPumpedEventLoop::create();

        let stream: Arc<dyn MediaStream> = load_test_file(path);
        let demuxer = create_demuxer(&stream).unwrap();
        let tracks = demuxer.get_tracks_for_type(TrackType::Audio).unwrap();
        assert!(!tracks.is_empty());
        let producer = DecodedAudioProducer::try_create(
            event_loop.handle(),
            &demuxer,
            &tracks[0],
            DEFAULT_AUTO_SUSPEND_IDLE_TIMEOUT,
        )
        .unwrap();
        if let Some(converted_sample_specification) = converted_sample_specification {
            producer
                .set_output_sample_specification(converted_sample_specification)
                .unwrap();
        }

        producer.set_error_handler(Some(Box::new(|_| {
            panic!("An error occurred while decoding.");
        })));
        producer.start();

        let time_limit = TimeLimit::start();

        let mut last_frame: i64 = 0;
        let mut frame_count: usize = 0;

        loop {
            let mut status = PipelineStatus::Pending;
            producer.peek(&mut |output| {
                status = output.status;
                if output.status != PipelineStatus::HaveData {
                    return;
                }
                let block = output.block.unwrap();
                assert!(!block.is_empty());
                assert_eq!(block.sample_rate(), sample_rate);
                assert_eq!(block.channel_count(), channel_count);
                if let Some(expected_channel_map) = &expected_channel_map {
                    assert_eq!(block.sample_specification().channel_map(), expected_channel_map);
                }

                assert!(frame_count == 0 || last_frame <= block.first_frame_index());
                last_frame = block.first_frame_index() + block.frame_count() as i64;

                frame_count += block.frame_count();
            });
            if status == PipelineStatus::HaveData {
                producer.consume();
            } else if status == PipelineStatus::EndOfStream {
                break;
            }

            assert!(!time_limit.has_passed(), "Decoding timed out.");

            event_loop.pump();
        }

        assert_eq!(frame_count, expected_frame_count);
    }

    // A stalled test thread can leave the producer idle long enough to suspend again before it peeks, and a consumer
    // that sees a suspension must seek again. This resumes from a seek as such a consumer would.
    // Returns whether a peek showed data, since the producer can suspend again and drop it before another peek.
    pub fn seek_to_resume_and_pump_until_woken_with_audio_data(
        event_loop: &ManuallyPumpedEventLoop,
        producer: &dyn AudioProducer,
        timestamp: Duration,
    ) -> bool {
        let mut peeked_data = false;
        let woken = Arc::new(AtomicBool::new(false));
        let handler_woken = woken.clone();
        producer.set_wake_handler(Some(Box::new(move || handler_woken.store(true, Ordering::SeqCst))));
        producer.seek(timestamp);
        pump_until(event_loop, || {
            if !woken.load(Ordering::SeqCst) {
                return false;
            }
            woken.store(false, Ordering::SeqCst);
            let mut status = PipelineStatus::Pending;
            producer.peek(&mut |output| status = output.status);
            if status == PipelineStatus::Suspended {
                producer.seek(timestamp);
                return false;
            }
            if status != PipelineStatus::HaveData {
                return false;
            }
            peeked_data = true;
            true
        });
        producer.set_wake_handler(None);
        peeked_data
    }
}

fn source_buffered_ranges(demuxer: &dyn Demuxer) -> TimeRanges {
    demuxer.scan_state().buffered_ranges()
}

// Wait until the scan has caught up with the stream; the change handler's dispatch wakes the pump.
pub fn wait_for_buffered_ranges(
    event_loop: &Arc<ManuallyPumpedEventLoop>,
    demuxer: &dyn Demuxer,
    condition: impl Fn(&TimeRanges) -> bool,
) -> TimeRanges {
    demuxer.set_scan_state_change_handler(event_loop.handle(), Some(Box::new(|_| {})));

    let condition_was_met = spin_until(
        event_loop,
        || condition(&source_buffered_ranges(demuxer)),
        Duration::from_milliseconds(1_000),
    );
    demuxer.set_scan_state_change_handler(event_loop.handle(), None);
    assert!(condition_was_met);
    source_buffered_ranges(demuxer)
}
