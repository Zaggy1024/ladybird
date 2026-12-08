/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

use super::*;
use libmedia_rust::demuxer_registry::SUPPORTS_CONTAINER_MIME_TYPE_FUNCTIONS_IN_PRIORITY_ORDER;

mod buffered_ranges;
mod codec_parameters;

const fn mime_type(container_id: ContainerID, media_type: ContainerMediaType) -> ContainerMimeType {
    ContainerMimeType {
        container_id,
        media_type,
    }
}

#[test]
fn supported_file_container_codecs() {
    assert!(is_codec_supported_in_file_container(
        mime_type(ContainerID::ISOBMFF, ContainerMediaType::Video),
        CodecID::H264
    ));
    assert!(is_codec_supported_in_file_container(
        mime_type(ContainerID::ISOBMFF, ContainerMediaType::Video),
        CodecID::AAC
    ));
    assert!(!is_codec_supported_in_file_container(
        mime_type(ContainerID::ISOBMFF, ContainerMediaType::Video),
        CodecID::Theora
    ));

    assert!(is_codec_supported_in_file_container(
        mime_type(ContainerID::WebM, ContainerMediaType::Video),
        CodecID::VP9
    ));
    assert!(is_codec_supported_in_file_container(
        mime_type(ContainerID::WebM, ContainerMediaType::Video),
        CodecID::Opus
    ));
    assert!(!is_codec_supported_in_file_container(
        mime_type(ContainerID::WebM, ContainerMediaType::Video),
        CodecID::H264
    ));
    assert!(!is_codec_supported_in_file_container(
        mime_type(ContainerID::WebM, ContainerMediaType::Audio),
        CodecID::VP9
    ));

    assert!(is_codec_supported_in_file_container(
        mime_type(ContainerID::Matroska, ContainerMediaType::Video),
        CodecID::H264
    ));
    assert!(is_codec_supported_in_file_container(
        mime_type(ContainerID::Matroska, ContainerMediaType::Video),
        CodecID::AAC
    ));
    assert!(is_codec_supported_in_file_container(
        mime_type(ContainerID::Matroska, ContainerMediaType::Audio),
        CodecID::FLAC
    ));

    assert!(is_codec_supported_in_file_container(
        mime_type(ContainerID::Ogg, ContainerMediaType::Video),
        CodecID::Theora
    ));
    assert!(is_codec_supported_in_file_container(
        mime_type(ContainerID::Ogg, ContainerMediaType::Audio),
        CodecID::Vorbis
    ));
    assert!(is_codec_supported_in_file_container(
        mime_type(ContainerID::Ogg, ContainerMediaType::Application),
        CodecID::Opus
    ));
    assert!(!is_codec_supported_in_file_container(
        mime_type(ContainerID::Ogg, ContainerMediaType::Video),
        CodecID::H264
    ));

    assert!(is_codec_supported_in_file_container(
        mime_type(ContainerID::MPEGAudio, ContainerMediaType::Audio),
        CodecID::MP3
    ));
    assert!(!is_codec_supported_in_file_container(
        mime_type(ContainerID::MPEGAudio, ContainerMediaType::Audio),
        CodecID::AAC
    ));
    assert!(is_codec_supported_in_file_container(
        mime_type(ContainerID::FLAC, ContainerMediaType::Audio),
        CodecID::FLAC
    ));
    assert!(is_codec_supported_in_file_container(
        mime_type(ContainerID::WAV, ContainerMediaType::Audio),
        CodecID::S16LE
    ));
    assert!(is_codec_supported_in_file_container(
        mime_type(ContainerID::WAV, ContainerMediaType::Audio),
        CodecID::MuLaw
    ));
}

#[test]
fn registrations_follow_the_shared_container_priority_order() {
    let container_ids = [
        ContainerID::ISOBMFF,
        ContainerID::Matroska,
        ContainerID::WebM,
        ContainerID::Ogg,
        ContainerID::MPEGAudio,
        ContainerID::AAC,
        ContainerID::FLAC,
        ContainerID::WAV,
    ];
    let media_types = [
        ContainerMediaType::Audio,
        ContainerMediaType::Video,
        ContainerMediaType::Application,
    ];
    assert_eq!(
        DEMUXERS_IN_PRIORITY_ORDER.len(),
        SUPPORTS_CONTAINER_MIME_TYPE_FUNCTIONS_IN_PRIORITY_ORDER.len()
    );
    for (registration, shared_function) in DEMUXERS_IN_PRIORITY_ORDER
        .iter()
        .zip(SUPPORTS_CONTAINER_MIME_TYPE_FUNCTIONS_IN_PRIORITY_ORDER)
    {
        for container_id in container_ids {
            for media_type in media_types {
                let mime_type = mime_type(container_id, media_type);
                assert_eq!(
                    (registration.supports_container_mime_type)(mime_type),
                    shared_function(mime_type)
                );
            }
        }
    }
}
