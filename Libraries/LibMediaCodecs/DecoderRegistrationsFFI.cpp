/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#include <LibMediaCodecs/DecoderRegistrations.h>
#include <LibMediaCodecs/DecoderRegistrationsFFI.h>
#include <LibMediaCodecs/HardwareVideoDecoders.h>

LadybirdMediaVideoDecoderRegistrations ladybird_media_platform_software_video_decoders()
{
    auto decoders = Media::platform_software_video_decoders();
    return { decoders.data(), decoders.size() };
}

LadybirdMediaVideoDecoderRegistrations ladybird_media_hardware_video_decoders()
{
    auto decoders = Media::hardware_video_decoders();
    return { decoders.data(), decoders.size() };
}
