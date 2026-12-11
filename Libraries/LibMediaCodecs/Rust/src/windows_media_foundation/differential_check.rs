/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

// Decodes every track of the test media that the C++ Media Foundation audio decoder takes with it and with the Rust
// one in lockstep, and compares what they output. It needs the C++ decoder, so it goes along with it.
//
// cargo test -p libmediadecoders_rust --lib windows_media_foundation::differential_check -- --ignored --nocapture

use crate::ffi::CppAudioDecoderRegistration;
use crate::windows_media_foundation::windows_media_foundation_audio_decoder::WindowsMediaFoundationAudioDecoder;
use libmedia_rust::audio_block::AudioBlock;
use libmedia_rust::audio_decoder::AudioDecoder;
use libmedia_rust::audio_decoder_registry::AudioDecoderRegistration;
use libmedia_rust::codec_id::CodecID;
use libmedia_rust::codec_parameters::{ParsedCodec, parsed_codec_for_coded_frame};
use libmedia_rust::coded_frame::CodedFrame;
use libmedia_rust::decoder_capabilities::CodecQuery;
use libmedia_rust::decoder_error::DecoderErrorOr;
use libmedia_rust::demuxer::Demuxer;
use libmedia_rust::demuxer_registry::create_demuxer;
use libmedia_rust::incrementally_populated_stream::IncrementallyPopulatedStream;
use libmedia_rust::media_stream::MediaStream;
use libmedia_rust::track::Track;
use libmedia_rust::track_type::TrackType;
use std::path::PathBuf;
use std::sync::Arc;

unsafe extern "C" {
    fn ladybird_media_audio_decoders() -> ak::Span<'static, CppAudioDecoderRegistration>;
}

const MEDIA_EXTENSIONS: [&str; 18] = [
    "webm", "mp4", "mkv", "ogg", "mp3", "flac", "wav", "m4a", "opus", "oga", "ogv", "mka", "aac", "adts", "weba",
    "mov", "m4v", "mpga",
];

#[derive(Default)]
struct SampleDifferences {
    differing_sample_count: u64,
    compared_sample_count: u64,
    max_absolute_difference: f32,
}

struct DecodedBlock {
    description: String,
    samples: Vec<f32>,
}

type DecoderOutput = Vec<Result<DecodedBlock, String>>;

fn cpp_media_foundation_registration() -> AudioDecoderRegistration {
    let aac = ParsedCodec::new(CodecID::AAC);
    // SAFETY: The function takes nothing, and the set that it returns lives as long as the process.
    let registrations = unsafe { ladybird_media_audio_decoders() };
    for registration in registrations.as_slice() {
        let registration = AudioDecoderRegistration::Object(registration);
        if registration.capabilities(&CodecQuery::new(&aac)).is_some() {
            return registration;
        }
    }
    panic!("LibMediaCodecs registers no C++ decoder of AAC");
}

fn media_files() -> Vec<PathBuf> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let mut files = Vec::new();
    let mut directories = vec![root.join("Tests/LibMedia"), root.join("Tests/LibWeb")];
    while let Some(directory) = directories.pop() {
        let Ok(entries) = std::fs::read_dir(&directory) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                directories.push(path);
            } else if let Some(extension) = path.extension().and_then(|extension| extension.to_str())
                && MEDIA_EXTENSIONS.contains(&extension.to_ascii_lowercase().as_str())
            {
                files.push(path);
            }
        }
    }
    files.sort();
    files
}

fn samples_of(demuxer: &Arc<dyn Demuxer>, track: &Track) -> Vec<CodedFrame> {
    let Ok(mut reader) = demuxer.create_context_for_track(track) else {
        return Vec::new();
    };
    let mut samples = Vec::new();
    while let Ok(sample) = reader.get_next_sample_for_track() {
        samples.push(sample);
    }
    samples
}

fn result_category(result: DecoderErrorOr<()>) -> String {
    match result {
        Ok(()) => "Ok".into(),
        Err(error) => format!("{:?}", error.category()),
    }
}

