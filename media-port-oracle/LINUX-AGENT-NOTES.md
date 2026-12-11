# Linux agent notes: what the Rust port changed on Linux without building it

## Next round (2026-12-12, latest): the Linux fixups integrated, and the C++ Vulkan decoder stack deleted

The three commits of `origin/libmedia-rust-port-linux-fixups` were integrated by content (see
LINUX-FIXES-EVALUATION.md and the end of FINAL-PASS-QUEUE.md for the owner's decisions), and the C++ decoder stack that
only `TestVulkanVideoFrameAlpha` kept alive is gone. Every hash in these notes was remapped by commit title after the
history rewrite. Nothing here was compiled or run on Linux: the Rust was type-checked for `x86_64-unknown-linux-gnu`
and `x86_64-pc-windows-msvc` at the tip (`cargo check` and `cargo clippy`, `--all-targets`, `-Dwarnings`, plain and with
`--cfg cpp_media_libraries`, for `libcore_rust`, `libmediadecoders_rust`, `mediaserver_service`,
`videodecoderserver_service`, `libmediaclient_rust`, `libmedia_test_demuxer`: zero diagnostics). The Linux-only C++ was
edited by hand and only checked by reading it.

| Commit | What |
|---|---|
| `Meta: Keep Rust's mangled symbols out of ELF dynamic symbol tables` (first commit of the branch) | The Linux agent's 9df6f5d5d26, plus: `-Csymbol-mangling-version=v0` in `RUSTC_TARGET_FLAGS` (every crate build, binary and test target, and `Tests/CMakeLists.txt`'s Rust test environment); a plain CMake comment instead of `NB:`; the linter docstring and `TestRustCrateCopies.cpp`'s header no longer say that Linux binds every copy to one. The condition stays `(LINUX OR BSD) AND BUILD_SHARED_LIBS`: Android forces `BUILD_SHARED_LIBS` off (top-level `CMakeLists.txt`), so `CMAKE_EXECUTABLE_FORMAT STREQUAL "ELF"` would add nothing today. |
| `LibMediaCodecs: Load each FFmpeg library at most once` (just before `MediaServer: Port the decoder registries and decoder glue to Rust`) | The Linux agent's 12a73725f8e for `SystemFFmpeg::load()`, and the same `call_once` for `load_bundled_ffmpeg()`. Both are upstream code, so this is its own commit, placed before the first commit whose Rust tests call `load_bundled_ffmpeg()` from parallel threads. A failed bundled load is not retried; a later call returns "Could not load the bundled FFmpeg". |
| `MediaServer: Decode video with FFmpeg from Rust` (folded) and `LibMediaCodecs+MediaServer: Move the shared decoders into a crate` (folded) | Replaces cda5ab7bd7a. CMake passes `LADYBIRD_BUNDLED_LIBAVCODEC=${LADYBIRD_BUNDLED_AVCODEC_SONAME}` to the test target (MediaServer's, then `libmediadecoders_rust`'s); `system_ffmpeg.rs`'s `load_bundled_library()` loads exactly that name and panics if the load fails; it skips only when the variable is unset or empty. |
| `LibCore: Add event loop handles and AnonymousBuffer to the Rust crate` (folded, message extended) | ThreadBound comments trimmed; the teardown rationale moved to the commit message. |
| `Tests: Decode TestVulkanVideoFrameAlpha's frame with the Rust decoder` | New `Tests/LibMedia/RustDemuxer/src/vulkan_decoded_frame.rs` (Linux only): `ladybird_media_test_decode_first_video_frame_with_vulkan(data, size, LadybirdMediaVideoFrameView*, error context, write_error)` decodes the first frame of the preferred video track with `FFmpegVulkanVideoDecoder::try_create`, writes the Compositor's view of it, and returns the Arc'd frame, which `ladybird_media_test_video_frame_release()` releases. The test attaches the frame's luma to the frame as alpha by editing a copy of the view (`has_alpha_type`, `alpha_type`, `has_attached_alpha`, `attached_alpha_bit_depth = bit_depth`, `attached_alpha_pixels = pixels`), which is what `with_alpha_from(*frame, type)` produced before. |
| `LibMediaCodecs: Remove the C++ Vulkan video decoder` | `FFmpegVulkanVideoDecoderImplementation.h` and the C++ decoder class, `Backend`, `vulkan_video_decoder_backend_for_*`, `FFmpegVulkanVideoDecoder::{capabilities,try_create}` and their lookups go, as `3eaf1f5b6fb` (`LibMediaCodecs: Remove the C++ VA-API video decoder`) did for VA-API. Kept: the session, `VulkanHardwareDecoderBackend`, `vulkan_hardware_decoder_backend*`, `vulkan_video_device_decodes`, `has_vulkan_decoder_for_system_ffmpeg()` (SystemProbe). |
| `LibMediaCodecs: Remove the C++ FFmpeg hardware video decoder` | The class, `HardwareFrameContents`, `VideoFramesAwaitingOutput` (and its C++ test in `TestCodecConfigurations.cpp`; the Rust twin of the same name stays), `DecodeCompletionQueue.h`, `VideoSurfaceCache.h`, `FFmpegHardwareVideoDecoderBackend.h`. `FFmpegHardwareVideoDecoder.{h,cpp}` keep `hardware_capable_decoder`, `frames_context_of`, `bit_depth_of`, `library_matches_these_headers` and `shared_device_context`, still compiled into the main library and every `LibMediaCodecsForLibAVCodec<major>`. Also compiled on Windows (D3D12VA session). |
| `LibMediaCodecs: Remove the C interface onto C++ video decoders` | `DecoderFFI.{h,cpp}` lose the registration and `ladybird_media_video_decoder_*` functions, `LadybirdMediaDecoderCapabilities`, `LadybirdMediaVideoSurface`, `LadybirdMediaVideoFrame`, `LadybirdMediaDecodeCompletedCallback`; `VideoDecoderRegistry.h` is deleted (and its include in `VideoDecoderServer.ipc`). Rust `ffi.rs` loses `CppVideoDecoderHandle`, `CppVideoDecoderRegistration`, `video_decoder_registrations()` and the frame/surface conversion. `LadybirdMediaDmaBufPlane` stays (the hardware shim uses it). This part builds and runs on macOS. |

