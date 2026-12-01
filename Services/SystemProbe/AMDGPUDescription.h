/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#pragma once

#include <AK/Optional.h>
#include <AK/Types.h>
#include <LibGfx/DrmRenderNode.h>

// Empty unless the render node belongs to a GPU driven by amdgpu.
Optional<u32> describe_amd_vcn_firmware_version(Gfx::DrmRenderNode);