fn write_available_blocks(decoder: &mut dyn AudioDecoder) -> DecoderOutput {
    let mut outputs = Vec::new();
    let mut block = Box::<AudioBlock>::default();
    loop {
        if let Err(error) = decoder.write_next_block(&mut block) {
            outputs.push(Err(format!("{:?}", error.category())));
            return outputs;
        }
        let mut samples = Vec::new();
        for channel in 0..usize::from(block.channel_count()) {
            samples.extend_from_slice(block.channel_data(channel));
        }
        outputs.push(Ok(DecodedBlock {
            description: format!(
                "{:?} {:?} {}",
                block.sample_specification(),
                block.timing(),
                block.frame_count()
            ),
            samples,
        }));
    }
}

// Compares everything but the samples exactly, and counts the samples that differ.
fn compare_outputs(
    cpp_output: &DecoderOutput,
    rust_output: &DecoderOutput,
    differences: &mut SampleDifferences,
) -> Result<usize, String> {
    if cpp_output.len() != rust_output.len() {
        return Err(format!(
            "C++ output {} blocks, Rust {}",
            cpp_output.len() - 1,
            rust_output.len() - 1
        ));
    }
    for (index, (cpp_block, rust_block)) in cpp_output.iter().zip(rust_output).enumerate() {
        let (cpp_block, rust_block) = match (cpp_block, rust_block) {
            (Ok(cpp_block), Ok(rust_block)) => (cpp_block, rust_block),
            (Err(cpp_error), Err(rust_error)) if cpp_error == rust_error => continue,
            (cpp_block, rust_block) => {
                return Err(format!(
                    "block {index}: C++ {:?}, Rust {:?}",
                    cpp_block.as_ref().map(|block| &block.description),
                    rust_block.as_ref().map(|block| &block.description)
                ));
            }
        };
        if cpp_block.description != rust_block.description {
            return Err(format!(
                "block {index}: C++ {}, Rust {}",
                cpp_block.description, rust_block.description
            ));
        }
        for (cpp_sample, rust_sample) in cpp_block.samples.iter().zip(&rust_block.samples) {
            differences.compared_sample_count += 1;
            if cpp_sample.to_bits() != rust_sample.to_bits() {
                differences.differing_sample_count += 1;
                differences.max_absolute_difference = differences
                    .max_absolute_difference
                    .max((cpp_sample - rust_sample).abs());
            }
        }
    }
    Ok(cpp_output.len() - 1)
}

