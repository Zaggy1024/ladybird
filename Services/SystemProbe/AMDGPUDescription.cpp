/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#include <LibCore/File.h>
#include <SystemProbe/AMDGPUDescription.h>

Optional<u32> describe_amd_vcn_firmware_version(Gfx::DrmRenderNode render_node)
{
    // amdgpu writes the version as 0x followed by eight hex digits and a newline.
    auto path = ByteString::formatted("/sys/dev/char/{}/device/fw_version/vcn_fw_version", render_node.to_byte_string());
    auto file = Core::File::open(path, Core::File::OpenMode::Read);
    if (file.is_error())
        return {};
    auto contents = file.value()->read_until_eof();
    if (contents.is_error())
        return {};
    auto version = StringView { contents.value() }.trim_whitespace();
    if (!version.starts_with("0x"sv))
        return {};
    return version.substring_view(2).to_number<u32>(TrimWhitespace::No, 16);
}