### What to build and run

- The whole build with `USE_VAAPI` and `USE_VULKAN_DMABUF_IMAGES` on and the system FFmpeg header majors present (every
  `LibMediaCodecsForLibAVCodec<major>` compiles `FFmpegHardwareVideoDecoder.cpp`, `FFmpegHardwareDecoderSession.cpp`
  and `FFmpegVulkanVideoDecoderImplementation.cpp`). Also once with `BUILD_SHARED_LIBS=OFF`, and once with GCC/ld.bfd
  if available: the version script and `--exclude-libs` interact per linker.
- `readelf --dyn-syms -W Build/release/lib/liblagom-*.so | grep ' _R'` must print nothing; `nm -D` of a crate-linking
  library must still show its `#[no_mangle]` entry points (e.g. `ladybird_gfx_register_rust_crate_copy` in
  `liblagom-gfx.so`).
- `ctest` (TestRustCrateCopies included), `libmediadecoders_rust-test` (check in the output that
  `decodes_through_the_loaded_library` ran rather than skipped: run it with `-- --nocapture`), `mediaserver_service-test`,
  `videodecoderserver_service-test`, `./Meta/ladybird.py run test-web -f media`.
- `TestCompositor` on a machine with a Vulkan video device: `frames_with_alpha_attached_in_a_surface_are_drawn_premultiplied_once`
  must draw `{65, 65, 65, 128}` and `{128, 128, 128, 128}` as before. It needs a system libavcodec that decodes HEVC through
  Vulkan (the test enables only the system FFmpeg's H.265 feature).

### Where I was unsure

- The test crate declares its own copy of `LadybirdMediaVideoFrameView` (Linux layout, with the size and offset
  asserts of `RustVideoFrame.h`), rather than handing the frame to the Compositor crate: the two staticlibs have separate
  copies of `libmedia_rust`, so a `VideoFrame` from one must not be read through the other.
- The view writes `dma_buf_object_count`/`dma_buf_plane_count` without `min(4)`; `LinuxDmaBufHandle` never holds more
  than four.
- The test crate's export drops the decoder before the frame, as the C++ test did; the frame keeps its surface and
  decoded contents alive by itself.
- `FFmpegHardwareVideoDecoder.h` now holds only helpers but keeps its name, and still includes `VideoFramePool.h` and
  `VideoSurface.h` in case the sessions relied on them transitively.
- `TestCompositor` still links `LibMedia`, which the test no longer needs.
- The C++ `VideoDecoder.h` (the interface) stays: `Tests/LibMedia/TestMediaCommon.h` and `VideoDecoderServer.ipc` still
  include it, and it carries `DecodeIntent`.
- The bundled-FFmpeg test loads the library by its bare soname, which glibc resolves to the copy that
  `load_bundled_ffmpeg()` already loaded (matched by `DT_SONAME`); it is not joined to `LADYBIRD_LIBRARY_DIRECTORY`,
  because the bundled FFmpeg lives in `vcpkg_installed/<triplet>/lib`, not in the build's library directory.

## Next round (2026-12-11): VA-API and Vulkan in Rust (S8), and the deletions after them

Commits on top of `08eaeda47ed` (the previous notes commit). The two `fixup!`s are not autosquashed. Nothing in this
round was compiled for Linux: the Rust was type-checked for `x86_64-unknown-linux-gnu` and `x86_64-pc-windows-msvc` at
every commit that changes Rust (`cargo check` and `cargo clippy`, `--all-targets`, `-Dwarnings`, plain and with
`--cfg cpp_media_libraries`, for `libmediadecoders_rust` (also `--no-default-features`), `mediaserver_service`,
`videodecoderserver_service`, `libmediaclient_rust`, `libcore_rust`, `libaudio_rust`: zero diagnostics, 56 of 56 runs
clean at each). The C++ was syntax-checked on macOS with the build's warning flags and `-DUSE_VULKAN=1
-DUSE_VULKAN_DMABUF_IMAGES=1 -DUSE_VAAPI=1`, against the bundled FFmpeg headers (libavcodec 63), Homebrew's Vulkan
headers 1.4.357, libva headers from Firefox's tree, libdrm's `drm_fourcc.h`, a stub `va/va_drm.h` and a stub
`SystemFFmpegHeaderMajors.h` (`F(61) F(62)`); the per-major build was imitated with
`-DLADYBIRD_SYSTEM_FFMPEG_NAMESPACE=AVCodec63` against the same headers, and the `AK_OS_LINUX` branches by adding
`-DAK_OS_LINUX` (which then only trips over `VideoSurface.h` defining both platforms' members). The only errors left
were Linux-only members of the C++ `VideoSurface` (`create_from_dma_buf`, `dma_buf`), which exist on Linux. No other
FFmpeg major's headers were available, so nothing was checked against libavcodec 60-62.

| Commit | Stage | What |
|---|---|---|
| `015b11802ad` | Task 0 | `fixup!` of "LibCore: Add event loop handles and AnonymousBuffer to the Rust crate": `CoreEventLoop::current()` and the test `ManuallyPumpedEventLoop` take their thread from `current_thread()`, so the per-thread marker is set on any thread a `ThreadBound::new_for` value can be bound to. New test `a_value_bound_to_a_thread_that_only_obtained_its_loop_handle_is_dropped_on_that_thread` (fails without the fix, passes with it, on macOS). |
| `6d907dc1fd7` | Task 0 | `fixup!` of "LibAudio+MediaServer: Report a lost output once its callback returned": the pair of callbacks in `RemotePlaybackStream::drop` is a named struct `OwnerCallbacks`. |
| `b24a331d538` | S8 VA-API | C++: VA-API session + backend in `FFmpegVAAPIVideoDecoderImplementation.cpp` (per major), backend lookup `vaapi_hardware_decoder_backend(library)` in `FFmpegVAAPIVideoDecoder.cpp` dispatching the system major exactly as `backend_for_system_ffmpeg()` did, `DmaBuf` surface kind in the shim, `ladybird_media_vaapi_display_{exists,decodes_profile,create_for_testing}`, `VAAPIDisplay::decodes_profile(LadybirdMediaVAAPIProfile, bit depth)`. CMake: `FFmpegHardwareDecoderShim.cpp` now in `WIN32 OR (LINUX AND NOT ANDROID)`, `FFmpegHardwareDecoderSession.cpp` in the `USE_VULKAN_DMABUF_IMAGES` list and in every `LibMediaCodecsForLibAVCodec<major>`. Rust: the shim's surface struct widened (layout change, also on Windows). |
| `c3b458376ef` | S8 VA-API | Rust: `vaapi/vaapi_display.rs` (profile mapping from the Rust parsers, 1:1 with the C++ `profile_for`), `ffmpeg/ffmpeg_vaapi_video_decoder.rs` (policy), `ffmpeg_vaapi_video_decoder/tests.rs` (12 twins of `TestFFmpegVAAPIDecode`), dma-buf surfaces taken over from the shim, `expect_scene_peaks_of_every_frame` in the harness; the shim bindings, the hardware decoder, `video_surface_budget`, `platform_features` and the harness are now built on Linux. Not registered. |
| `046df296dbb` | S8 VA-API | Registers the Rust VA-API decoder in `hardware_video_decoders()` (Linux). Differential check + test-only `ladybird_media_hardware_video_decoders()` (this commit only). |
| `3eaf1f5b6fb` | S8 VA-API | Deletes the C++ VA-API decoder class, its old backend lookups, `FFmpegVAAPIVideoDecoder::{capabilities,try_create}`, its registration, `VAAPIDisplay::decodes(ParsedCodec)` and `profile_for`, `TestFFmpegVAAPIDecode.cpp`, the differential check and the test-only C function. `FFmpegVAAPIVideoDecoder::has_vaapi_decoder_for_system_ffmpeg()` (SystemProbe) stays, now over the session backend. |
| `08539672865` | S8 Vulkan | C++: Vulkan session + backend in `FFmpegVulkanVideoDecoderImplementation.cpp` (per major), `vulkan_hardware_decoder_backend(library)`, `vulkan_video_device_decodes(codec, profile, bit depth, libavcodec version, checks export)` (bundled build of that file only), `ladybird_media_vulkan_video_device_{exists,decodes,create_for_testing}`. The shim's completed frame gains `copy` + `copy_surface` (layout change, also on Windows: 24 -> 152 bytes). Rust: bindings of that, and `FFmpegHardwareVideoDecoder` holds a copy in place of the frame. |
| `71571fea3f5` | S8 Vulkan | Rust: `vulkan/vulkan_video_device.rs`, `ffmpeg/ffmpeg_vulkan_video_decoder.rs` (profile/bit depth from the Rust parsers, 1:1 with the C++ switch), `ffmpeg_vulkan_video_decoder/tests.rs` (8 twins of `TestFFmpegVulkanDecode`); `video_surface_from_dma_buf` shared with VA-API. Not registered. |
| `ac52d762f74` | S8 Vulkan | Registers the Rust Vulkan decoder after the Rust VA-API one. Differential check + test-only C function (this commit only). |
| `8e5b0c70d73` | S8 Vulkan | Stops registering the C++ Vulkan decoder (LibMediaCodecs' hardware list is now empty everywhere), deletes `TestFFmpegVulkanDecode.cpp`, the differential check and the test-only C function. The C++ Vulkan decoder class is NOT deleted: `Tests/Compositor/TestVulkanVideoFrameAlpha.cpp` decodes its frame through `FFmpegVulkanVideoDecoder::try_create`. |
| `fef5bbf6ab8` | Task 3 | Deletes `Tests/LibMedia/HardwareDecodeTestHarness.h` and `BitstreamReadingVideoDecoder.h` (no includers left). |
| `018bca26e36` | Task 3 | Deletes `HardwareVideoDecoders.{h,cpp}`, `DecoderRegistrations.{h,cpp}`, `DecoderRegistrationsFFI.{h,cpp}`; `video_decoder_server_initialize(mach_server_name, host_software_decoders)` loses its C++ decoders parameter (main.cpp and `Services/VideoDecoderServer/Rust/src/entry.rs`); the MediaServer uses the crate's `platform_software_video_decoders()` directly; `there_are_no_platform_software_video_decoders` (tested the C++ set) is gone. |
| `7ac40d2eab6` | Task 3 | Windows only: LibMediaCodecs no longer links `mfplat`/`mfuuid` or delay-loads `ole32` (see the Windows notes). |
| `9cb2fb1b4f2` | Task 3 | Deletes `H265::BaseLayerRestriction::restricted_frame` (and `restricted_frame_data`, `m_nal_unit_length_size`); the C++ test `h265_streams_are_only_copied_to_restrict_them_where_they_declare_more_layers` keeps its configuration checks (the Rust twin of the same name still checks frames). |

### What to build and run, per commit

Configure with `USE_VAAPI` and `USE_VULKAN_DMABUF_IMAGES` on and the system FFmpeg header majors downloaded (so every
`LibMediaCodecsForLibAVCodec<major>` builds). The unit tests below need `LADYBIRD_BUILD_DIRECTORY=$PWD/Build/release`.

- `b24a331d538`: the build, all per-major object libraries included (the session file is new in them). Watch for:
  the `static_assert`s in `FFmpegHardwareDecoderShim.cpp` (surface 120 bytes), `VAAPIDisplay.h`'s opaque
  `enum class LadybirdMediaVAAPIProfile : u8;` declaration against the full one in the shim header, the explicit
  specializations `vaapi_hardware_decoder_backend_for_library<major>` (declared in `FFmpegVAAPIVideoDecoder.cpp`, defined
  in each per-major object), `-Wunused-function` on `create_on_first_capable_vulkan_device` in a build without
  `USE_VAAPI`, and SystemProbe still compiling (`FFmpegVAAPIVideoDecoder.h` and `FFmpegVulkanVideoDecoder.h` now include
  `FFmpegHardwareDecoderShim.h`, hence `DecoderFFI.h` and `LibAudio/ChannelMap.h`). Also a Linux build without Vulkan
  (`USE_VULKAN_DMABUF_IMAGES` off): the shim is compiled there and its device functions return false.
- `c3b458376ef` (and every later commit):

      cargo test --locked --offline -p libmediadecoders_rust --lib ffmpeg_vaapi_video_decoder -- --nocapture

  Twins, same names as `TestFFmpegVAAPIDecode`: `vp9_frames_are_exported`, `av1_frames_are_exported`,
  `h264_frames_are_exported`, `h265_10_bit_frames_are_exported`, `vp9_keyframe_size_change_continues_in_a_new_codec_context`,
  `h264_size_change_keeps_reordered_frames`, `h265_size_change_keeps_reordered_frames`,
  `vp9_inter_frame_size_change_needs_another_decoder`, `av1_sequence_with_larger_frames_continues_in_a_new_codec_context`,
  `frames_carry_the_high_dynamic_range_metadata_in_their_bitstream`, `h265_frames_carry_their_own_hdr10_plus_scene_peaks`,
  `h265_frames_carry_their_own_dolby_vision_scene_peaks`. They skip where the C++ ones did (no display, `NotImplemented`
  before the first frame, or a driver that cannot export). The factory sets the features, loads the system FFmpeg, creates
  the display through `ladybird_media_vaapi_display_create_for_testing()` (first Vulkan device with a render node, Vulkan
  1.1, as the C++ test did) and loads the bundled FFmpeg. Compare with `TestLibMedia`'s `TestFFmpegVAAPIDecode` at this
  commit (it still exists). If tests on one display misbehave in parallel, rerun with `-- --test-threads=1`.
- `046df296dbb` only:

      cargo test --locked --offline -p libmediadecoders_rust --lib ffmpeg_vaapi_video_decoder::differential_check -- --ignored --nocapture

  `cpp_and_rust_vaapi_video_decoders_produce_identical_output`: the C++ decoder is the first of
  `ladybird_media_hardware_video_decoders()` (VA-API, then Vulkan, on a `USE_VAAPI` build; with VA-API off the check
  would compare against Vulkan, so run it on a VA-API build only). Compares capabilities, creation, name, each sample's
  result, and every frame's timing, size, bit depth, metadata and dma-buf size, format+modifier, object count and planes,
  over the four scenarios of the D3D12VA check. Surface ids are random and not compared.
- `08539672865`: the build (as above). Watch `FFmpegVulkanVideoDecoderImplementation.cpp` in every per-major object:
  the session uses `VulkanExportableImagePool`, `IPC::File::clone()`, `LIBAVCODEC_VERSION_MAJOR`, and the explicit
  specializations `vulkan_hardware_decoder_backend_for_library<major>`; `vulkan_video_device_decodes` is compiled only in
  the bundled build of the file (`#else` branch of `LADYBIRD_SYSTEM_FFMPEG_NAMESPACE`).
- `71571fea3f5` (and later):

      cargo test --locked --offline -p libmediadecoders_rust --lib ffmpeg_vulkan_video_decoder -- --nocapture

  Twins of `TestFFmpegVulkanDecode`: `vp9_keyframe_size_change_continues_in_a_new_codec_context`,
  `h264_size_change_keeps_reordered_frames`, `h265_size_change_keeps_reordered_frames`,
  `vp9_inter_frame_size_change_needs_another_decoder`, `av1_sequence_with_larger_frames_continues_in_a_new_codec_context`,
  `frames_carry_the_high_dynamic_range_metadata_in_their_bitstream`, `h265_frames_carry_their_own_hdr10_plus_scene_peaks`,
  `h265_frames_carry_their_own_dolby_vision_scene_peaks`. Device via `ladybird_media_vulkan_video_device_create_for_testing()`
  (first device `VulkanVideoDevice::create_for_process` accepts, Vulkan 1.3). Run on a machine/driver where the copy path
  is taken too (direct export off: drop `vulkan_video.bundled_ffmpeg.direct_export` from the features in the test, or a
  libavcodec below 63), since the copy path is the one with the new shim output.
- `ac52d762f74` only:

      cargo test --locked --offline -p libmediadecoders_rust --lib ffmpeg_vulkan_video_decoder::differential_check -- --ignored --nocapture

  `cpp_and_rust_vulkan_video_decoders_produce_identical_output` (the C++ list is Vulkan only by then). Run it once with
  direct export and once without (edit the feature string), so both output paths are compared.
- `018bca26e36`: `videodecoderserver_service-test`, `mediaserver_service-test`, and ladybird-video starting and serving
  decoders (the C ABI of `video_decoder_server_initialize` changed on both sides).
- `9cb2fb1b4f2`: `TestLibMedia` (`TestCodecConfigurations`).
- Tip: the full build, `ctest`, `./Meta/ladybird.py run test-web -f media`, and `TestCompositor`
  (`TestVulkanVideoFrameAlpha` still decodes through the C++ Vulkan decoder).

### Hand checks

- Hardware playback per codec: VP9, AV1 (bundled FFmpeg) and H.264, H.265 (system FFmpeg) through VA-API, then with
  VA-API disabled (`--disable-platform-features=vaapi_video` or the equivalent) through Vulkan, both with direct export
  and with the copy path. The MediaServer's debug info should name `VA-API (FFmpeg ...)` / `Vulkan (FFmpeg ...)`.
- Each supported system FFmpeg major (60, 61, 62, 63 where available): H.264/H.265 through VA-API and Vulkan, i.e. each
  per-major session. A system FFmpeg whose layout does not match its headers must be refused (no decoder, no crash).
- HDR: HDR10 (static metadata), HDR10+ and Dolby Vision streams keep their metadata (scene peaks) through both.
- fd counts over long playback (`ls /proc/<pid>/fd | wc -l` for ladybird-video and the MediaServer): the shim hands
  dma-buf fds to Rust, which closes them when the surface is dropped (VA-API and direct Vulkan export: once per surface of
  the frames context, cached until the frames context changes; Vulkan copy path: one `dup` per pool image per frame,
  closed when that frame is released). Must stay flat, also across resolution changes and seeks.
- Vulkan copy path: frames are released back to the pool (no stall after 8 held frames, `VideoSurfaceBudget`), and the
  Compositor's import cache sees the same surface id for the same pool image (the id comes from the image's C++
  `VideoSurface`), so it does not re-import per frame.
