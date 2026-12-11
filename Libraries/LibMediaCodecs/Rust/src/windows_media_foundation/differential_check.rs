/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

// Decodes every video track of the test media that the C++ Media Foundation video decoder takes with it and with the
// Rust one in lockstep, in software and on the Direct3D 12 device, and compares what they output. It needs the C++
// decoder, so it goes along with it.
//
// cargo test -p libmediadecoders_rust --lib windows_media_foundation::differential_check -- --ignored --nocapture

use crate::direct3d12::d3d12_video_device::{D3D12VideoDevice, create_d3d12_video_device_for_testing};
use crate::ffi::{CppVideoDecoderRegistration, video_decoder_registrations};
use crate::platform_features::initialize_video_decoder_server_features;
use crate::windows_media_foundation::windows_media_foundation_video_decoder::{
    Mode, WindowsMediaFoundationVideoDecoder,
};
use libmedia_rust::codec_parameters::parsed_codec_for_coded_frame;
use libmedia_rust::coded_frame::CodedFrame;
use libmedia_rust::decoder_capabilities::CodecQuery;
use libmedia_rust::decoder_error::{DecoderErrorCategory, DecoderErrorOr};
use libmedia_rust::demuxer::Demuxer;
use libmedia_rust::demuxer_registry::create_demuxer;
use libmedia_rust::incrementally_populated_stream::IncrementallyPopulatedStream;
use libmedia_rust::media_stream::MediaStream;
use libmedia_rust::track::Track;
use libmedia_rust::track_type::TrackType;
use libmedia_rust::video_decoder::{DecodeIntent, VideoDecoder};
use libmedia_rust::video_decoder_registry::VideoDecoderRegistration;
use libmedia_rust::video_frame::VideoFrame;
use std::hash::{DefaultHasher, Hasher};
use std::path::PathBuf;
use std::sync::Arc;
use windows::Win32::Foundation::HANDLE;
use windows::Win32::Graphics::Direct3D12::ID3D12Resource;

unsafe extern "C" {
    fn ladybird_media_platform_software_video_decoders() -> ak::Span<'static, CppVideoDecoderRegistration>;
    fn ladybird_media_hardware_video_decoders() -> ak::Span<'static, CppVideoDecoderRegistration>;
}

const MEDIA_EXTENSIONS: [&str; 6] = ["webm", "mp4", "mkv", "mov", "m4v", "ts"];

// What a frame is compared by. The pixels of a frame in memory are hashed, and a frame on a texture is compared by the
// texture's format and size.
#[derive(Debug, PartialEq)]
struct FrameDigest {
    description: String,
    pixel_digest: Option<(usize, u64)>,
}

type DecoderOutput = Vec<Result<FrameDigest, DecoderErrorCategory>>;

