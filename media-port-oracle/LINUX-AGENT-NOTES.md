# Linux agent notes: what the Rust port changed on Linux without building it

## Next round (2026-12-11): what the Media Foundation video port (S7a) changes on Linux

Commits `aa56939c790`..`cb2756e2795` (four, on top of the notes commits ending at `2664a422aeb`) port the Windows Media
Foundation video decoder; S7b/S8 (FFmpeg hardware decoders over a C++ shim) were not started, so VAAPI and Vulkan are
unchanged. Type-checked for `x86_64-unknown-linux-gnu` at each commit (`cargo check`/`cargo clippy`, `--all-targets`,
`-Dwarnings`, plain and with `--cfg cpp_media_libraries`, for `libmediadecoders_rust`, `mediaserver_service`,
`videodecoderserver_service`, `libmediaclient_rust`: zero diagnostics). What Linux compiles of it:

| Commit | File | What changed | Verify |
|---|---|---|---|
| `aa56939c790` | `Libraries/LibMediaCodecs/Rust/src/{decode_completion_queue.rs,decode_completion_queue/tests.rs,video_surface_cache.rs}` | Rust ports of `DecodeCompletionQueue` and `VideoSurfaceCache`, behind `platform-decoders`, unused on Linux for now (the C++ hardware decoders keep the C++ ones). | `cargo test -p libmediadecoders_rust --lib decode_completion_queue` (3 tests; passed on macOS). |
| `c8313b93cd9` | `Libraries/LibMediaCodecs/PlatformFeaturesFFI.{h,cpp}`, `CMakeLists.txt` | New on every platform: `ladybird_media_process_feature_is_enabled(Feature)` and a test-only feature setup, with a `static_assert` of every `PlatformFeatures::Feature` value (Rust mirror: `platform_features.rs`, compiled only on Windows for now). | Compiles with GCC and Clang (compiled on macOS with Apple Clang). |
| `7191f71f936` | `Services/MediaServer/Rust/src/decoders/decoder_registrations.rs` | `platform_software_video_decoders()` is now a `OnceLock` of the Rust platform software decoders (none on Linux) followed by the C++ set (empty on Linux). | `mediaserver_service-test` (`there_are_no_platform_software_video_decoders` tests the C++ set). |
| `7191f71f936`, `cb2756e2795` | `Libraries/LibMediaCodecs/DecoderRegistrationsFFI.{h,cpp}` | A test-only `ladybird_media_hardware_video_decoders()` exists at `7191f71f936` only. | Compiles. |

Nothing to check by hand on Linux beyond the usual media tests (`./Meta/ladybird.py run test-web -f media`).


