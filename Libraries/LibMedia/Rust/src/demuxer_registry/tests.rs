/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

use super::*;

const fn mime_type(container_id: ContainerID, media_type: ContainerMediaType) -> ContainerMimeType {
    ContainerMimeType {
        container_id,
        media_type,
    }
}

#[test]
fn supported_file_containers() {
    for container in [
        mime_type(ContainerID::ISOBMFF, ContainerMediaType::Audio),
        mime_type(ContainerID::ISOBMFF, ContainerMediaType::Video),
        mime_type(ContainerID::Matroska, ContainerMediaType::Audio),
        mime_type(ContainerID::Matroska, ContainerMediaType::Video),
        mime_type(ContainerID::WebM, ContainerMediaType::Audio),
        mime_type(ContainerID::WebM, ContainerMediaType::Video),
        mime_type(ContainerID::Ogg, ContainerMediaType::Audio),
        mime_type(ContainerID::Ogg, ContainerMediaType::Video),
        mime_type(ContainerID::Ogg, ContainerMediaType::Application),
        mime_type(ContainerID::MPEGAudio, ContainerMediaType::Audio),
        mime_type(ContainerID::FLAC, ContainerMediaType::Audio),
        mime_type(ContainerID::WAV, ContainerMediaType::Audio),
    ] {
        assert!(is_supported_file_container(container));
    }

    assert!(!is_supported_file_container(mime_type(
        ContainerID::ISOBMFF,
        ContainerMediaType::Application
    )));
    assert!(!is_supported_file_container(mime_type(
        ContainerID::Matroska,
        ContainerMediaType::Application
    )));
    assert!(!is_supported_file_container(mime_type(
        ContainerID::WAV,
        ContainerMediaType::Video
    )));
}