fn cpp_registration(mode: Mode) -> VideoDecoderRegistration {
    let registrations = match mode {
        // SAFETY: The function takes nothing, and the set that it returns lives as long as the process.
        Mode::Software => unsafe { ladybird_media_platform_software_video_decoders() },
        // SAFETY: The function takes nothing, and the set that it returns lives as long as the process.
        Mode::Direct3D12 => unsafe { ladybird_media_hardware_video_decoders() },
    };
    let registrations = video_decoder_registrations(registrations);
    assert!(
        !registrations.is_empty(),
        "LibMediaCodecs registers no C++ decoder for {mode:?}"
    );
    registrations[0]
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

fn texture_description(frame: &VideoFrame) -> String {
    let Some(surface) = frame.surface() else {
        return "no surface".into();
    };
    let Some(device) = D3D12VideoDevice::the() else {
        return "no device".into();
    };
    let mut texture: Option<ID3D12Resource> = None;
    let handle = HANDLE(surface.shared_texture_handle().0.as_raw() as *mut std::ffi::c_void);
    // SAFETY: The device and the handle are alive, and the call writes a reference to the texture it opens.
    if unsafe { device.device().OpenSharedHandle(handle, &raw mut texture) }.is_err() {
        return "unopened texture".into();
    }
    let Some(texture) = texture else {
        return "unopened texture".into();
    };
    // SAFETY: The texture is alive.
    let description = unsafe { texture.GetDesc() };
    format!(
        "texture {:?} {}x{} surface {:?} {}",
        description.Format,
        description.Width,
        description.Height,
        surface.size(),
        surface.describe_format()
    )
}

fn digest_of(frame: &VideoFrame) -> FrameDigest {
    let mut description = format!(
        "{:?} {:?} {:?} {} {:?} {:?} {:?}",
        frame.timestamp(),
        frame.duration(),
        frame.size(),
        frame.bit_depth(),
        frame.subsampling(),
        frame.color_metadata(),
        frame.alpha_type()
    );
    if frame.surface().is_some() {
        description.push(' ');
        description.push_str(&texture_description(frame));
        return FrameDigest {
            description,
            pixel_digest: None,
        };
    }
    let layout = frame.plane_layout_in_buffer().unwrap();
    let mapping = frame.pixel_buffer().unwrap().map_read_only().unwrap();
    let mut pixels = vec![0u8; layout.total_byte_count];
    mapping.copy_to(0, &mut pixels).unwrap();
    let mut hasher = DefaultHasher::new();
    hasher.write(&pixels);
    FrameDigest {
        description,
        pixel_digest: Some((pixels.len(), hasher.finish())),
    }
}

// Takes every frame that the decoder hands out until it asks for more input or ends, waiting for the decodes that are
// still being completed, so that both decoders are compared at the same point whichever thread completes them.
fn take_available_frames(decoder: &mut dyn VideoDecoder, track: &Track) -> DecoderOutput {
    let mut outputs = Vec::new();
    loop {
        match decoder.take_next_output(&track.video_data().color_metadata, None) {
            Ok(frame) => outputs.push(Ok(digest_of(&frame))),
            Err(error)
                if error.category() == DecoderErrorCategory::NeedsMoreInput && decoder.has_any_decode_in_progress() =>
            {
                std::thread::yield_now();
            }
            Err(error) => {
                outputs.push(Err(error.category()));
                return outputs;
            }
        }
    }
}

fn compare_outputs(cpp_output: &DecoderOutput, rust_output: &DecoderOutput) -> Result<usize, String> {
    if cpp_output.len() != rust_output.len() {
        return Err(format!(
            "C++ output {} frames, Rust {}",
            cpp_output.len().saturating_sub(1),
            rust_output.len().saturating_sub(1)
        ));
    }
    for (index, (cpp_frame, rust_frame)) in cpp_output.iter().zip(rust_output).enumerate() {
        if cpp_frame != rust_frame {
            return Err(format!("frame {index}: C++ {cpp_frame:?}, Rust {rust_frame:?}"));
        }
    }
    Ok(cpp_output.len().saturating_sub(1))
}

// Returns the number of frames compared.
fn compare_track(
    cpp_registration: &VideoDecoderRegistration,
    mode: Mode,
    track: &Track,
    samples: &[CodedFrame],
) -> Result<usize, String> {
    let first_sample = &samples[0];
    let codec = parsed_codec_for_coded_frame(first_sample, track.parsed_codec());
    let cpp_capabilities = cpp_registration.capabilities(&CodecQuery::new(&codec));
    let rust_capabilities = WindowsMediaFoundationVideoDecoder::capabilities(&codec, mode);
    if cpp_capabilities != rust_capabilities {
        return Err(format!(
            "capabilities differ: C++ {cpp_capabilities:?}, Rust {rust_capabilities:?}"
        ));
    }
    if cpp_capabilities.is_none() {
        return Ok(0);
    }

    let configuration = first_sample.new_codec_configuration().unwrap_or(&[]);
    let cpp_decoder = cpp_registration.create(first_sample.codec_id(), configuration);
    let rust_decoder = WindowsMediaFoundationVideoDecoder::try_create(first_sample.codec_id(), configuration, mode);
    let (mut cpp_decoder, mut rust_decoder) = match (cpp_decoder, rust_decoder) {
        (Ok(cpp_decoder), Ok(rust_decoder)) => (cpp_decoder, Box::new(rust_decoder) as Box<dyn VideoDecoder>),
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

    // Each scenario flushes both decoders, then decodes from its first sample, which is a keyframe. The second one stops
    // early, so that the next flush comes with output withheld, and the last one decodes its first samples as
    // references only.
    let later_keyframe = samples
        .iter()
        .enumerate()
        .skip(samples.len() / 2)
        .find(|(_, sample)| sample.is_keyframe())
        .map_or(0, |(index, _)| index);
    let scenarios = [
        (0, samples.len(), true, 0),
        (0, samples.len().min(5), false, 0),
        (later_keyframe, samples.len(), true, 0),
        (0, samples.len(), true, 3),
    ];

    let mut compared_frame_count = 0;
    for (scenario, &(first_index, end_index, signals_end_of_stream, reference_count)) in scenarios.iter().enumerate() {
        if scenario > 0 {
            cpp_decoder.flush();
            rust_decoder.flush();
        }
        for (index, sample) in samples[first_index..end_index].iter().enumerate() {
            let intent = if index < reference_count {
                DecodeIntent::Reference
            } else {
                DecodeIntent::Output
            };
            let cpp_result = result_category(cpp_decoder.receive_coded_data(sample, intent));
            let rust_result = result_category(rust_decoder.receive_coded_data(sample, intent));
            if cpp_result != rust_result {
                return Err(format!(
                    "scenario {scenario}, sample {}: receiving gave C++ {cpp_result}, Rust {rust_result}",
                    first_index + index
                ));
            }
            let cpp_output = take_available_frames(cpp_decoder.as_mut(), track);
            let rust_output = take_available_frames(rust_decoder.as_mut(), track);
            compared_frame_count += compare_outputs(&cpp_output, &rust_output)
                .map_err(|error| format!("scenario {scenario}, sample {}: {error}", first_index + index))?;
        }
        if signals_end_of_stream {
            cpp_decoder.signal_end_of_stream();
            rust_decoder.signal_end_of_stream();
            let cpp_output = take_available_frames(cpp_decoder.as_mut(), track);
            let rust_output = take_available_frames(rust_decoder.as_mut(), track);
            compared_frame_count += compare_outputs(&cpp_output, &rust_output)
                .map_err(|error| format!("scenario {scenario}, end of stream: {error}"))?;
        }
    }
    Ok(compared_frame_count)
}

fn compare_every_track(mode: Mode) {
    let cpp_registration = cpp_registration(mode);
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
        let Ok(tracks) = demuxer.get_tracks_for_type(TrackType::Video) else {
            continue;
        };
        for track in tracks {
            let samples = samples_of(&demuxer, &track);
            if samples.is_empty() {
                continue;
            }
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                compare_track(&cpp_registration, mode, &track, &samples)
            }));
            match result {
                Ok(Ok(0)) => {}
                Ok(Ok(frame_count)) => summary.push(format!(
                    "{display} {}: {frame_count} frames compared",
                    track.parsed_codec().codec_id()
                )),
                Ok(Err(message)) => failures.push(format!("{display}: {message}")),
                Err(_) => failures.push(format!("{display}: panicked")),
            }
        }
    }

    eprintln!("{mode:?}:\n{}", summary.join("\n"));
    eprintln!("FAILURES:\n{}", failures.join("\n"));
    assert!(!summary.is_empty());
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
#[ignore]
fn cpp_and_rust_media_foundation_software_video_decoders_produce_identical_output() {
    compare_every_track(Mode::Software);
}

#[test]
#[ignore]
fn cpp_and_rust_media_foundation_direct3d12_video_decoders_produce_identical_output() {
    initialize_video_decoder_server_features(
        "d3d12_video,d3d12_video.media_foundation,d3d12_video.media_foundation.h264,d3d12_video.media_foundation.h265,\
         d3d12_video.bundled_ffmpeg,d3d12_video.bundled_ffmpeg.vp9,d3d12_video.bundled_ffmpeg.av1",
    );
    assert!(create_d3d12_video_device_for_testing());
    compare_every_track(Mode::Direct3D12);
}