- Fallback when a device or driver is missing: no VA-API display (no render node, no libva), no Vulkan video device, a
  driver that cannot export (NVIDIA's VA-API driver exports a buffer per plane): playback falls back to the next decoder
  (Vulkan, then software) with no crash.
- Under the sandbox: ladybird-video with the sandbox on (the shim's test-only creation functions are not used there; the
  display and device are created in main.cpp before the sandbox, unchanged).

### Where I was unsure

- Vulkan copy path: the surface handed to Rust duplicates the pool image's fds on every frame (`IPC::File::clone()`)
  instead of caching a Rust surface per pool image; the id stays that of the image's C++ `VideoSurface`. A failed
  duplicate is a new error path (`Memory`, "Could not duplicate an exportable image's dma-buf").
- The completed frame carries `copy_surface` (120 bytes) rather than letting `export_frame` tell a copy from a decoded
  frame, to avoid RTTI or a virtual on `FFmpegHardwareFrame`.
- Vulkan capabilities: the Rust side checks the backend's decoder and the profile before C++ checks the extension and
  the sampler YCbCr conversion; all are side-effect free, so only the order of the checks differs. `ExportsDirectly`
  (libavcodec >= 63 and the feature) stays decided in the C++ backend's `create_session`.
- `vulkan_video_device_decodes` takes the profile as the bitstream numbers it and casts it to the `StdVideo*` enums,
  whose values are the bitstream's (checked in the Vulkan headers: VP9 0/2, AV1 MAIN 0, H.264 66/77/100, H.265 1/2).
- `MAX_HELD_SURFACE_COUNT` in the VA-API session's pool size is still the C++ `VideoSurfaceBudget`'s (8, equal to the
  Rust one).
- `ladybird_media_vaapi_display_create_for_testing()` and `ladybird_media_vulkan_video_device_create_for_testing()` live
  in the shim (compiled on every Linux build) so that Rust links whether or not VA-API/Vulkan are configured.
- The C++ Vulkan decoder, `FFmpegHardwareVideoDecoder`, `VideoFramesAwaitingOutput`, `DecodeCompletionQueue`,
  `VideoSurfaceCache` and the C++-decoder half of `DecoderFFI` stay only for `TestVulkanVideoFrameAlpha`.


## Next round (2026-12-11, later): FFmpeg hardware shim and D3D12VA (S7b); VAAPI and Vulkan (S8) not started

Commits on top of `5f51cc9d70d`: `015b11802ad` and `ca17e4b3e9d` (`fixup!`s, not autosquashed), then `4372087dd25`,
`9c419b3e082`, `d973a7bd572`, `dd5390224a9` (see WINDOWS-AGENT-NOTES.md). What Linux compiles of them:

| Commit | File | What changed | Verify |
|---|---|---|---|
| `015b11802ad` | `Meta/Linters/check_rust_process_wide_state.py` | Allow-list entry for `CURRENT_THREAD` of `libcore_rust`. | The linter passes. |
| `ca17e4b3e9d` | `Libraries/LibMediaCodecs/Rust/src/ffi.rs`, `ffmpeg/ffmpeg_video_decoder/tests.rs` | `ffi::tests` and `vp9_decode` tests are compiled only with `platform-decoders` (the default). | `cargo test -p libmediadecoders_rust --lib` still runs them. |
| `9c419b3e082` | `Libraries/LibMediaCodecs/Rust/src/ffmpeg/ffmpeg_helpers.rs` | `send_coded_frame` goes through `send_coded_frame_through`, `ffmpeg_decoder_name` through `ffmpeg_decoder_name_of_library`; behaviour unchanged. | The FFmpeg software decoder tests (`ffmpeg::ffmpeg_video_decoder::tests`, incl. `system_ffmpeg`). |

The new C++ (`FFmpegHardwareDecoderShim.cpp`, `FFmpegHardwareDecoderSession.cpp`) is in the `WIN32` source list only, and
the new Rust modules are `cfg(windows)`. VAAPI and Vulkan still decode through the C++ `FFmpegHardwareVideoDecoder`.

### What S8 needs on top of the shim (not done)

- Compile `FFmpeg/FFmpegHardwareDecoderSession.cpp` into the main library and into each `LibMediaCodecsForLibAVCodec<major>`
  object library (its header guard already accepts `USE_VULKAN_DMABUF_IMAGES`), and `FFmpegHardwareDecoderShim.cpp` once
  into the main library; `ladybird_media_ffmpeg_hardware_backend(acceleration, library)` then dispatches `System` per
  major the way `backend_for_system_ffmpeg()` does.
- VA-API capabilities: the profile mapping of `VAAPIDisplay::decodes(ParsedCodec)` (uses `profile_idc`,
  `constraint_set1_flag`, H.265 compatibility profiles) moves to Rust; C++ exposes only `decodes_profile(VAProfile, bit
  depth)` and whether the display exists. No parsing lands in C++.
- Export: a `DmaBuf` surface kind with size, DRM format, modifier, up to 4 fds and 4 planes, whose fds Rust takes over.
- Vulkan: the copy-into-exportable-image path hands out contents that are not the `AVFrame` (an image of the C++
  `VulkanExportableImagePool`), so the completed output needs a variant for that; capabilities need the device/profile
  query behind a flat descriptor (std profile idc, bit depth).
- `video_surface_budget` and `tests/hardware_decode_test_harness.rs` are `cfg`ed to macOS/Windows; enable them on Linux.

Nothing to check by hand on Linux for this round beyond `./Meta/ladybird.py run test-web -f media`.

## Next round (2026-12-11): what the Media Foundation video port (S7a) changes on Linux

Commits `e588346e7f8`..`e6b5be38186` (four, on top of the notes commits ending at `cd23e534667`) port the Windows Media
Foundation video decoder; S7b/S8 (FFmpeg hardware decoders over a C++ shim) were not started, so VAAPI and Vulkan are
unchanged. Type-checked for `x86_64-unknown-linux-gnu` at each commit (`cargo check`/`cargo clippy`, `--all-targets`,
`-Dwarnings`, plain and with `--cfg cpp_media_libraries`, for `libmediadecoders_rust`, `mediaserver_service`,
`videodecoderserver_service`, `libmediaclient_rust`: zero diagnostics). What Linux compiles of it:

| Commit | File | What changed | Verify |
|---|---|---|---|
| `e588346e7f8` | `Libraries/LibMediaCodecs/Rust/src/{decode_completion_queue.rs,decode_completion_queue/tests.rs,video_surface_cache.rs}` | Rust ports of `DecodeCompletionQueue` and `VideoSurfaceCache`, behind `platform-decoders`, unused on Linux for now (the C++ hardware decoders keep the C++ ones). | `cargo test -p libmediadecoders_rust --lib decode_completion_queue` (3 tests; passed on macOS). |
| `0a9534ffc3b` | `Libraries/LibMediaCodecs/PlatformFeaturesFFI.{h,cpp}`, `CMakeLists.txt` | New on every platform: `ladybird_media_process_feature_is_enabled(Feature)` and a test-only feature setup, with a `static_assert` of every `PlatformFeatures::Feature` value (Rust mirror: `platform_features.rs`, compiled only on Windows for now). | Compiles with GCC and Clang (compiled on macOS with Apple Clang). |
| `ea0c01faeda` | `Services/MediaServer/Rust/src/decoders/decoder_registrations.rs` | `platform_software_video_decoders()` is now a `OnceLock` of the Rust platform software decoders (none on Linux) followed by the C++ set (empty on Linux). | `mediaserver_service-test` (`there_are_no_platform_software_video_decoders` tests the C++ set). |
| `ea0c01faeda`, `e6b5be38186` | `Libraries/LibMediaCodecs/DecoderRegistrationsFFI.{h,cpp}` | A test-only `ladybird_media_hardware_video_decoders()` exists at `ea0c01faeda` only. | Compiles. |

Nothing to check by hand on Linux beyond the usual media tests (`./Meta/ladybird.py run test-web -f media`).


Branch `libmedia-rust-port`. Range: `a2693ee33bb..6df46bde9f9` (29 commits). Written on a Mac: the Linux-only code
below was only type-checked for `x86_64-unknown-linux-gnu` (`cargo check` and `cargo clippy`, plain and with
`--cfg cpp_media_libraries`, `-Dwarnings`, `--all-targets`, for `libmediadecoders_rust`, `mediaserver_service`,
`videodecoderserver_service`: zero errors). No Linux C++ in the range was compiled, nothing was linked or run on Linux.
The S4 commits (Media Foundation audio, the last three) change nothing that Linux compiles except
`Libraries/LibMediaCodecs/DecoderRegistrations.cpp` (the audio set's `#ifdef` is gone; it returns `{}` as before) and
`Libraries/LibMediaCodecs/Rust/Cargo.toml` (a `cfg(windows)` dependency, not built on Linux).

Do not rewrite these commits; add fixes on top.

Follow-ups on top, also only type-checked for Linux (same matrix, now also for `libipc_rust` and `libaudio_rust`, zero
errors, no `-A` of any lint): `6478897fe79` removes the C++ audio decoder path that Rust used, `5c6a43d7f25` (fixup of
`5c6a43d7f25`) shares the linking of the C++ libraries of the Rust unit tests, `793293fbe43` (fixup of
`793293fbe43`) fixes the disallowed `std::slice::from_raw_parts` in `transport_handle_ffi.rs`. The tip is
`793293fbe43`.

## Commands

    ./Meta/ladybird.py build
    LADYBIRD_SOURCE_DIR=$PWD ctest --test-dir Build/release -j8 --output-on-failure
    ninja -C Build/release libmediadecoders_rust-test mediaserver_service-test videodecoderserver_service-test
    ./Meta/ladybird.py run test-web -f media
    ./Meta/ladybird.py run test-web -f audio
    # With the C++ libraries, as the -test targets do:
    LADYBIRD_BUILD_DIRECTORY=$PWD/Build/release cargo test --locked --offline -p libmediadecoders_rust --lib
    LADYBIRD_BUILD_DIRECTORY=$PWD/Build/release cargo test --locked --offline -p mediaserver_service --lib
    cargo clippy --locked --offline -p libmediadecoders_rust -p mediaserver_service -p videodecoderserver_service --all-targets -- -D warnings
    # GPU decoders (skip themselves without a device that decodes and exports):
    ./Build/release/bin/TestLibMedia   # TestFFmpegVAAPIDecode / TestFFmpegVulkanDecode cases
    # Escaping-lambda plugin (CI only): configure once with -DENABLE_CLANG_PLUGINS=ON

Rust tests that only exist on Linux (all `cfg(all(test, cpp_media_libraries))`, so they need `LADYBIRD_BUILD_DIRECTORY`):
`ffmpeg::ffmpeg_video_decoder::tests::system_ffmpeg::{decodes_through_the_loaded_library,
decodes_hevc_through_the_system_library}`, `ffmpeg::ffmpeg_video_decoder::tests::h265_decode::*`, the Linux part of
`h264_decode`, `ffmpeg::ffmpeg_audio_decoder::tests::system_ffmpeg::aac_with_spectral_band_replication_at_the_core_sample_rate_decodes_as_its_core`.
The system FFmpeg tests look for `Build/release/vcpkg_installed/<triplet>/lib/libavcodec.so` through
`option_env!("LADYBIRD_BUILD_DIRECTORY")` at compile time, and print "The bundled libavcodec is not a shared library,
skipping" if there is none: check they actually run on a build with a shared bundled FFmpeg.

## Linux-only hunks nobody built

| Commit | File | What changed | Verify |
|---|---|---|---|
| `8ed33f82623`, `75b9ed173e0` | `Libraries/LibMediaCodecs/FFmpeg/FFmpegDecoderShim.{h,cpp}`, `Rust/src/ffmpeg/ffmpeg_decoder_shim.rs` | New C shim over FFmpeg for the Rust software decoders, incl. the system libavcodec path (`FFmpegLibrary`/`LoadedFFmpegLibrary`, per-major struct offsets asserted for libavcodec 60-63). Shim structs are plain C aggregates (static_asserted); options point at a `ChannelMap`. | Compiles with GCC and Clang, with the system FFmpeg header majors configured (`SYSTEM_FFMPEG_HEADER_MAJORS`); system FFmpeg tests above. |
| `146fc2aac5c`, `2b8e7034dd4` | `Libraries/LibMediaCodecs/Rust/src/ffmpeg/system_ffmpeg_decoders.rs`, `Rust/src/decoder_registrations.rs`, `Services/MediaServer/Rust/src/decoders/decoder_registrations.rs` | Rust registrations of the system-libavcodec video and audio decoders (`cfg(target_os = "linux")`), after the bundled FFmpeg ones; the C++ `SystemFFmpegDecoders.{h,cpp}` are removed. | A codec the bundled FFmpeg lacks (H.264/H.265/AAC on a system with full libavcodec) plays through the system decoder; MediaServer debug info names it. |
| `146fc2aac5c` | `Libraries/LibMediaCodecs/Rust/src/ffmpeg/ffmpeg_helpers.rs` | `#[cfg(unix)] hardware_concurrency()` = `sysconf(_SC_NPROCESSORS_ONLN)`, 1 if below 1, as `Core::System::hardware_concurrency()`. | Nothing special. |
| `4b504678faa` | `Tests/LibMedia/CMakeLists.txt`, `Tests/LibMedia/TestSystemFFmpeg.cpp` | C++ `TestH264Decode`/`TestH265Decode` (Linux) and the two video tests of `TestSystemFFmpeg.cpp` removed (Rust twins above); the loader tests stay. `LADYBIRD_BUNDLED_LIBAVCODEC_PATH` define still set when the bundled libavcodec is shared. | `TestLibMedia` builds and passes; CMake configure is clean. |
| `043147b87e6`, `d048ae5ea8f` | `Libraries/LibMediaCodecs/FFmpeg/FFmpegHardwareVideoDecoder.{h,cpp}` (VAAPI, Vulkan) | The decoder no longer applies the H.265 base-layer restriction itself; it reports `restricts_to_base_layer()` and the sender (Rust `VideoBitstreamAnalysis` in the MediaServer, via the decoder server) restricts frames. `VideoFramesAwaitingOutput` no longer tracks bitstream metadata; it comes with each frame. | `TestFFmpegVAAPIDecode`, `TestFFmpegVulkanDecode` (H.265 cases, HDR metadata cases) on a machine with a VAAPI/Vulkan decoder; H.265 with an extra layer (alpha) plays through the decoder server. |
| `043147b87e6` | `Tests/LibMedia/HardwareDecodeTestHarness.h` | Decoders are wrapped in `reading_bitstream_of(...)` so test frames carry metadata. | Compiles; VAAPI/Vulkan tests pass (or skip for lack of a device). |
| `6f5bc8988ab` | `Libraries/LibMediaCodecs/DecoderFFI.{h,cpp}` | `video_surface_to_ffi` on Linux lends the dma-buf: size, modifier, DRM format, up to 4 object fds and 4 planes (`LadybirdMediaVideoSurface`, 120 bytes; `LadybirdMediaVideoFrame` 264 bytes, static_asserted). | Static asserts hold on x86_64 and aarch64 Linux. |
| `6f5bc8988ab` | `Libraries/LibMediaCodecs/Rust/src/ffi.rs` (`#[cfg(target_os = "linux")] video_surface_from_ffi`) | Duplicates each lent fd (`BorrowedFd::try_clone_to_owned`, i.e. `F_DUPFD_CLOEXEC`) into a Rust `LinuxDmaBufHandle`; counts are clamped to 4; the C++ storage is released when the last Rust frame drops. | VAAPI/Vulkan frames reach the Compositor through the decoder server; no fd leak over long playback (`ls /proc/<pid>/fd | wc -l` for ladybird-video and the MediaServer stays flat); frames are released back to the decoder (no stall after the surface pool size). |
| `f2397b4eb40` | `Services/VideoDecoderServer/main.cpp`, `CMakeLists.txt`, crate `Services/VideoDecoderServer/Rust` | Main keeps opening the DRM render node / VAAPI display / Vulkan device, loading the system FFmpeg, and applying `SandboxLinux.cpp`, then calls `video_decoder_server_initialize(...)`; the Rust side takes the startup socket from `INHERITED_HANDLES` (`ipc:socket:<fd>`, set CLOEXEC, env var removed). `SandboxLinux.cpp` itself is unchanged. | ladybird-video starts with the sandbox on, serves decoders, and the seccomp/landlock policy allows what the Rust runtime does at startup (thread creation, `fcntl`, `sysconf`, `mmap` of rings); `videodecoderserver_service-test`. |
| `05a34e591d1` | `Services/MediaServer/Rust/src/remote_video_decoder/tests/real_server.rs`, `Tests/CMakeLists.txt`, `Tests/LibMedia/CMakeLists.txt` | The real-server tests run the Rust server in-process; `LibMediaTestSupport` (C++ hook) removed. | `mediaserver_service` tests on Linux (`remote_video_decoder::tests::real_server`). |
| `5c6a43d7f25`, fixed by `5c6a43d7f25` | `Libraries/LibMediaCodecs/Rust/build.rs`, `Libraries/LibAudio/Rust/build.rs`, `Services/MediaServer/Rust/build.rs`, `Meta/RustBuildSupport/src/lib.rs` | All three call `ladybird_build_support::link_lagom_libraries`, which on Linux passes `-L<dir>`, `-Wl,-rpath,<dir>`, `-Wl,--no-as-needed`, `-llagom-<name>`..., `-Wl,--as-needed` as link args of the crate's own binaries (before, the LibMediaCodecs and LibAudio scripts never switched back to `--as-needed`). Link args rather than rustc-link-lib, which would also link the libraries into the binaries of dependent crates (they have no rpath to them; on macOS this broke e.g. `videodecoderserver_service` and `libmedia_rust` tests). | `libmediadecoders_rust-test`, `libaudio_rust-test`, `mediaserver_service-test` and the `RustWorkspace` ctest link and find the libraries. |
| `5c6a43d7f25`..`71993287263` | `Libraries/LibMediaCodecs/CMakeLists.txt` | Sources: shim added; C++ FFmpeg video decoder, `SystemFFmpegDecoders.cpp`, registries and server connection removed; `generate_rust_ffi_headers` for the vocabulary header; `test_rust_crate(libmediadecoders_rust)`. The `USE_VULKAN_DMABUF_IMAGES` per-major object libraries untouched. | Configure + build with `USE_VAAPI` and `USE_VULKAN_DMABUF_IMAGES` on. |
| `793293fbe43` (branch, before the range), fixed by `793293fbe43` | `Libraries/LibIPC/Rust/src/transport_handle_ffi.rs:86` and `:140` | Used `std::slice::from_raw_parts`, which the workspace `clippy.toml` disallows, so cross-target clippy failed; now `ak::slice_from_raw_parts`. Cross-target clippy no longer needs `-A clippy::disallowed_methods`. | `libipc_rust` tests on Linux (transport handles handed between C++ and Rust). |
| `6478897fe79` | `Libraries/LibMediaCodecs/DecoderFFI.{h,cpp}`, `DecoderRegistrations{,FFI}.{h,cpp}`, `AudioDecoderRegistry.h` (deleted), `Services/MediaServer/Rust/src/decoders/decoder_registrations.rs` | The empty C++ audio decoder set and its C interface are removed; `DecoderFFI.h` no longer includes `LibAudio/SampleSpecification.h` or `AudioBlock.h`. The MediaServer's audio decoders are a static slice (FFmpeg, then the system FFmpeg on Linux). | Compiles with GCC and Clang; `FFMPEG_AUDIO_DECODER_INDEX` (0 on Linux) still holds. |

## WebRTC received audio through the Rust decoder (commits `ca17e4b3e9d`, `2ba00bad878`, `6b0c09bfd5c`)

| Commit | File | What changed | Verify |
|---|---|---|---|
| `ca17e4b3e9d` | `Libraries/LibMediaClient/Rust/{Cargo.toml,build.rs,src/ffi.rs}`, `Libraries/LibMediaCodecs/Rust/{Cargo.toml,src/lib.rs}` | LibWeb's archive now holds `libmediadecoders_rust` without its default `platform-decoders` feature. On Linux that still compiles `ffmpeg::system_ffmpeg_decoders` and the FFmpeg video decoder, which call only LibMediaCodecs (linked by LibWeb). On macOS the VideoToolbox code shared an object with the FFmpeg decoder and left LibWeb with undefined CoreMedia symbols, hence the feature. | LibWeb links with GCC/ld and Clang/lld; `nm -D liblagom-web.so \| grep media_client_audio_decoder` shows the 4 exports; static builds (`BUILD_SHARED_LIBS=OFF`) still link WebContent (the merged archive now also holds the decoder crate). `libmediaclient_rust` unit tests link without the C++ libraries (they rely on `--gc-sections` dropping the exports that call the shim; passed on macOS with `-dead_strip`). |
| `2ba00bad878` | `Libraries/LibWeb/WebRTC/RTCPeerConnection.{h,cpp}` | Received PCMU/PCMA/Opus decode through `MediaClient::AudioDecoder` (Rust FFmpeg decoder over the shim, bundled FFmpeg loaded by WebContent's `load_bundled_ffmpeg()` before the sandbox, as before). | `./Meta/ladybird.py run test-web -f WebRTC`: `media-element-playback.html` and `audio-loopback.html` exercise decoding. |
| `6b0c09bfd5c` | `Tests/LibMedia/TestSystemFFmpeg.cpp` | The AAC SBR case (and `decode_aac_lc_with_configuration`) removed with the C++ decoder; its Rust twin `ffmpeg::ffmpeg_audio_decoder::tests::system_ffmpeg::aac_with_spectral_band_replication_at_the_core_sample_rate_decodes_as_its_core` stays. The three loader/channel-layout cases stay; the AudioBlock/AAC/FFmpegAudioDecoder includes are gone. | `TestLibMedia` compiles on Linux with a shared bundled libavcodec (the file is only built then) and the three cases pass. |