// Returns the number of blocks compared.
fn compare_track(
    cpp_registration: &AudioDecoderRegistration,
    track: &Track,
    samples: &[CodedFrame],
    differences: &mut SampleDifferences,
) -> Result<usize, String> {
    let first_sample = &samples[0];
    let codec = parsed_codec_for_coded_frame(first_sample, track.parsed_codec());
    let cpp_capabilities = cpp_registration.capabilities(&CodecQuery::new(&codec));
    let rust_capabilities = WindowsMediaFoundationAudioDecoder::capabilities(&codec);
    if cpp_capabilities != rust_capabilities {
        return Err(format!(
            "capabilities differ: C++ {cpp_capabilities:?}, Rust {rust_capabilities:?}"
        ));
    }
    if cpp_capabilities.is_none() {
        return Ok(0);
    }

    let configuration = first_sample.new_codec_configuration().unwrap_or(&[]);
    let sample_specification = track.audio_data().sample_specification;
    let cpp_decoder = cpp_registration.create(first_sample.codec_id(), &sample_specification, configuration);
    let rust_decoder =
        WindowsMediaFoundationAudioDecoder::try_create(first_sample.codec_id(), &sample_specification, configuration);
    let (mut cpp_decoder, mut rust_decoder) = match (cpp_decoder, rust_decoder) {
        (Ok(cpp_decoder), Ok(rust_decoder)) => (cpp_decoder, rust_decoder),
        (Err(cpp_error), Err(rust_error)) if cpp_error.category() == rust_error.category() => return Ok(0),
        (cpp_decoder, rust_decoder) => {
            return Err(format!(
                "creation differs: C++ {:?}, Rust {:?}",
                cpp_decoder.err().map(|error| error.category()),
                rust_decoder.err().map(|error| error.category())
            ));
        }
    };
    if cpp_decoder.name() != rust_decoder.name() {
        return Err(format!(
            "names differ: C++ {}, Rust {}",
            cpp_decoder.name(),
            rust_decoder.name()
        ));
    }

    // Each scenario flushes both decoders, then decodes from its first sample. The last one stops early, so that the
    // next flush comes with output withheld.
    let mut scenarios = vec![(0, samples.len(), true)];
    if samples.len() > 8 {
        scenarios.push((samples.len() / 3, samples.len(), true));
        scenarios.push(((samples.len() * 2) / 3, samples.len(), true));
        scenarios.push((samples.len() - 2, samples.len(), true));
    }
    scenarios.push((0, samples.len().min(5), false));
    scenarios.push((samples.len() / 2, samples.len(), true));

    let mut compared_block_count = 0;
    for (scenario, &(first_index, end_index, signals_end_of_stream)) in scenarios.iter().enumerate() {
        if scenario > 0 {
            cpp_decoder.flush();
            rust_decoder.flush();
        }
        for (index, sample) in samples[first_index..end_index].iter().enumerate() {
            let cpp_result = result_category(cpp_decoder.receive_coded_data(sample));
            let rust_result = result_category(rust_decoder.receive_coded_data(sample));
            if cpp_result != rust_result {
                return Err(format!(
                    "scenario {scenario}, sample {}: receiving gave C++ {cpp_result}, Rust {rust_result}",
                    first_index + index
                ));
            }
            let cpp_output = write_available_blocks(cpp_decoder.as_mut());
            let rust_output = write_available_blocks(rust_decoder.as_mut());
            compared_block_count += compare_outputs(&cpp_output, &rust_output, differences)
                .map_err(|error| format!("scenario {scenario}, sample {}: {error}", first_index + index))?;
        }
        if signals_end_of_stream {
            cpp_decoder.signal_end_of_stream();
            rust_decoder.signal_end_of_stream();
            let cpp_output = write_available_blocks(cpp_decoder.as_mut());
            let rust_output = write_available_blocks(rust_decoder.as_mut());
            compared_block_count += compare_outputs(&cpp_output, &rust_output, differences)
                .map_err(|error| format!("scenario {scenario}, end of stream: {error}"))?;
        }
    }
    Ok(compared_block_count)
}

#[test]
#[ignore]
fn cpp_and_rust_media_foundation_audio_decoders_produce_identical_output() {
    let cpp_registration = cpp_media_foundation_registration();
    let mut differences = SampleDifferences::default();
    let mut summary = Vec::new();
    let mut failures = Vec::new();
    for path in media_files() {
        let display = path.display().to_string();
        let Ok(data) = std::fs::read(&path) else {
            continue;
        };
        let stream: Arc<dyn MediaStream> = IncrementallyPopulatedStream::create_from_data(&data);
        let Ok(demuxer) = create_demuxer(&stream) else {
            continue;
        };
        let Ok(tracks) = demuxer.get_tracks_for_type(TrackType::Audio) else {
            continue;
        };
        for track in tracks {
            let samples = samples_of(&demuxer, &track);
            if samples.is_empty() {
                continue;
            }
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                compare_track(&cpp_registration, &track, &samples, &mut differences)
            }));
            match result {
                Ok(Ok(0)) => {}
                Ok(Ok(block_count)) => summary.push(format!(
                    "{display} {}: {block_count} blocks compared",
                    track.parsed_codec().codec_id()
                )),
                Ok(Err(message)) => failures.push(format!("{display}: {message}")),
                Err(_) => failures.push(format!("{display}: panicked")),
            }
        }
    }

    eprintln!("{}", summary.join("\n"));
    eprintln!(
        "{} of {} samples differ, by at most {}",
        differences.differing_sample_count, differences.compared_sample_count, differences.max_absolute_difference
    );
    eprintln!("FAILURES:\n{}", failures.join("\n"));
    assert!(!summary.is_empty());
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    assert_eq!(differences.differing_sample_count, 0);
}
