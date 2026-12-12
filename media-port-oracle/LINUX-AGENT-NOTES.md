# Linux agent notes: what the Rust port changed on Linux without building it

## Rebase onto `ef7aa6636e9` (upstream master, 2026-12-12)

The branch was rebased from `e937886071e` onto upstream `ef7aa6636e9` (409 upstream commits), and every hash in these
notes was remapped by commit title. Type-checked for `x86_64-unknown-linux-gnu` at the tip (same matrix as the Windows
notes, zero diagnostics). No Linux C++ was compiled. Upstream changed no Linux media code (VA-API, Vulkan, PulseAudio,
`rust_crate.cmake`), so the first commit stays as it was. Upstream updated the vcpkg baseline and curl, so the first
build after the rebase rebuilds vcpkg packages.

- The `libaudio_rust-test` abort recorded under "Linux verification results" below is fixed in
  `LibCore: Add event loop handles and AnonymousBuffer to the Rust crate`: `destroy_task()`
  (`Libraries/LibCore/Rust/src/core_event_loop.rs`), through which C++ destroys a posted Rust task, leaks the task
  instead of dropping it when the thread's Rust thread-locals are already destroyed. It checks this with the same
  `CURRENT_THREAD` thread-local that `ThreadBound` uses, through `rust_thread_locals_are_destroyed()`, and never calls
  `std::thread::current()`. On macOS the queue is destroyed while Rust's thread-locals still live, so the leak path
  cannot be reached there, and there is no unit test of it. Verify:
  `remote_playback_stream::tests::a_stream_opened_through_the_transport_factory_plays_through_the_audio_server` passes
  and the whole `libaudio_rust-test` binary exits 0. The full `RustWorkspace` run should report no abort.
- `LibWeb: Use the calendar helpers of the ak crate` now also points upstream's new `html/date_time_fields.rs` at
  `ak::time::is_leap_year` (platform-neutral; listed because it is new in this round).
- Upstream's Media Foundation fix (`10a72f164ab`) is Windows-only; see the Windows notes.

## Linux verification results (second round)

Machine: Arch Linux, KDE Plasma (Wayland), NVIDIA GeForce RTX 3090, proprietary driver 620.73.04 (Vulkan 1.4.357),
`nvidia-vaapi-driver` (VA-API NVDEC, direct backend), system FFmpeg 9.1 (libavcodec 63), Mesa 26.3.1. Tree
`~/source/repos/ladybird-2/Build/release`: Release preset, clang/lld, `BUILD_SHARED_LIBS=ON`, `USE_VAAPI=ON`,
`USE_VULKAN_DMABUF_IMAGES=ON`, system FFmpeg header majors 60-63. Everything ran over SSH, headless: the render node
`/dev/dri/renderD128` is world-writable, so no graphical-session environment was borrowed and no window was opened.

The branch at the previous notes commit was built, the fixes below were made, and everything was run at the fixed tip
(the tree of this commit minus these notes). The four fixes are folded into the commits named below.

### Failures, causes and fixes

| Failure | Cause | Fix | Folded into |
|---|---|---|---|
| Every `LibMediaCodecsForLibAVCodec<major>` failed: `-Wunused-function` on `decode_extension_for` and `component_bit_depth_for` in `FFmpegVulkanVideoDecoderImplementation.cpp` | Their only per-major users were the C++ decoder class, which the commit deleted; `vulkan_video_device_decodes`, which still uses them, is compiled only in the bundled (`#else`) build of the file | Both move into an anonymous namespace at the top of the `#else` branch | `578ee9ffed7` LibMediaCodecs: Remove the C++ Vulkan video decoder |
| The VA-API tests, run alone, crashed: `VERIFICATION FAILED: s_bundled_functions != nullptr` in `SystemFFmpeg::load()` | The factory loads the system FFmpeg before the bundled one, and `resolve_codec_ids()` looks codecs up in the bundled descriptors. The C++ tests got the bundled FFmpeg from `TestLibMedia`'s static initializer. In the full run another test had loaded it already | `create_vaapi_decoder()` loads the bundled FFmpeg first | `c4930c64f47` LibMediaCodecs: Port the VA-API video decoder to Rust |
| The same crash in the Vulkan tests | Same | Same in `create_vulkan_decoder()` | `ce10c48fc9e` LibMediaCodecs: Port the Vulkan video decoder to Rust |
| Every Vulkan twin skipped silently in the full `libmediadecoders_rust` run ("No FFmpeg can decode codec X through Vulkan") | The process features are set once (`ladybird_media_initialize_video_decoder_server_features_for_testing`; `initialize_for_current_process` VERIFYs it). The VA-API suite ran first with VA-API features only, so `may_decode()` refused every codec. The C++ helper was `static inline` in a header (one guard per suite) over the same once-only call | One feature list, `VAAPI_AND_VULKAN_VIDEO_FEATURES` in the harness, used by both factories | `ce10c48fc9e` LibMediaCodecs: Port the Vulkan video decoder to Rust |

