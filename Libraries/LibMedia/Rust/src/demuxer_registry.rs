/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

use crate::codec_id::CodecID;
use crate::container_id::{ContainerID, ContainerMediaType, ContainerMimeType};

pub type SupportsContainerMimeTypeFunction = fn(ContainerMimeType) -> bool;

pub fn isobmff_demuxer_supports_container_mime_type(r#type: ContainerMimeType) -> bool {
    r#type.container_id == ContainerID::ISOBMFF && r#type.media_type != ContainerMediaType::Application
}

pub fn matroska_demuxer_supports_container_mime_type(mime_type: ContainerMimeType) -> bool {
    if mime_type.media_type == ContainerMediaType::Application {
        return false;
    }
    mime_type.container_id == ContainerID::Matroska || mime_type.container_id == ContainerID::WebM
}

pub fn wav_demuxer_supports_container_mime_type(mime_type: ContainerMimeType) -> bool {
    mime_type.container_id == ContainerID::WAV && mime_type.media_type == ContainerMediaType::Audio
}

pub fn flac_demuxer_supports_container_mime_type(mime_type: ContainerMimeType) -> bool {
    mime_type.container_id == ContainerID::FLAC && mime_type.media_type == ContainerMediaType::Audio
}

pub fn ogg_demuxer_supports_container_mime_type(mime_type: ContainerMimeType) -> bool {
    mime_type.container_id == ContainerID::Ogg
}

pub fn mp3_demuxer_supports_container_mime_type(mime_type: ContainerMimeType) -> bool {
    mime_type.container_id == ContainerID::MPEGAudio && mime_type.media_type == ContainerMediaType::Audio
}

pub fn adts_demuxer_supports_container_mime_type(mime_type: ContainerMimeType) -> bool {
    mime_type.container_id == ContainerID::AAC && mime_type.media_type == ContainerMediaType::Audio
}

pub const SUPPORTS_CONTAINER_MIME_TYPE_FUNCTIONS_IN_PRIORITY_ORDER: [SupportsContainerMimeTypeFunction; 7] = [
    isobmff_demuxer_supports_container_mime_type,
    matroska_demuxer_supports_container_mime_type,
    wav_demuxer_supports_container_mime_type,
    flac_demuxer_supports_container_mime_type,
    ogg_demuxer_supports_container_mime_type,
    mp3_demuxer_supports_container_mime_type,
    adts_demuxer_supports_container_mime_type,
];

pub const fn matroska_supports_codec_in_container(container_id: ContainerID, codec_id: CodecID) -> bool {
    if matches!(container_id, ContainerID::WebM) {
        return matches!(
            codec_id,
            CodecID::VP8 | CodecID::VP9 | CodecID::AV1 | CodecID::Vorbis | CodecID::Opus
        );
    }

    if !matches!(container_id, ContainerID::Matroska) {
        return false;
    }

    matches!(
        codec_id,
        CodecID::VP8
            | CodecID::VP9
            | CodecID::H264
            | CodecID::H265
            | CodecID::MP3
            | CodecID::AAC
            | CodecID::AV1
            | CodecID::Theora
            | CodecID::Vorbis
            | CodecID::Opus
            | CodecID::FLAC
            | CodecID::U8
            | CodecID::S16LE
            | CodecID::S24LE
            | CodecID::S32LE
            | CodecID::F32LE
    )
}

pub fn isobmff_supports_codec(codec_id: CodecID) -> bool {
    matches!(
        codec_id,
        CodecID::AV1
            | CodecID::H264
            | CodecID::H265
            | CodecID::VP8
            | CodecID::VP9
            | CodecID::MP3
            | CodecID::AAC
            | CodecID::Opus
            | CodecID::FLAC
    )
}

pub fn is_supported_file_container(mime_type: ContainerMimeType) -> bool {
    SUPPORTS_CONTAINER_MIME_TYPE_FUNCTIONS_IN_PRIORITY_ORDER
        .iter()
        .any(|supports_container_mime_type| supports_container_mime_type(mime_type))
}

#[cfg(test)]
mod tests;