Branch `libmedia-rust-port`. Range: `3945870415d..06fde7f9e74` (29 commits). Written on a Mac: the Linux-only code
below was only type-checked for `x86_64-unknown-linux-gnu` (`cargo check` and `cargo clippy`, plain and with
`--cfg cpp_media_libraries`, `-Dwarnings`, `--all-targets`, for `libmediadecoders_rust`, `mediaserver_service`,
`videodecoderserver_service`: zero errors). No Linux C++ in the range was compiled, nothing was linked or run on Linux.
The S4 commits (Media Foundation audio, the last three) change nothing that Linux compiles except
`Libraries/LibMediaCodecs/DecoderRegistrations.cpp` (the audio set's `#ifdef` is gone; it returns `{}` as before) and
`Libraries/LibMediaCodecs/Rust/Cargo.toml` (a `cfg(windows)` dependency, not built on Linux).

Do not rewrite these commits; add fixes on top.

Follow-ups on top, also only type-checked for Linux (same matrix, now also for `libipc_rust` and `libaudio_rust`, zero
errors, no `-A` of any lint): `c2c0a02c7f7` removes the C++ audio decoder path that Rust used, `7811393ed72` (fixup of
`7811393ed72`) shares the linking of the C++ libraries of the Rust unit tests, `75043fc4c56` (fixup of
`75043fc4c56`) fixes the disallowed `std::slice::from_raw_parts` in `transport_handle_ffi.rs`. The tip is
`75043fc4c56`.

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
| `99633151b12`, `43a6fb451d5` | `Libraries/LibMediaCodecs/FFmpeg/FFmpegDecoderShim.{h,cpp}`, `Rust/src/ffmpeg/ffmpeg_decoder_shim.rs` | New C shim over FFmpeg for the Rust software decoders, incl. the system libavcodec path (`FFmpegLibrary`/`LoadedFFmpegLibrary`, per-major struct offsets asserted for libavcodec 60-63). Shim structs are plain C aggregates (static_asserted); options point at a `ChannelMap`. | Compiles with GCC and Clang, with the system FFmpeg header majors configured (`SYSTEM_FFMPEG_HEADER_MAJORS`); system FFmpeg tests above. |
| `84bafe8388d`, `551beda9d2c` | `Libraries/LibMediaCodecs/Rust/src/ffmpeg/system_ffmpeg_decoders.rs`, `Rust/src/decoder_registrations.rs`, `Services/MediaServer/Rust/src/decoders/decoder_registrations.rs` | Rust registrations of the system-libavcodec video and audio decoders (`cfg(target_os = "linux")`), after the bundled FFmpeg ones; the C++ `SystemFFmpegDecoders.{h,cpp}` are removed. | A codec the bundled FFmpeg lacks (H.264/H.265/AAC on a system with full libavcodec) plays through the system decoder; MediaServer debug info names it. |
| `84bafe8388d` | `Libraries/LibMediaCodecs/Rust/src/ffmpeg/ffmpeg_helpers.rs` | `#[cfg(unix)] hardware_concurrency()` = `sysconf(_SC_NPROCESSORS_ONLN)`, 1 if below 1, as `Core::System::hardware_concurrency()`. | Nothing special. |
| `933638f53be` | `Tests/LibMedia/CMakeLists.txt`, `Tests/LibMedia/TestSystemFFmpeg.cpp` | C++ `TestH264Decode`/`TestH265Decode` (Linux) and the two video tests of `TestSystemFFmpeg.cpp` removed (Rust twins above); the loader tests stay. `LADYBIRD_BUNDLED_LIBAVCODEC_PATH` define still set when the bundled libavcodec is shared. | `TestLibMedia` builds and passes; CMake configure is clean. |
| `452fb6ae8b0`, `d0fd79c2192` | `Libraries/LibMediaCodecs/FFmpeg/FFmpegHardwareVideoDecoder.{h,cpp}` (VAAPI, Vulkan) | The decoder no longer applies the H.265 base-layer restriction itself; it reports `restricts_to_base_layer()` and the sender (Rust `VideoBitstreamAnalysis` in the MediaServer, via the decoder server) restricts frames. `VideoFramesAwaitingOutput` no longer tracks bitstream metadata; it comes with each frame. | `TestFFmpegVAAPIDecode`, `TestFFmpegVulkanDecode` (H.265 cases, HDR metadata cases) on a machine with a VAAPI/Vulkan decoder; H.265 with an extra layer (alpha) plays through the decoder server. |
| `452fb6ae8b0` | `Tests/LibMedia/HardwareDecodeTestHarness.h` | Decoders are wrapped in `reading_bitstream_of(...)` so test frames carry metadata. | Compiles; VAAPI/Vulkan tests pass (or skip for lack of a device). |
| `ee0fcfc108b` | `Libraries/LibMediaCodecs/DecoderFFI.{h,cpp}` | `video_surface_to_ffi` on Linux lends the dma-buf: size, modifier, DRM format, up to 4 object fds and 4 planes (`LadybirdMediaVideoSurface`, 120 bytes; `LadybirdMediaVideoFrame` 264 bytes, static_asserted). | Static asserts hold on x86_64 and aarch64 Linux. |
| `ee0fcfc108b` | `Libraries/LibMediaCodecs/Rust/src/ffi.rs` (`#[cfg(target_os = "linux")] video_surface_from_ffi`) | Duplicates each lent fd (`BorrowedFd::try_clone_to_owned`, i.e. `F_DUPFD_CLOEXEC`) into a Rust `LinuxDmaBufHandle`; counts are clamped to 4; the C++ storage is released when the last Rust frame drops. | VAAPI/Vulkan frames reach the Compositor through the decoder server; no fd leak over long playback (`ls /proc/<pid>/fd | wc -l` for ladybird-video and the MediaServer stays flat); frames are released back to the decoder (no stall after the surface pool size). |
| `4c23b06110c` | `Services/VideoDecoderServer/main.cpp`, `CMakeLists.txt`, crate `Services/VideoDecoderServer/Rust` | Main keeps opening the DRM render node / VAAPI display / Vulkan device, loading the system FFmpeg, and applying `SandboxLinux.cpp`, then calls `video_decoder_server_initialize(...)`; the Rust side takes the startup socket from `INHERITED_HANDLES` (`ipc:socket:<fd>`, set CLOEXEC, env var removed). `SandboxLinux.cpp` itself is unchanged. | ladybird-video starts with the sandbox on, serves decoders, and the seccomp/landlock policy allows what the Rust runtime does at startup (thread creation, `fcntl`, `sysconf`, `mmap` of rings); `videodecoderserver_service-test`. |
| `aacf68c087c` | `Services/MediaServer/Rust/src/remote_video_decoder/tests/real_server.rs`, `Tests/CMakeLists.txt`, `Tests/LibMedia/CMakeLists.txt` | The real-server tests run the Rust server in-process; `LibMediaTestSupport` (C++ hook) removed. | `mediaserver_service` tests on Linux (`remote_video_decoder::tests::real_server`). |
| `7811393ed72`, fixed by `7811393ed72` | `Libraries/LibMediaCodecs/Rust/build.rs`, `Libraries/LibAudio/Rust/build.rs`, `Services/MediaServer/Rust/build.rs`, `Meta/RustBuildSupport/src/lib.rs` | All three call `ladybird_build_support::link_lagom_libraries`, which on Linux passes `-L<dir>`, `-Wl,-rpath,<dir>`, `-Wl,--no-as-needed`, `-llagom-<name>`..., `-Wl,--as-needed` as link args of the crate's own binaries (before, the LibMediaCodecs and LibAudio scripts never switched back to `--as-needed`). Link args rather than rustc-link-lib, which would also link the libraries into the binaries of dependent crates (they have no rpath to them; on macOS this broke e.g. `videodecoderserver_service` and `libmedia_rust` tests). | `libmediadecoders_rust-test`, `libaudio_rust-test`, `mediaserver_service-test` and the `RustWorkspace` ctest link and find the libraries. |
| `7811393ed72`..`667a048646f` | `Libraries/LibMediaCodecs/CMakeLists.txt` | Sources: shim added; C++ FFmpeg video decoder, `SystemFFmpegDecoders.cpp`, registries and server connection removed; `generate_rust_ffi_headers` for the vocabulary header; `test_rust_crate(libmediadecoders_rust)`. The `USE_VULKAN_DMABUF_IMAGES` per-major object libraries untouched. | Configure + build with `USE_VAAPI` and `USE_VULKAN_DMABUF_IMAGES` on. |
| `75043fc4c56` (branch, before the range), fixed by `75043fc4c56` | `Libraries/LibIPC/Rust/src/transport_handle_ffi.rs:86` and `:140` | Used `std::slice::from_raw_parts`, which the workspace `clippy.toml` disallows, so cross-target clippy failed; now `ak::slice_from_raw_parts`. Cross-target clippy no longer needs `-A clippy::disallowed_methods`. | `libipc_rust` tests on Linux (transport handles handed between C++ and Rust). |
| `c2c0a02c7f7` | `Libraries/LibMediaCodecs/DecoderFFI.{h,cpp}`, `DecoderRegistrations{,FFI}.{h,cpp}`, `AudioDecoderRegistry.h` (deleted), `Services/MediaServer/Rust/src/decoders/decoder_registrations.rs` | The empty C++ audio decoder set and its C interface are removed; `DecoderFFI.h` no longer includes `LibAudio/SampleSpecification.h` or `AudioBlock.h`. The MediaServer's audio decoders are a static slice (FFmpeg, then the system FFmpeg on Linux). | Compiles with GCC and Clang; `FFMPEG_AUDIO_DECODER_INDEX` (0 on Linux) still holds. |

## WebRTC received audio through the Rust decoder (commits `6a284c1f259`, `a2bb0100b82`, `a3394a955df`)

| Commit | File | What changed | Verify |
|---|---|---|---|
| `6a284c1f259` | `Libraries/LibMediaClient/Rust/{Cargo.toml,build.rs,src/ffi.rs}`, `Libraries/LibMediaCodecs/Rust/{Cargo.toml,src/lib.rs}` | LibWeb's archive now holds `libmediadecoders_rust` without its default `platform-decoders` feature. On Linux that still compiles `ffmpeg::system_ffmpeg_decoders` and the FFmpeg video decoder, which call only LibMediaCodecs (linked by LibWeb). On macOS the VideoToolbox code shared an object with the FFmpeg decoder and left LibWeb with undefined CoreMedia symbols, hence the feature. | LibWeb links with GCC/ld and Clang/lld; `nm -D liblagom-web.so \| grep media_client_audio_decoder` shows the 4 exports; static builds (`BUILD_SHARED_LIBS=OFF`) still link WebContent (the merged archive now also holds the decoder crate). `libmediaclient_rust` unit tests link without the C++ libraries (they rely on `--gc-sections` dropping the exports that call the shim; passed on macOS with `-dead_strip`). |
| `a2bb0100b82` | `Libraries/LibWeb/WebRTC/RTCPeerConnection.{h,cpp}` | Received PCMU/PCMA/Opus decode through `MediaClient::AudioDecoder` (Rust FFmpeg decoder over the shim, bundled FFmpeg loaded by WebContent's `load_bundled_ffmpeg()` before the sandbox, as before). | `./Meta/ladybird.py run test-web -f WebRTC`: `media-element-playback.html` and `audio-loopback.html` exercise decoding. |
| `a3394a955df` | `Tests/LibMedia/TestSystemFFmpeg.cpp` | The AAC SBR case (and `decode_aac_lc_with_configuration`) removed with the C++ decoder; its Rust twin `ffmpeg::ffmpeg_audio_decoder::tests::system_ffmpeg::aac_with_spectral_band_replication_at_the_core_sample_rate_decodes_as_its_core` stays. The three loader/channel-layout cases stay; the AudioBlock/AAC/FFmpegAudioDecoder includes are gone. | `TestLibMedia` compiles on Linux with a shared bundled libavcodec (the file is only built then) and the three cases pass. |