Not fixed (needs a decision): `libaudio_rust-test` aborts in
`remote_playback_stream::tests::a_stream_opened_through_the_transport_factory_plays_through_the_audio_server`, every run.
The test passes; then the test thread exits with a task from `RemotePlaybackStream::drop` still queued (posted from the
spawned thread after the last pump). On Linux the thread's `ThreadEventQueue` lives in a pthread key, whose destructor
glibc runs after all `__cxa_thread_atexit` destructors, Rust's included, so the queued task is destroyed after the
Rust thread-locals are gone. Its last `Arc<ClientConnection>` drops, `ClientConnection::drop` calls
`std::thread::current()`, which panics in a destructor, and the process aborts. With that check made teardown-safe
(libcore's `current_thread()` made `pub`), the next drop in the same task, `OutputSession::drop` ->
`run_on_control_loop` -> `EventLoopHandle::is_current()`, panics the same way, and posting from there would post into the
queue being destroyed. Options: libcore's `destroy_task` leaks a task destroyed after the thread's Rust thread-locals are
gone (as `ThreadBound` does), or every drop path on these tasks is made teardown-safe, or the test drains its loop. The
other 73 libaudio tests pass (3 runs). Introduced by `0736766e4ea` (LibAudio: Port the IPC types and the AudioServer
playback client to Rust) over `393f24b5668`'s event loop handles.

### Build

- Default target: builds after the first fix. `readelf --dyn-syms -W` over every `lib/liblagom-*.so` the build produced
  shows no `_R` symbol (a stale `liblagom-wasm.so` from 2026-12-04, which no target produces any more, still has them);
  `nm -D liblagom-gfx.so` shows `ladybird_gfx_register_rust_crate_copy`.
- Not built: `BUILD_SHARED_LIBS=OFF`, GCC/ld.bfd, `USE_VULKAN_DMABUF_IMAGES=OFF`, `ENABLE_CLANG_PLUGINS=ON`.

### Tests at the fixed tip

| Target | Result |
|---|---|
| `TestLibMedia` | pass (47 cases, `TestSystemFFmpeg`'s 3 included) |
| `TestCompositor` | pass; `frames_with_alpha_attached_in_a_surface_are_drawn_premultiplied_once` ran (no skip message; HEVC through the system FFmpeg and Vulkan) |
| `libmediadecoders_rust-test` | 57 passed |
| `mediaserver_service-test` | 330 passed |
| `libaudio_rust-test` | aborts, see above; 73 of 74 pass with that test skipped |
| `libmedia_rust-test` | 779 passed |
| `libmediaclient_rust-test` | 42 passed |
| `libipc_rust-test` | 104 passed |
| `libcore_rust` (no `-test` target in this tree; `cargo test` with the targets' environment) | 26 passed |
| `test-web -f media` / `video` / `audio` / `WebRTC` / `media-source` | 307 pass, 2 skipped / 69 / 94 / 32 / 82; no failures, timeouts or crashes |

Ran or skipped (run with `--test-threads=1 --nocapture`):

- System FFmpeg: `system_ffmpeg::decodes_through_the_loaded_library` and `decodes_hevc_through_the_system_library`,
  every `h264_decode` and `h265_decode` test (the alpha-layer ones included), and the AAC SBR audio twin all ran.
- VA-API twins (12): 9 skip with "The driver cannot export the frames ... VA-API exported a surface in more than one
  buffer" (NVIDIA's VA-API driver; the C++ tests skipped on it the same way); the HDR10+ and Dolby Vision ones skip with
  "FFmpeg cannot describe VA-API frames for this stream" (64x64 streams, NVDEC's minimum is 144x144);
  `vp9_inter_frame_size_change_needs_another_decoder` ran. No VA-API frame was produced on this machine.
- Vulkan twins (8): 6 ran and passed; the HDR10+ and Dolby Vision ones skip with "FFmpeg cannot describe Vulkan frames
  for this stream" (same 64x64 streams). The same 8 with direct export removed from the features (copy path): same.
- `mediaserver_service`'s two H.264 tests in `with_cpp_media_libraries` skip ("No decoder for H.264"): nothing in that
  process loads the system FFmpeg. Upstream's C++ `TestDecodedVideoProducer` had the same order-dependent skip.

### Hardware decoding evidence

- With a temporary print in the harness's `decode_all()` (not committed): the Vulkan twins produce frames with a
  surface for AV1, H.264, H.265 and VP9, each an NV12 dma-buf (`0x3231564e`) whose size covers the frame, with direct
  export and through the copy path.
- `test-web -f video`'s `helper-process-logs.html`: 11 `ladybird-video` processes, all 88 helper exits `status 0`, no
  signal, VERIFY or panic.

### Differential tests

Run at the pre-fold commits of `fe571e0751c` (VA-API) and `03172d39b70` (Vulkan), detached, with the C++ libraries
rebuilt. Each test loads the system FFmpeg before the bundled one too, so it was reordered locally for the run (not
committed: the tests do not exist at the tip).

- VA-API, `cpp_and_rust_vaapi_video_decoders_produce_identical_output`: no divergence in capabilities, creation, name or
  any sample's result, but 0 frames compared, since NVIDIA's VA-API driver cannot export a surface as one dma-buf, so the
  test fails its `!summary.is_empty()` assertion. It needs a Mesa VA-API driver to compare frames.
- Vulkan, `cpp_and_rust_vulkan_video_decoders_produce_identical_output`: passes with direct export, 47 tracks, 8272
  frames, no divergence; and with both `direct_export` features removed (copy path), the same 47 tracks and 8272 frames.

### Not run

The hand checks above (playback in the browser per codec, per-major sessions other than 63, fd counts, sandboxed
ladybird-video, fallback without a device), ctest beyond `TestLibMedia` and `TestCompositor`, and
`videodecoderserver_service-test` (no such target in this tree).

## Next round (S9): the removal of the duplicated C++

Commits on top of `2dbe58e100c` (`Meta: Add notes for the VAAPI and Vulkan decoder ports`). The `fixup!` is not
autosquashed (it applies cleanly onto its target, checked with `git apply --check`). The C++ parsers, `CodecParameters`,
the coded frame vocabulary and the C++ tests that had Rust twins are gone; the frame, surface and pool types, the
shims, `DecoderError` and `AudioBlock` stay (`media-port-oracle/S9-INVENTORY.md` has every holder). Nothing was
compiled or run on Linux. The Rust was type-checked for `x86_64-unknown-linux-gnu` and `x86_64-pc-windows-msvc` at the
tip (`cargo check` and `cargo clippy`, `--all-targets`, `-Dwarnings`, plain and with `--cfg cpp_media_libraries`, for
`libmedia_rust`, `libmediadecoders_rust`, `libmedia_test_demuxer`, `mediaserver_service`: 32 of 32 clean). The
unused `super::*` in `decoder_registrations/tests.rs` under Linux `--cfg cpp_media_libraries` that an earlier round
reported no longer exists at the tip (`MediaServer: Import the installer only in the tests that call it` removed it).

| Commit | What Linux compiles of it |
|---|---|
| `Tests: Remove the C++ codec tests that have Rust twins` | `Tests/LibMedia/CMakeLists.txt`: `libmedia_test_demuxer` is imported only `if (LINUX AND USE_VULKAN_DMABUF_IMAGES)` (before: always, and linked into `TestLibMedia`); `--allow-multiple-definition` stays on it. `TestLibMedia` no longer links it. `Tests/LibMedia/RustDemuxer/src/lib.rs` lost the 7 `ladybird_media_test_demuxer_*` exports; `ErrorSink` and `WriteError` moved verbatim into `vulkan_decoded_frame.rs`; `libaudio_rust` dropped from the crate's dependencies (Cargo.lock). `Tests/Compositor/TestVulkanVideoFrameAlpha.cpp` no longer includes `Tests/LibMedia/RustDemuxer.h` (deleted): it includes `LibMediaCodecs/DecoderError.h` and declares `LadybirdMediaTestWriteError` in its own `extern "C"` block. `Tests/LibMedia/TestSystemFFmpeg.cpp` includes `LibTest/TestCase.h` instead of `TestMediaCommon.h` (deleted). |
| `LibMediaCodecs: Stop comparing the bitstream analysis with C++` | `DecoderFFI.{h,cpp}` lose `LadybirdMediaCodedFrame`, `LadybirdMediaBitstreamMetadata`, their conversions and the 4 tracker functions; `DecoderFFI.h` now includes `Color/ColorMetadata.h` instead of `CodecID.h`, `FrameFlags.h` and `VideoBitstreamMetadata.h` (the Linux includers, `FFmpegHardwareDecoderShim.h` and `RustVideoFrame.h`, include what they use themselves). Rust: `compared_with_the_cpp_tracker` (cpp_media_libraries) is gone. |
| `LibMediaCodecs: Remove the C++ codec parsers` | `Codecs/`, `BitReader.h`, `CodecParameters.{h,cpp}` deleted. No Linux-only source included any of them (checked: every file in the `LINUX`, `USE_VAAPI`, `USE_VULKAN_DMABUF_IMAGES` lists, the per-major object libraries, SystemProbe, VideoDecoderServer, the Compositor's Vulkan code, TestVulkanVideoFrameAlpha). |
| `LibMediaCodecs: Remove the C++ coded frame and decoder interface` | `CodedFrame.h`, `FrameFlags.h`, `VideoBitstreamMetadata.h`, `VideoDecoder.h`, `DecoderCapabilities.h` deleted; `Forward.h` loses `CodedFrame` and `VideoDecoder`; `FFmpegHelpers.{h,cpp}` lose `send_coded_frame()` and `ffmpeg_decoder_name()` (compiled into every `LibMediaCodecsForLibAVCodec<major>`; neither was called there). |
| `fixup! Tests: Decode TestVulkanVideoFrameAlpha's frame with the Rust decoder` | `DecodedVideoFrame` gets `AK_ALLOC_WITH_KMALLOC`: `adopt_own()` static-asserts it on every platform, so the file did not compile before this. |

### What to build and run

- The whole build with `USE_VAAPI` and `USE_VULKAN_DMABUF_IMAGES` on and the system FFmpeg header majors present, and
  once with `USE_VULKAN_DMABUF_IMAGES` off (then `libmedia_test_demuxer` is not imported at all).
- `ctest` (TestLibMedia now has 45 cases on macOS; TestSystemFFmpeg's 3 come on top on Linux), `libmediadecoders_rust-test`,
  `mediaserver_service-test`, `./Meta/ladybird.py run test-web -f media`.
- `TestCompositor` on a machine with a Vulkan video device (`frames_with_alpha_attached_in_a_surface_are_drawn_premultiplied_once`):
  it links the trimmed test crate.

### Checked how

`TestSystemFFmpeg.cpp` and `TestVulkanVideoFrameAlpha.cpp` were syntax-checked on macOS with the build's flags (the
latter with `-DUSE_VULKAN=1 -DUSE_VULKAN_DMABUF_IMAGES=1` and Homebrew's Vulkan headers): both clean, after the fixup
(before it, the original file failed the same way at the base, so the break predates this stage). The CMake change and
the trimmed crate's linking with `--allow-multiple-definition` were only read.

On macOS at the tip: `ctest` all pass (`RustWorkspace` timed out in the full run after the rebuild and passed alone),
`./Meta/ladybird.py run test-web` 22138 pass / 0 fail, `-f media` 307, `-f video` 69, `-f WebRTC` 32, `-f media-source`
82, all without failures; Rust tests `libmedia_rust` 782, `libmediadecoders_rust` 63, `libmediaclient_rust` 42,
`mediaserver_service` 332, `compositor_core` 114.

## Next round (2026-12-12): the Linux fixups integrated, and the C++ Vulkan decoder stack deleted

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
| `Meta: Keep Rust's mangled symbols out of ELF dynamic symbol tables` (first commit of the branch) | The Linux agent's ba664101777, plus: `-Csymbol-mangling-version=v0` in `RUSTC_TARGET_FLAGS` (every crate build, binary and test target, and `Tests/CMakeLists.txt`'s Rust test environment); a plain CMake comment instead of `NB:`; the linter docstring and `TestRustCrateCopies.cpp`'s header no longer say that Linux binds every copy to one. The condition stays `(LINUX OR BSD) AND BUILD_SHARED_LIBS`: Android forces `BUILD_SHARED_LIBS` off (top-level `CMakeLists.txt`), so `CMAKE_EXECUTABLE_FORMAT STREQUAL "ELF"` would add nothing today. |
| `LibMediaCodecs: Load each FFmpeg library at most once` (just before `MediaServer: Port the decoder registries and decoder glue to Rust`) | The Linux agent's 33cbfed2901 for `SystemFFmpeg::load()`, and the same `call_once` for `load_bundled_ffmpeg()`. Both are upstream code, so this is its own commit, placed before the first commit whose Rust tests call `load_bundled_ffmpeg()` from parallel threads. A failed bundled load is not retried; a later call returns "Could not load the bundled FFmpeg". |
| `MediaServer: Decode video with FFmpeg from Rust` (folded) and `LibMediaCodecs+MediaServer: Move the shared decoders into a crate` (folded) | Replaces 33cbfed2901. CMake passes `LADYBIRD_BUNDLED_LIBAVCODEC=${LADYBIRD_BUNDLED_AVCODEC_SONAME}` to the test target (MediaServer's, then `libmediadecoders_rust`'s); `system_ffmpeg.rs`'s `load_bundled_library()` loads exactly that name and panics if the load fails; it skips only when the variable is unset or empty. |
| `LibCore: Add event loop handles and AnonymousBuffer to the Rust crate` (folded, message extended) | ThreadBound comments trimmed; the teardown rationale moved to the commit message. |
| `Tests: Decode TestVulkanVideoFrameAlpha's frame with the Rust decoder` | New `Tests/LibMedia/RustDemuxer/src/vulkan_decoded_frame.rs` (Linux only): `ladybird_media_test_decode_first_video_frame_with_vulkan(data, size, LadybirdMediaVideoFrameView*, error context, write_error)` decodes the first frame of the preferred video track with `FFmpegVulkanVideoDecoder::try_create`, writes the Compositor's view of it, and returns the Arc'd frame, which `ladybird_media_test_video_frame_release()` releases. The test attaches the frame's luma to the frame as alpha by editing a copy of the view (`has_alpha_type`, `alpha_type`, `has_attached_alpha`, `attached_alpha_bit_depth = bit_depth`, `attached_alpha_pixels = pixels`), which is what `with_alpha_from(*frame, type)` produced before. |
| `LibMediaCodecs: Remove the C++ Vulkan video decoder` | `FFmpegVulkanVideoDecoderImplementation.h` and the C++ decoder class, `Backend`, `vulkan_video_decoder_backend_for_*`, `FFmpegVulkanVideoDecoder::{capabilities,try_create}` and their lookups go, as `63483d17277` (`LibMediaCodecs: Remove the C++ VA-API video decoder`) did for VA-API. Kept: the session, `VulkanHardwareDecoderBackend`, `vulkan_hardware_decoder_backend*`, `vulkan_video_device_decodes`, `has_vulkan_decoder_for_system_ffmpeg()` (SystemProbe). |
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

Commits on top of `6c10c7c5330` (the previous notes commit). The two `fixup!`s are not autosquashed. Nothing in this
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
| `393f24b5668` | Task 0 | `fixup!` of "LibCore: Add event loop handles and AnonymousBuffer to the Rust crate": `CoreEventLoop::current()` and the test `ManuallyPumpedEventLoop` take their thread from `current_thread()`, so the per-thread marker is set on any thread a `ThreadBound::new_for` value can be bound to. New test `a_value_bound_to_a_thread_that_only_obtained_its_loop_handle_is_dropped_on_that_thread` (fails without the fix, passes with it, on macOS). |
| `2f5c4ccde66` | Task 0 | `fixup!` of "LibAudio+MediaServer: Report a lost output once its callback returned": the pair of callbacks in `RemotePlaybackStream::drop` is a named struct `OwnerCallbacks`. |
| `ac48db8dfeb` | S8 VA-API | C++: VA-API session + backend in `FFmpegVAAPIVideoDecoderImplementation.cpp` (per major), backend lookup `vaapi_hardware_decoder_backend(library)` in `FFmpegVAAPIVideoDecoder.cpp` dispatching the system major exactly as `backend_for_system_ffmpeg()` did, `DmaBuf` surface kind in the shim, `ladybird_media_vaapi_display_{exists,decodes_profile,create_for_testing}`, `VAAPIDisplay::decodes_profile(LadybirdMediaVAAPIProfile, bit depth)`. CMake: `FFmpegHardwareDecoderShim.cpp` now in `WIN32 OR (LINUX AND NOT ANDROID)`, `FFmpegHardwareDecoderSession.cpp` in the `USE_VULKAN_DMABUF_IMAGES` list and in every `LibMediaCodecsForLibAVCodec<major>`. Rust: the shim's surface struct widened (layout change, also on Windows). |
| `c4930c64f47` | S8 VA-API | Rust: `vaapi/vaapi_display.rs` (profile mapping from the Rust parsers, 1:1 with the C++ `profile_for`), `ffmpeg/ffmpeg_vaapi_video_decoder.rs` (policy), `ffmpeg_vaapi_video_decoder/tests.rs` (12 twins of `TestFFmpegVAAPIDecode`), dma-buf surfaces taken over from the shim, `expect_scene_peaks_of_every_frame` in the harness; the shim bindings, the hardware decoder, `video_surface_budget`, `platform_features` and the harness are now built on Linux. Not registered. |
| `fe571e0751c` | S8 VA-API | Registers the Rust VA-API decoder in `hardware_video_decoders()` (Linux). Differential check + test-only `ladybird_media_hardware_video_decoders()` (this commit only). |
| `63483d17277` | S8 VA-API | Deletes the C++ VA-API decoder class, its old backend lookups, `FFmpegVAAPIVideoDecoder::{capabilities,try_create}`, its registration, `VAAPIDisplay::decodes(ParsedCodec)` and `profile_for`, `TestFFmpegVAAPIDecode.cpp`, the differential check and the test-only C function. `FFmpegVAAPIVideoDecoder::has_vaapi_decoder_for_system_ffmpeg()` (SystemProbe) stays, now over the session backend. |
| `f0b82978539` | S8 Vulkan | C++: Vulkan session + backend in `FFmpegVulkanVideoDecoderImplementation.cpp` (per major), `vulkan_hardware_decoder_backend(library)`, `vulkan_video_device_decodes(codec, profile, bit depth, libavcodec version, checks export)` (bundled build of that file only), `ladybird_media_vulkan_video_device_{exists,decodes,create_for_testing}`. The shim's completed frame gains `copy` + `copy_surface` (layout change, also on Windows: 24 -> 152 bytes). Rust: bindings of that, and `FFmpegHardwareVideoDecoder` holds a copy in place of the frame. |
| `ce10c48fc9e` | S8 Vulkan | Rust: `vulkan/vulkan_video_device.rs`, `ffmpeg/ffmpeg_vulkan_video_decoder.rs` (profile/bit depth from the Rust parsers, 1:1 with the C++ switch), `ffmpeg_vulkan_video_decoder/tests.rs` (8 twins of `TestFFmpegVulkanDecode`); `video_surface_from_dma_buf` shared with VA-API. Not registered. |
| `03172d39b70` | S8 Vulkan | Registers the Rust Vulkan decoder after the Rust VA-API one. Differential check + test-only C function (this commit only). |
| `9e7e26d73ab` | S8 Vulkan | Stops registering the C++ Vulkan decoder (LibMediaCodecs' hardware list is now empty everywhere), deletes `TestFFmpegVulkanDecode.cpp`, the differential check and the test-only C function. The C++ Vulkan decoder class is NOT deleted: `Tests/Compositor/TestVulkanVideoFrameAlpha.cpp` decodes its frame through `FFmpegVulkanVideoDecoder::try_create`. |
| `bf9f4ee4a3f` | Task 3 | Deletes `Tests/LibMedia/HardwareDecodeTestHarness.h` and `BitstreamReadingVideoDecoder.h` (no includers left). |
| `e1b207a5e7a` | Task 3 | Deletes `HardwareVideoDecoders.{h,cpp}`, `DecoderRegistrations.{h,cpp}`, `DecoderRegistrationsFFI.{h,cpp}`; `video_decoder_server_initialize(mach_server_name, host_software_decoders)` loses its C++ decoders parameter (main.cpp and `Services/VideoDecoderServer/Rust/src/entry.rs`); the MediaServer uses the crate's `platform_software_video_decoders()` directly; `there_are_no_platform_software_video_decoders` (tested the C++ set) is gone. |
| `73a642fecde` | Task 3 | Windows only: LibMediaCodecs no longer links `mfplat`/`mfuuid` or delay-loads `ole32` (see the Windows notes). |
| `356510a54d1` | Task 3 | Deletes `H265::BaseLayerRestriction::restricted_frame` (and `restricted_frame_data`, `m_nal_unit_length_size`); the C++ test `h265_streams_are_only_copied_to_restrict_them_where_they_declare_more_layers` keeps its configuration checks (the Rust twin of the same name still checks frames). |

### What to build and run, per commit

Configure with `USE_VAAPI` and `USE_VULKAN_DMABUF_IMAGES` on and the system FFmpeg header majors downloaded (so every
`LibMediaCodecsForLibAVCodec<major>` builds). The unit tests below need `LADYBIRD_BUILD_DIRECTORY=$PWD/Build/release`.

- `ac48db8dfeb`: the build, all per-major object libraries included (the session file is new in them). Watch for:
  the `static_assert`s in `FFmpegHardwareDecoderShim.cpp` (surface 120 bytes), `VAAPIDisplay.h`'s opaque
  `enum class LadybirdMediaVAAPIProfile : u8;` declaration against the full one in the shim header, the explicit
  specializations `vaapi_hardware_decoder_backend_for_library<major>` (declared in `FFmpegVAAPIVideoDecoder.cpp`, defined
  in each per-major object), `-Wunused-function` on `create_on_first_capable_vulkan_device` in a build without
  `USE_VAAPI`, and SystemProbe still compiling (`FFmpegVAAPIVideoDecoder.h` and `FFmpegVulkanVideoDecoder.h` now include
  `FFmpegHardwareDecoderShim.h`, hence `DecoderFFI.h` and `LibAudio/ChannelMap.h`). Also a Linux build without Vulkan
  (`USE_VULKAN_DMABUF_IMAGES` off): the shim is compiled there and its device functions return false.
- `c4930c64f47` (and every later commit):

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
- `fe571e0751c` only:

      cargo test --locked --offline -p libmediadecoders_rust --lib ffmpeg_vaapi_video_decoder::differential_check -- --ignored --nocapture

  `cpp_and_rust_vaapi_video_decoders_produce_identical_output`: the C++ decoder is the first of
  `ladybird_media_hardware_video_decoders()` (VA-API, then Vulkan, on a `USE_VAAPI` build; with VA-API off the check
  would compare against Vulkan, so run it on a VA-API build only). Compares capabilities, creation, name, each sample's
  result, and every frame's timing, size, bit depth, metadata and dma-buf size, format+modifier, object count and planes,
  over the four scenarios of the D3D12VA check. Surface ids are random and not compared.
- `f0b82978539`: the build (as above). Watch `FFmpegVulkanVideoDecoderImplementation.cpp` in every per-major object:
  the session uses `VulkanExportableImagePool`, `IPC::File::clone()`, `LIBAVCODEC_VERSION_MAJOR`, and the explicit
  specializations `vulkan_hardware_decoder_backend_for_library<major>`; `vulkan_video_device_decodes` is compiled only in
  the bundled build of the file (`#else` branch of `LADYBIRD_SYSTEM_FFMPEG_NAMESPACE`).
- `ce10c48fc9e` (and later):

      cargo test --locked --offline -p libmediadecoders_rust --lib ffmpeg_vulkan_video_decoder -- --nocapture

  Twins of `TestFFmpegVulkanDecode`: `vp9_keyframe_size_change_continues_in_a_new_codec_context`,
  `h264_size_change_keeps_reordered_frames`, `h265_size_change_keeps_reordered_frames`,
  `vp9_inter_frame_size_change_needs_another_decoder`, `av1_sequence_with_larger_frames_continues_in_a_new_codec_context`,
  `frames_carry_the_high_dynamic_range_metadata_in_their_bitstream`, `h265_frames_carry_their_own_hdr10_plus_scene_peaks`,
  `h265_frames_carry_their_own_dolby_vision_scene_peaks`. Device via `ladybird_media_vulkan_video_device_create_for_testing()`
  (first device `VulkanVideoDevice::create_for_process` accepts, Vulkan 1.3). Run on a machine/driver where the copy path
  is taken too (direct export off: drop `vulkan_video.bundled_ffmpeg.direct_export` from the features in the test, or a
  libavcodec below 63), since the copy path is the one with the new shim output.
- `03172d39b70` only:

      cargo test --locked --offline -p libmediadecoders_rust --lib ffmpeg_vulkan_video_decoder::differential_check -- --ignored --nocapture

  `cpp_and_rust_vulkan_video_decoders_produce_identical_output` (the C++ list is Vulkan only by then). Run it once with
  direct export and once without (edit the feature string), so both output paths are compared.
- `e1b207a5e7a`: `videodecoderserver_service-test`, `mediaserver_service-test`, and ladybird-video starting and serving
  decoders (the C ABI of `video_decoder_server_initialize` changed on both sides).
- `356510a54d1`: `TestLibMedia` (`TestCodecConfigurations`).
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

Commits on top of `5c7764b747d`: `393f24b5668` and `c49fddf3a9b` (`fixup!`s, not autosquashed), then `1ee07e2e959`,
`5c57933b037`, `f049c1dc8b9`, `ccee2643ef7` (see WINDOWS-AGENT-NOTES.md). What Linux compiles of them:

| Commit | File | What changed | Verify |
|---|---|---|---|
| `393f24b5668` | `Meta/Linters/check_rust_process_wide_state.py` | Allow-list entry for `CURRENT_THREAD` of `libcore_rust`. | The linter passes. |
| `c49fddf3a9b` | `Libraries/LibMediaCodecs/Rust/src/ffi.rs`, `ffmpeg/ffmpeg_video_decoder/tests.rs` | `ffi::tests` and `vp9_decode` tests are compiled only with `platform-decoders` (the default). | `cargo test -p libmediadecoders_rust --lib` still runs them. |
| `5c57933b037` | `Libraries/LibMediaCodecs/Rust/src/ffmpeg/ffmpeg_helpers.rs` | `send_coded_frame` goes through `send_coded_frame_through`, `ffmpeg_decoder_name` through `ffmpeg_decoder_name_of_library`; behaviour unchanged. | The FFmpeg software decoder tests (`ffmpeg::ffmpeg_video_decoder::tests`, incl. `system_ffmpeg`). |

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

Commits `245d5dd5131`..`e7d76cd81a4` (four, on top of the notes commits ending at `5d678f0d423`) port the Windows Media
Foundation video decoder; S7b/S8 (FFmpeg hardware decoders over a C++ shim) were not started, so VAAPI and Vulkan are
unchanged. Type-checked for `x86_64-unknown-linux-gnu` at each commit (`cargo check`/`cargo clippy`, `--all-targets`,
`-Dwarnings`, plain and with `--cfg cpp_media_libraries`, for `libmediadecoders_rust`, `mediaserver_service`,
`videodecoderserver_service`, `libmediaclient_rust`: zero diagnostics). What Linux compiles of it:

| Commit | File | What changed | Verify |
|---|---|---|---|
| `245d5dd5131` | `Libraries/LibMediaCodecs/Rust/src/{decode_completion_queue.rs,decode_completion_queue/tests.rs,video_surface_cache.rs}` | Rust ports of `DecodeCompletionQueue` and `VideoSurfaceCache`, behind `platform-decoders`, unused on Linux for now (the C++ hardware decoders keep the C++ ones). | `cargo test -p libmediadecoders_rust --lib decode_completion_queue` (3 tests; passed on macOS). |
| `3a6885d26f4` | `Libraries/LibMediaCodecs/PlatformFeaturesFFI.{h,cpp}`, `CMakeLists.txt` | New on every platform: `ladybird_media_process_feature_is_enabled(Feature)` and a test-only feature setup, with a `static_assert` of every `PlatformFeatures::Feature` value (Rust mirror: `platform_features.rs`, compiled only on Windows for now). | Compiles with GCC and Clang (compiled on macOS with Apple Clang). |
| `e37f95db17b` | `Services/MediaServer/Rust/src/decoders/decoder_registrations.rs` | `platform_software_video_decoders()` is now a `OnceLock` of the Rust platform software decoders (none on Linux) followed by the C++ set (empty on Linux). | `mediaserver_service-test` (`there_are_no_platform_software_video_decoders` tests the C++ set). |
| `e37f95db17b`, `e7d76cd81a4` | `Libraries/LibMediaCodecs/DecoderRegistrationsFFI.{h,cpp}` | A test-only `ladybird_media_hardware_video_decoders()` exists at `e37f95db17b` only. | Compiles. |

Nothing to check by hand on Linux beyond the usual media tests (`./Meta/ladybird.py run test-web -f media`).


Branch `libmedia-rust-port`. Range: `79f0a567f1a..926fa08029e` (29 commits). Written on a Mac: the Linux-only code
below was only type-checked for `x86_64-unknown-linux-gnu` (`cargo check` and `cargo clippy`, plain and with
`--cfg cpp_media_libraries`, `-Dwarnings`, `--all-targets`, for `libmediadecoders_rust`, `mediaserver_service`,
`videodecoderserver_service`: zero errors). No Linux C++ in the range was compiled, nothing was linked or run on Linux.
The S4 commits (Media Foundation audio, the last three) change nothing that Linux compiles except
`Libraries/LibMediaCodecs/DecoderRegistrations.cpp` (the audio set's `#ifdef` is gone; it returns `{}` as before) and
`Libraries/LibMediaCodecs/Rust/Cargo.toml` (a `cfg(windows)` dependency, not built on Linux).

Do not rewrite these commits; add fixes on top.

Follow-ups on top, also only type-checked for Linux (same matrix, now also for `libipc_rust` and `libaudio_rust`, zero
errors, no `-A` of any lint): `7608e599b4b` removes the C++ audio decoder path that Rust used, `be97e7888d7` (fixup of
`be97e7888d7`) shares the linking of the C++ libraries of the Rust unit tests, `154fa5d90b9` (fixup of
`154fa5d90b9`) fixes the disallowed `std::slice::from_raw_parts` in `transport_handle_ffi.rs`. The tip is
`154fa5d90b9`.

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
| `c9bc5770a8a`, `b501b06280b` | `Libraries/LibMediaCodecs/FFmpeg/FFmpegDecoderShim.{h,cpp}`, `Rust/src/ffmpeg/ffmpeg_decoder_shim.rs` | New C shim over FFmpeg for the Rust software decoders, incl. the system libavcodec path (`FFmpegLibrary`/`LoadedFFmpegLibrary`, per-major struct offsets asserted for libavcodec 60-63). Shim structs are plain C aggregates (static_asserted); options point at a `ChannelMap`. | Compiles with GCC and Clang, with the system FFmpeg header majors configured (`SYSTEM_FFMPEG_HEADER_MAJORS`); system FFmpeg tests above. |
| `33cbfed2901`, `9ba62f62591` | `Libraries/LibMediaCodecs/Rust/src/ffmpeg/system_ffmpeg_decoders.rs`, `Rust/src/decoder_registrations.rs`, `Services/MediaServer/Rust/src/decoders/decoder_registrations.rs` | Rust registrations of the system-libavcodec video and audio decoders (`cfg(target_os = "linux")`), after the bundled FFmpeg ones; the C++ `SystemFFmpegDecoders.{h,cpp}` are removed. | A codec the bundled FFmpeg lacks (H.264/H.265/AAC on a system with full libavcodec) plays through the system decoder; MediaServer debug info names it. |
| `33cbfed2901` | `Libraries/LibMediaCodecs/Rust/src/ffmpeg/ffmpeg_helpers.rs` | `#[cfg(unix)] hardware_concurrency()` = `sysconf(_SC_NPROCESSORS_ONLN)`, 1 if below 1, as `Core::System::hardware_concurrency()`. | Nothing special. |
| `9504dbf13fc` | `Tests/LibMedia/CMakeLists.txt`, `Tests/LibMedia/TestSystemFFmpeg.cpp` | C++ `TestH264Decode`/`TestH265Decode` (Linux) and the two video tests of `TestSystemFFmpeg.cpp` removed (Rust twins above); the loader tests stay. `LADYBIRD_BUNDLED_LIBAVCODEC_PATH` define still set when the bundled libavcodec is shared. | `TestLibMedia` builds and passes; CMake configure is clean. |
| `c2770fbfe29`, `fe02e6b068f` | `Libraries/LibMediaCodecs/FFmpeg/FFmpegHardwareVideoDecoder.{h,cpp}` (VAAPI, Vulkan) | The decoder no longer applies the H.265 base-layer restriction itself; it reports `restricts_to_base_layer()` and the sender (Rust `VideoBitstreamAnalysis` in the MediaServer, via the decoder server) restricts frames. `VideoFramesAwaitingOutput` no longer tracks bitstream metadata; it comes with each frame. | `TestFFmpegVAAPIDecode`, `TestFFmpegVulkanDecode` (H.265 cases, HDR metadata cases) on a machine with a VAAPI/Vulkan decoder; H.265 with an extra layer (alpha) plays through the decoder server. |
| `c2770fbfe29` | `Tests/LibMedia/HardwareDecodeTestHarness.h` | Decoders are wrapped in `reading_bitstream_of(...)` so test frames carry metadata. | Compiles; VAAPI/Vulkan tests pass (or skip for lack of a device). |
| `752f23ea06e` | `Libraries/LibMediaCodecs/DecoderFFI.{h,cpp}` | `video_surface_to_ffi` on Linux lends the dma-buf: size, modifier, DRM format, up to 4 object fds and 4 planes (`LadybirdMediaVideoSurface`, 120 bytes; `LadybirdMediaVideoFrame` 264 bytes, static_asserted). | Static asserts hold on x86_64 and aarch64 Linux. |
| `752f23ea06e` | `Libraries/LibMediaCodecs/Rust/src/ffi.rs` (`#[cfg(target_os = "linux")] video_surface_from_ffi`) | Duplicates each lent fd (`BorrowedFd::try_clone_to_owned`, i.e. `F_DUPFD_CLOEXEC`) into a Rust `LinuxDmaBufHandle`; counts are clamped to 4; the C++ storage is released when the last Rust frame drops. | VAAPI/Vulkan frames reach the Compositor through the decoder server; no fd leak over long playback (`ls /proc/<pid>/fd | wc -l` for ladybird-video and the MediaServer stays flat); frames are released back to the decoder (no stall after the surface pool size). |
| `2178695fd91` | `Services/VideoDecoderServer/main.cpp`, `CMakeLists.txt`, crate `Services/VideoDecoderServer/Rust` | Main keeps opening the DRM render node / VAAPI display / Vulkan device, loading the system FFmpeg, and applying `SandboxLinux.cpp`, then calls `video_decoder_server_initialize(...)`; the Rust side takes the startup socket from `INHERITED_HANDLES` (`ipc:socket:<fd>`, set CLOEXEC, env var removed). `SandboxLinux.cpp` itself is unchanged. | ladybird-video starts with the sandbox on, serves decoders, and the seccomp/landlock policy allows what the Rust runtime does at startup (thread creation, `fcntl`, `sysconf`, `mmap` of rings); `videodecoderserver_service-test`. |
| `ffd77bb3524` | `Services/MediaServer/Rust/src/remote_video_decoder/tests/real_server.rs`, `Tests/CMakeLists.txt`, `Tests/LibMedia/CMakeLists.txt` | The real-server tests run the Rust server in-process; `LibMediaTestSupport` (C++ hook) removed. | `mediaserver_service` tests on Linux (`remote_video_decoder::tests::real_server`). |
| `be97e7888d7`, fixed by `be97e7888d7` | `Libraries/LibMediaCodecs/Rust/build.rs`, `Libraries/LibAudio/Rust/build.rs`, `Services/MediaServer/Rust/build.rs`, `Meta/RustBuildSupport/src/lib.rs` | All three call `ladybird_build_support::link_lagom_libraries`, which on Linux passes `-L<dir>`, `-Wl,-rpath,<dir>`, `-Wl,--no-as-needed`, `-llagom-<name>`..., `-Wl,--as-needed` as link args of the crate's own binaries (before, the LibMediaCodecs and LibAudio scripts never switched back to `--as-needed`). Link args rather than rustc-link-lib, which would also link the libraries into the binaries of dependent crates (they have no rpath to them; on macOS this broke e.g. `videodecoderserver_service` and `libmedia_rust` tests). | `libmediadecoders_rust-test`, `libaudio_rust-test`, `mediaserver_service-test` and the `RustWorkspace` ctest link and find the libraries. |
| `be97e7888d7`..`c36a333dbf3` | `Libraries/LibMediaCodecs/CMakeLists.txt` | Sources: shim added; C++ FFmpeg video decoder, `SystemFFmpegDecoders.cpp`, registries and server connection removed; `generate_rust_ffi_headers` for the vocabulary header; `test_rust_crate(libmediadecoders_rust)`. The `USE_VULKAN_DMABUF_IMAGES` per-major object libraries untouched. | Configure + build with `USE_VAAPI` and `USE_VULKAN_DMABUF_IMAGES` on. |
| `154fa5d90b9` (branch, before the range), fixed by `154fa5d90b9` | `Libraries/LibIPC/Rust/src/transport_handle_ffi.rs:86` and `:140` | Used `std::slice::from_raw_parts`, which the workspace `clippy.toml` disallows, so cross-target clippy failed; now `ak::slice_from_raw_parts`. Cross-target clippy no longer needs `-A clippy::disallowed_methods`. | `libipc_rust` tests on Linux (transport handles handed between C++ and Rust). |
| `7608e599b4b` | `Libraries/LibMediaCodecs/DecoderFFI.{h,cpp}`, `DecoderRegistrations{,FFI}.{h,cpp}`, `AudioDecoderRegistry.h` (deleted), `Services/MediaServer/Rust/src/decoders/decoder_registrations.rs` | The empty C++ audio decoder set and its C interface are removed; `DecoderFFI.h` no longer includes `LibAudio/SampleSpecification.h` or `AudioBlock.h`. The MediaServer's audio decoders are a static slice (FFmpeg, then the system FFmpeg on Linux). | Compiles with GCC and Clang; `FFMPEG_AUDIO_DECODER_INDEX` (0 on Linux) still holds. |

## WebRTC received audio through the Rust decoder (commits `c49fddf3a9b`, `32d89f1f7a9`, `226572d1233`)

| Commit | File | What changed | Verify |
|---|---|---|---|
| `c49fddf3a9b` | `Libraries/LibMediaClient/Rust/{Cargo.toml,build.rs,src/ffi.rs}`, `Libraries/LibMediaCodecs/Rust/{Cargo.toml,src/lib.rs}` | LibWeb's archive now holds `libmediadecoders_rust` without its default `platform-decoders` feature. On Linux that still compiles `ffmpeg::system_ffmpeg_decoders` and the FFmpeg video decoder, which call only LibMediaCodecs (linked by LibWeb). On macOS the VideoToolbox code shared an object with the FFmpeg decoder and left LibWeb with undefined CoreMedia symbols, hence the feature. | LibWeb links with GCC/ld and Clang/lld; `nm -D liblagom-web.so \| grep media_client_audio_decoder` shows the 4 exports; static builds (`BUILD_SHARED_LIBS=OFF`) still link WebContent (the merged archive now also holds the decoder crate). `libmediaclient_rust` unit tests link without the C++ libraries (they rely on `--gc-sections` dropping the exports that call the shim; passed on macOS with `-dead_strip`). |
| `32d89f1f7a9` | `Libraries/LibWeb/WebRTC/RTCPeerConnection.{h,cpp}` | Received PCMU/PCMA/Opus decode through `MediaClient::AudioDecoder` (Rust FFmpeg decoder over the shim, bundled FFmpeg loaded by WebContent's `load_bundled_ffmpeg()` before the sandbox, as before). | `./Meta/ladybird.py run test-web -f WebRTC`: `media-element-playback.html` and `audio-loopback.html` exercise decoding. |
| `226572d1233` | `Tests/LibMedia/TestSystemFFmpeg.cpp` | The AAC SBR case (and `decode_aac_lc_with_configuration`) removed with the C++ decoder; its Rust twin `ffmpeg::ffmpeg_audio_decoder::tests::system_ffmpeg::aac_with_spectral_band_replication_at_the_core_sample_rate_decodes_as_its_core` stays. The three loader/channel-layout cases stay; the AudioBlock/AAC/FFmpegAudioDecoder includes are gone. | `TestLibMedia` compiles on Linux with a shared bundled libavcodec (the file is only built then) and the three cases pass. |
