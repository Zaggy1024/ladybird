# Windows agent notes: what the Rust port changed on Windows without building it

## Rebase onto `ef7aa6636e9` (upstream master, 2026-12-12)

The branch was rebased from `e937886071e` onto upstream `ef7aa6636e9` (409 upstream commits). Every hash in these notes
was remapped by commit title, except `6cef6a54787`, `8ae7eb32cbb`, `ac53fa74504`, `34022173203` and `80e05bf68b6`,
which already named commits of an earlier history and have no title to map by. Type-checked for
`x86_64-pc-windows-msvc` at the tip (`cargo check` and `cargo clippy`, `--all-targets`, `-Dwarnings`, plain and with
`--cfg cpp_media_libraries`, for `libcore_rust`, `libipc_rust`, `libaudio_rust`, `libmedia_rust`,
`libmediadecoders_rust`, `libmediaclient_rust`, `mediaserver_service` and `videodecoderserver_service`). No Windows C++
was compiled.

### Upstream `10a72f164ab` "LibMediaCodecs: Wait for the GPU before freeing decoder resources"

Upstream fixed the C++ Media Foundation video decoder (an AMD page fault when the transform freed Direct3D 12 resources
that frames in flight still used). Upstream changed only `WindowsMediaFoundationVideoDecoder.{h,cpp}`: nothing in
`D3D12VideoDevice`, the D3D12VA session, the hardware shim or the D3D12VA decoder, so nothing of it lands there.

- **The C++ class**: it keeps upstream's fix as upstream wrote it, from the base until
  `LibMediaCodecs: Remove the C++ Media Foundation video decoder` deletes it. So the differential checks at
  `LibMediaCodecs+MediaServer: Decode video with Rust Media Foundation` compare like with like.
  `LibMediaCodecs: Use the bitstream metadata that comes with each frame` applied on top without a conflict. Its
  removal of `m_format_tracker->bitstream_metadata_tracker().forget_stream()` now removes it from upstream's reshaped
  `flush()`.
- **The Rust port** (folded into `LibMediaCodecs: Port the Media Foundation video decoder to Rust`,
  `Rust/src/windows_media_foundation/windows_media_foundation_video_decoder.rs`), hunk by hunk:
  - `Transform`: `decoder_thread_ready_event: Option<ReadyEvent>` after `_ready_event` (closed by `ReadyEvent`'s drop,
    like the C++ destructor's second `CloseHandle`). `pending_input_awaits_drain: bool` after `pending_input`.
    `Transform::new` takes the second event.
  - `try_create`: both events are created, then one check that neither is missing, with the same error. Whichever event
    was created is closed if the other was not.
  - `Drop`: `discard_frames_once_decoded()` right after `completion_queue.stop()`.
  - `receive_analyzed_coded_data`: `changes_format` (with `matches!(format_tracking, Ok(true))` for
    `!format_tracking.is_error() && format_tracking.value()`) and `transform_holds_frames` after the HDR metadata line.
    The wait is for fewer than 1 decode when the format changes. After `pending_input` is set comes
    END_OF_STREAM + COMMAND_DRAIN and `pending_input_awaits_drain = true` when both hold.
  - `give_pending_input_to_transform`: the awaits-drain early return comes first.
  - `collect_available_outputs`: `finish_draining_before_pending_input()` at the top of the `NeedsMoreInput` arm. A
    reference frame is waited for with `decoder_thread_ready_event` when there is a surface budget.
  - `flush`: `discard_frames_once_decoded()`, `flush_transform()`, clear `pending_input`, clear
    `pending_input_awaits_drain`, clear the submitted frames, `draining`/`drained` false. The Rust-only
    `bitstream_analysis.forget_stream()` stays first, where it was.
  - New private methods at the end of the inherent impl, in upstream's order: `flush_transform`,
    `discard_frames_once_decoded`, `finish_draining_before_pending_input`. The comment
    "The transform may replace its textures after a flush..." moved with the code into `flush_transform`.
- **Tests**: upstream added or changed no test, so there is nothing to port.

Doubts, none of which could be settled without Windows:
- `discard_frames_once_decoded` runs in `Drop` after `completion_queue.stop()`. As in C++,
  `wait_until_decodes_in_progress_are_fewer_than(1)` then returns at once, because the stop flag is set. Then only
  the discarded outputs and the drained samples are waited on, on the decoder's thread with the second event.
- In software mode the second event is absent. It is read as a null `HANDLE`, which, as in C++, is only ever used behind
  `surface_budget`.
- `discard_frames_once_decoded`'s loop calls `process_output` with `output_stream_info` read again each time, as the C++
  passes the member by reference. `negotiate_output_format` may replace it.
- Upstream's commit message reports the fix on a Radeon RX 9070 XT and an integrated Radeon. If an AMD machine is
  available, its two repros are worth running against the Rust decoder: a page that replaces a playing H.264 video every
  40 to 330 ms, and a stream that changes size after 10 frames.

Verify: build; the `windows_media_foundation_video_decoder::tests::d3d12_decode` twins (especially
`h264_size_change_keeps_reordered_frames`, `h265_size_change_keeps_reordered_frames` and the held-frames tests,
which now drain before a format change); playing and removing H.264/H.265 videos in quick succession through
`ladybird-video`.

### Other changes in this round that Windows compiles

- `LibCore: Add event loop handles and AnonymousBuffer to the Rust crate`
  (`Libraries/LibCore/Rust/src/core_event_loop.rs`, `event_loop_handle.rs`): `destroy_task()`, through which C++
  destroys a posted Rust task, leaks the task instead of dropping it once the thread's Rust thread-locals are gone.
  This holds on Windows too, where the queue is a `thread_local` destroyed at thread detach. Verify:
  `libaudio_rust-test` and `mediaserver_service-test` end without an abort.
- The D3D12VA and Media Foundation test suites of `libmediadecoders_rust` set the process features with the same
  string, so the one-time initialization cannot leave either suite skipping (unlike the VA-API/Vulkan case on Linux).
  Nothing changed. If one of the two strings is ever edited, the suites need one shared list like the Linux harness's
  `VAAPI_AND_VULKAN_VIDEO_FEATURES`.
- Upstream changes to Windows code that the branch does not touch (e.g. `AK/Rust/src/windows_code_memory.rs`) need
  nothing from the branch.

## Next round (S9): the removal of the duplicated C++, on Windows

The Linux notes have the full list (`media-port-oracle/S9-INVENTORY.md` has every holder of what stays). Type-checked
for `x86_64-pc-windows-msvc` at the tip (same matrix, zero diagnostics). No Windows C++ was compiled. What Windows
compiles of it:

| Commit | File | What changed | Verify |
|---|---|---|---|
| `LibMediaCodecs: Remove the unused D3D12 video device helpers` | `Direct3D12/D3D12VideoDevice.{h,cpp}` | `decodes(ParsedCodec)`, `decode_profile_for` and `share_texture()` are gone (no caller since the D3D12VA and Media Foundation decoders moved to Rust, which read `ladybird_media_d3d12_video_device()` and call `CreateSharedHandle` themselves). The header no longer includes `CodecParameters.h` or `VideoSurface.h`; the source no longer includes `AK/GenericShorthands.h` or `AK/Random.h`. The three includers (`FFmpegD3D12VAVideoDecoder.cpp`, `Compositor/VideoFrameSkiaDirect3D.cpp`, `VideoDecoderServer/main.cpp`) were read for anything they took from those headers: `CodecID`/`DecoderErrorOr` come from `FFmpegHardwareDecoderSession.h`, `CodingIndependentCodePoints`/`Subsampling` from `Compositor/VideoFrameSkia.h`. | Build (only read, not compiled); ladybird-video starts and decodes through D3D12VA and Media Foundation; the D3D12VA twins (`ffmpeg_d3d12va_video_decoder::tests`). |
| `LibMediaCodecs: Remove the C++ codec parsers` | `LibMediaCodecs/CMakeLists.txt` | The parser sources leave the common list (Windows compiled them too). | Build. |
| `LibMediaCodecs: Stop comparing the bitstream analysis with C++`, `... coded frame and decoder interface` | `DecoderFFI.h`, `FFmpegHelpers.{h,cpp}`, `Forward.h` | As on Linux. `DecoderFFI.h` no longer pulls in `CodecID.h`; `WindowsChannelMaskFFI.h` and `PlatformFeaturesFFI.h` include it but use only `LadybirdMediaError`/`LadybirdMediaBytes`. | Build; `libmediadecoders_rust-test`, `mediaserver_service-test`. |
| `Tests: Remove the C++ codec tests that have Rust twins` | `Tests/LibMedia/CMakeLists.txt` | `TestLibMedia` loses five sources and no longer links `libmedia_test_demuxer` (which Windows no longer imports). | `TestLibMedia` builds under ClangCL and passes (45 cases). |

## Next round (2026-12-12): the Linux fixups and the C++ hardware decoder deletions, on Windows

The Linux notes have the full list. Every hash in these notes was remapped by commit title after the history rewrite
(a commit was inserted at the base). Type-checked for `x86_64-pc-windows-msvc` at the tip (same matrix, zero
diagnostics). What Windows compiles of it:

| Commit | File | What changed | Verify |
|---|---|---|---|
| `Meta: Keep Rust's mangled symbols out of ELF dynamic symbol tables` (first commit) | `Meta/CMake/rust_crate.cmake` | Every crate is built with `-Csymbol-mangling-version=v0` (already the default of the pinned toolchain; on macOS the symbols did not change). The version script is ELF-only. | Build. |
| `LibMediaCodecs: Load each FFmpeg library at most once` | `FFmpeg/FFmpegFunctions.cpp` | `load_bundled_ffmpeg()` loads under a `call_once`; on Windows it only records the linked functions. | Build. |
| `LibMediaCodecs: Remove the C++ FFmpeg hardware video decoder` | `FFmpeg/FFmpegHardwareVideoDecoder.{h,cpp}` (in the `WIN32` list) | Only the helpers stay (`hardware_capable_decoder`, `shared_device_context`, ...), which `FFmpegD3D12VAVideoDecoder.cpp` and `FFmpegHardwareDecoderSession.cpp` call. `DecodeCompletionQueue.h`, `VideoSurfaceCache.h` and `VideoFramesAwaitingOutput` are gone. | Build; the D3D12VA twins. |
| `LibMediaCodecs: Remove the C interface onto C++ video decoders` | `DecoderFFI.{h,cpp}`, `Rust/src/ffi.rs` | The C++ video decoder half of the interface is gone; `shared_memory_of`'s Windows branch stays for the frame pool. | Build; `libmediadecoders_rust-test`, `mediaserver_service-test`. |

## Next round (2026-12-11): what the VA-API and Vulkan ports (S8) change on Windows

Commits on top of `6c10c7c5330`; the Linux notes have the full list. Type-checked for `x86_64-pc-windows-msvc` at every
commit that changes Rust (same matrix as before, zero diagnostics). What Windows compiles of it:

| Commit | File | What changed | Verify |
|---|---|---|---|
| `ac48db8dfeb` | `FFmpeg/FFmpegHardwareDecoderShim.{h,cpp}`, `Rust/src/ffmpeg/ffmpeg_hardware_decoder_shim.rs` | `LadybirdMediaFFmpegHardwareSurface` grows a dma-buf part (16 -> 120 bytes, asserted on both sides); D3D12VA still fills only `kind` and `texture`. New VA-API C functions return false on Windows. `FFmpegHardwareDecoderShim.cpp` moved from the `WIN32` list to `WIN32 OR (LINUX AND NOT ANDROID)`. | Build; the D3D12VA twins (`ffmpeg_d3d12va_video_decoder::tests`). |
| `6cef6a54787` | same, `FFmpegHardwareDecoderSession.cpp`, `Rust/src/ffmpeg/ffmpeg_hardware_video_decoder.rs` | `LadybirdMediaFFmpegHardwareCompletedFrame` grows `copy` and `copy_surface` (24 -> 152 bytes); `completed_frame()` sets them empty, so D3D12VA is unchanged. New Vulkan C functions return false on Windows. | Build; the D3D12VA twins. |
| `8ae7eb32cbb` | `Services/VideoDecoderServer/main.cpp`, `Rust/src/entry.rs`, LibMediaCodecs CMake | `HardwareVideoDecoders`, `DecoderRegistrations`, `DecoderRegistrationsFFI` deleted; `video_decoder_server_initialize` takes no C++ decoder list (it was empty on Windows). The MediaServer's platform software decoders are the crate's (Media Foundation software mode first, as before). | Build; ladybird-video starts and decodes with Media Foundation and D3D12VA; `mediaserver_service-test`. |
| `ac53fa74504` | `Libraries/LibMediaCodecs/CMakeLists.txt` | LibMediaCodecs links `dxguid` only: no `mfplat`, `mfuuid`, or delay-loaded `ole32` (no C++ in LibMediaCodecs calls Media Foundation or COM; the Rust decoders bind them through the windows crate, which links its own import libraries). | LibMediaCodecs links (no unresolved `MF*`/`Co*`/`IID_*` symbols); MediaServer and ladybird-video still decode through Media Foundation. |


## Next round (2026-12-11, later): the FFmpeg hardware decoder shim and D3D12VA in Rust (S7b)

Commits on top of `5c7764b747d` (the earlier notes commit). The two `fixup!` commits are not autosquashed; leave them
for the owner's autosquash.

| Commit | Stage | What |
|---|---|---|
| `393f24b5668` | Task 0a | `fixup!` of "LibCore: Add event loop handles and AnonymousBuffer to the Rust crate": allow-list entry for `event_loop_handle.rs:CURRENT_THREAD` in `Meta/Linters/check_rust_process_wide_state.py`. No code change. |
| `c49fddf3a9b` | Task 0b | `fixup!` of "LibWeb+LibMediaClient: Export the Rust FFmpeg audio decoder to C++": `ffi/tests.rs` and `ffmpeg_video_decoder/tests/vp9_decode.rs` are gated on `platform-decoders`, so `cargo clippy -p libmediadecoders_rust --no-default-features --all-targets --cfg cpp_media_libraries` compiles. |
| `1ee07e2e959` | S7b | C++: `FFmpeg/FFmpegHardwareDecoderShim.{h,cpp}` (the C interface), `FFmpeg/FFmpegHardwareDecoderSession.{h,cpp}` (the FFmpeg-facing half of `FFmpegHardwareVideoDecoder`, in `FFMPEG_ABI_NAMESPACE`), and a D3D12VA session + backend added to `FFmpeg/FFmpegD3D12VAVideoDecoder.cpp` beside the C++ decoder. Both new .cpp files are in the `WIN32` source list only. |
| `5c57933b037` | S7b | Rust: `ffmpeg/ffmpeg_hardware_decoder_shim.rs` (bindings), `ffmpeg/ffmpeg_hardware_video_decoder.rs` (1:1 port of the decoder logic), `ffmpeg/ffmpeg_d3d12va_video_decoder.rs` (policy) with `ffmpeg_d3d12va_video_decoder/tests.rs` (twins of the 8 D3D12VA cases of `TestD3D12Decode`), two helpers added to `tests/hardware_decode_test_harness.rs`. Not registered. |
| `f049c1dc8b9` | S7b | Registers the Rust D3D12VA decoder in `hardware_video_decoders()` after the Rust Media Foundation one (the decoder server hosts the Rust list before the C++ list, so it comes before the C++ D3D12VA decoder, which stays registered). Adds the `#[ignore]` differential check and the test-only `ladybird_media_hardware_video_decoders()` again. |
| `ccee2643ef7` | S7b | Deletes the C++ D3D12VA decoder class, `FFmpegD3D12VAVideoDecoder::{capabilities,try_create}`, its registration (the Windows branch of `HardwareVideoDecoders.cpp` is gone; LibMediaCodecs registers no hardware decoder on Windows), `Tests/LibMedia/TestD3D12Decode.cpp` (only D3D12VA cases were left), the differential check and the test-only C function. The session stays in `FFmpegD3D12VAVideoDecoder.cpp`. |

Type-checked for `x86_64-pc-windows-msvc` and `x86_64-unknown-linux-gnu` at each commit that changes Rust
(`cargo check`/`cargo clippy`, `--all-targets`, `-Dwarnings`, plain and with `--cfg cpp_media_libraries`, for
`libmediadecoders_rust`, `mediaserver_service`, `videodecoderserver_service`, `libmediaclient_rust`, `libcore_rust`, and
`-p libmediadecoders_rust --no-default-features`): zero diagnostics. No Windows C++ was compiled. The generic C++
(`FFmpegHardwareDecoderShim.cpp`, and `FFmpegHardwareDecoderSession.cpp` with `-DUSE_VULKAN_DMABUF_IMAGES` to pass its
guard) was syntax-checked on macOS with the build's warning flags against the bundled FFmpeg 7.x headers;
`FFmpegD3D12VAVideoDecoder.cpp` only by reading it against `libavutil/hwcontext_d3d12va.h` (same fields the C++ decoder
used: `AVD3D12VAFrame::{texture, subresource_index, sync_ctx.fence, sync_ctx.fence_value}`,
`AVD3D12VAFramesContext::heap_flags`, `AVD3D12VADeviceContext::{device, video_device}`).

### What to build and run, per commit

    python Meta\ladybird.py build
    ninja -C Build\release libmediadecoders_rust-test
    set LADYBIRD_BUILD_DIRECTORY=%CD%\Build\release
    set LADYBIRD_LIBRARY_DIRECTORY=%CD%\Build\release\lib
    set PATH=%CD%\Build\release\bin;%PATH%

- At `1ee07e2e959`: the build (new C++ only; nothing calls it yet). Watch for: the `static_assert`s in
  `FFmpegHardwareDecoderShim.cpp` (struct sizes 24/24/24/16), `1uz` in `failure()`, designated initializers, and
  `FFmpegHardwareDecoderSession.h` being included by `FFmpegD3D12VAVideoDecoder.cpp` (it pulls in
  `FFmpegDecoderShim.h`, hence `LibAudio/ChannelMap.h`).
- At `5c57933b037`: `TestLibMedia` (the C++ `TestD3D12Decode` still exists, compare it with the Rust twins), and

      cargo test --locked --offline -p libmediadecoders_rust --lib ffmpeg_d3d12va_video_decoder -- --nocapture

  Twins, same names: `ffmpeg::ffmpeg_d3d12va_video_decoder::tests::{vp9_frames_are_shared, av1_frames_are_shared,
  vp9_frames_of_odd_size_are_shared, av1_frames_of_odd_size_are_shared,
  vp9_keyframe_size_change_continues_in_a_new_codec_context, vp9_inter_frame_size_change_needs_another_decoder,
  av1_sequence_with_larger_frames_continues_in_a_new_codec_context,
  frames_carry_the_high_dynamic_range_metadata_in_their_bitstream}`. They skip (printing why) exactly where the C++ ones
  did: no device, a codec the features or FFmpeg or the driver refuse (`NotImplemented` before the first frame), or a
  driver that cannot export. Their factory also calls `load_bundled_ffmpeg()` (the C++ suite loads it in
  `LoadBundledFFmpeg.cpp`). If parallel test threads on one device misbehave, rerun with `-- --test-threads=1` and tell
  the owner.
- At `f049c1dc8b9` only (gone in the next commit), the differential check. Build this commit first
  (`ninja -C Build\release LibMediaCodecs LibCore`), then:

      cargo test --locked --offline -p libmediadecoders_rust --lib ffmpeg_d3d12va_video_decoder::differential_check -- --ignored --nocapture

  `cpp_and_rust_d3d12va_video_decoders_produce_identical_output` takes the C++ decoder as the first of
  `ladybird_media_hardware_video_decoders()` (on Windows that list is only D3D12VA), sets up the features and the
  device, and runs both decoders in lockstep over every video track under `Tests/LibMedia` and `Tests/LibWeb` that the
  C++ capabilities accept, in the four scenarios of the Media Foundation check (whole stream; flush, then the first 5
  samples without end of stream; flush, then from the first keyframe after the middle; flush, then the whole stream with
  the first 3 samples as `Reference`). It compares capabilities, creation result, name, each `receive_coded_data`
  category, and per frame timestamp, duration, size, bit depth, subsampling, color metadata, alpha type, texture DXGI
  format and size, surface size and format name. Expect "frames compared" lines for the VP9 and AV1 files
  (`vp9_in_webm.webm`, `av1_in_webm.webm`, the odd-size, resize and HDR files). Pixels are not compared. Any difference
  is a porting bug: fix the Rust (as a `fixup!` of `5c57933b037`) or the session (as a `fixup!` of `1ee07e2e959`).
- At `ccee2643ef7` (and the tip): the build, `TestLibMedia` (no Windows hardware cases left in it),
  `libmediadecoders_rust-test`, `python Meta\ladybird.py run test-web -f media` and `-f video`.

### What to check by hand

- VP9 and AV1 play on the GPU through the decoder server, and the debug info names "D3D12VA (FFmpeg VP9, bundled)" /
  "D3D12VA (FFmpeg AV1, bundled)"; H.264/HEVC still go to "Media Foundation (Direct3D 12)".
- HDR AV1 (`Tests/LibMedia/av1_hdr_metadata_in_webm.webm`) keeps its mastering display and light levels: the Rust decoder
  reads them from the bitstream when it is given plain frames, and takes the client's metadata
  (`receive_analyzed_coded_data`) in the decoder server.
- A stream that changes size on a keyframe (VP9 resize, an AV1 quality switch to a larger sequence) continues in a new
  codec context without a visible glitch beyond the switch; a size change on an inter frame makes the decoder answer
  `NotImplemented` and the next decoder (software) takes over.
- Handle counts of ladybird-video stay flat over long VP9/AV1 playback. Each texture's NT handle is created once per
  texture of a frames context (in the Rust `VideoSurfaceCache`, cleared when the frames context changes) and closed when
  the last Rust `VideoSurface` holding it drops. The `AVFrame` of each frame handed out is freed (through
  `ladybird_media_ffmpeg_hardware_frame_release`) when the frame's storage is released, on whichever thread does that.
- Fallback without a device: `capabilities` answers none; the C++ session would `VERIFY` on a missing device, but
  `try_create` checks capabilities (and so the device) first.
- With the sandbox on: nothing new is opened after startup; the device context is still made lazily on first use, as
  before.

### Shape of the shim (for review)

Session functions on the caller's thread: `send_packet`, `send_end_of_stream`, `receive_frame` (frame held until
`discard_received_frame` or `take_received_frame`), `codec_context_must_be_replaced`, `pixel_format_error`,
`create_replacement_codec_context`, `replace_codec_context`, `flush`. On the completion thread: `complete_frame` (D3D12VA:
subresource check, `SetEventOnCompletion(value, nullptr)`, `end_process_if_removed`, returns size, bit depth and the
texture pointer as surface key), `use_frames_context_of` (the frames-context reference that `cached_surface_for_frame`
kept), `export_frame` (D3D12VA: the texture pointer, which Rust shares through its own `D3D12VideoDevice::share_texture`).
Failures carry a `kmalloc`ed description that Rust frees through `ladybird_media_ffmpeg_hardware_result_release` (the
Rust `FFmpegHardwareResult` does it on drop).

### Where I was unsure

- The replacement protocol is split into `send_end_of_stream` + receiving in Rust, `create_replacement_codec_context`,
  waiting in Rust until no decode is in progress, `replace_codec_context`; same order as `replace_codec_context()` in C++.
  The old and the new context briefly coexist, as in C++.
- `use_frames_context_of` takes the new frames-context reference before Rust clears its surface cache; C++ cleared the
  cache first. The cached surfaces do not depend on the frames context, so this should not matter.
- The session object is used from two threads (caller and completion), with the same member split as the C++ decoder
  had; `FFmpegHardwareCompletionSide` is the Rust face for the completion thread and holds a raw pointer, valid because
  the decoder stops the completion thread before dropping the session.
- `FFmpegHardwareVideoDecoder.{h,cpp}` are still compiled on Windows. The class has no Windows user any more, but the
  helpers in it (`hardware_capable_decoder`, `frames_context_of`, `bit_depth_of`, `shared_device_context`) are used by the
  session; they move when the class is deleted after VAAPI and Vulkan. `HardwareDecodeTestHarness.h`'s Windows branch
  has no user either; left for that deletion.
- The C++ `MAX_FRAMES_DECODING` (2) of D3D12VA lives in the session (`maximum_frames_decoding`), not in Rust.
- Surface ids of shared textures are a hash of the texture pointer (as in the Rust Media Foundation decoder) where C++
  used `get_random<u64>()`.
- The Rust decoder's `flush` also calls `bitstream_analysis.forget_stream()`, like the other Rust decoders.
- `LibMediaCodecs` still links `mfplat mfuuid` and delay-loads `ole32.dll` (see the previous round); not touched.

## Next round (2026-12-11): Media Foundation video in Rust (S7a), and two carried checks

Commits, on top of the notes commits (the four `Meta: ... notes ...` commits ending at `5d678f0d423`):

| Commit | Stage | What |
|---|---|---|
| `245d5dd5131` | S7a | Rust `DecodeCompletionQueue` and `VideoSurfaceCache` (`libmediadecoders_rust::{decode_completion_queue, video_surface_cache}`), beside the C++ ones that the FFmpeg hardware decoders keep using. 3 unit tests (no C++ counterpart exists), which run on every platform. |
| `3a6885d26f4` | S7a | Port of `WindowsMediaFoundationVideoDecoder` to `libmediadecoders_rust::windows_media_foundation::windows_media_foundation_video_decoder` (both modes), `direct3d12::d3d12_video_device` (the Rust face of the C++ device), `gpu_device_failure`, `platform_features`; C++ `PlatformFeaturesFFI.{h,cpp}` (all platforms) and two C functions in `Direct3D12/D3D12VideoDevice.{h,cpp}`; Rust twins of the C++ tests. Not registered yet. |
| `e37f95db17b` | S7a | Registers the Rust decoder ahead of the C++ one (software: first entry of the MediaServer's platform software decoders; Direct3D 12: in `hardware_video_decoders()` of the Rust crate, which the decoder server hosts before the C++ list). Adds the `#[ignore]` differential checks and the test-only C function `ladybird_media_hardware_video_decoders()`. |
| `e7d76cd81a4` | S7a | Deletes the C++ decoder, `WindowsMediaFoundation.{h,cpp}` (only it used them), its two registrations, `TestWindowsMediaFoundationDecode.cpp`, the Media Foundation cases of `TestD3D12Decode.cpp`, the differential checks and `ladybird_media_hardware_video_decoders()`. |

Everything was type-checked for `x86_64-pc-windows-msvc` and `x86_64-unknown-linux-gnu` at each of these commits
(`cargo check` and `cargo clippy`, `--all-targets`, `-Dwarnings`, plain and with `--cfg cpp_media_libraries`, for
`libmediadecoders_rust`, `mediaserver_service`, `videodecoderserver_service`, `libmediaclient_rust`: zero
diagnostics), and `cargo clippy -p libmediadecoders_rust --no-default-features` (the LibWeb copy) for Windows. No
Windows C++ was compiled. `PlatformFeaturesFFI.cpp`, `DecoderRegistrationsFFI.cpp`, `DecoderRegistrations.cpp` and
`HardwareVideoDecoders.cpp` compiled on macOS. Pre-existing and not touched: `cargo clippy -p libmediadecoders_rust
--no-default-features --all-targets` with `--cfg cpp_media_libraries` fails, because `ffi/tests.rs` and
`ffmpeg_video_decoder/tests/vp9_decode.rs` import `decoder_registrations`, which that feature leaves out.

### Carried from the previous round: check these first

1. Build and run the client crate's Rust test target: `ninja -C Build\release libmediaclient_rust-test`. The crate now
   depends on `libmediadecoders_rust` (without `platform-decoders`), and link.exe rejects unresolved symbols even in
   code that is never called (the rule that broke the other `-test` targets before). If it fails to link on a
   `ladybird_media_ffmpeg_*` or `ladybird_media_video_frame_pool_*` symbol, the test target needs `mediacodecs` among
   the libraries `link_lagom_libraries` gives it.
2. Run the WebRTC tests: `python Meta\ladybird.py run test-web -f WebRTC`. Received PCMU/PCMA/Opus now decode through the
   Rust FFmpeg decoder (`media-element-playback.html` and `audio-loopback.html` fail if that breaks).

### What to build and run, per commit

    python Meta\ladybird.py build
    ninja -C Build\release libmediadecoders_rust-test mediaserver_service-test
    ctest --test-dir Build\release -j8 --output-on-failure

By hand, with the C++ libraries (as the `-test` targets do; DLLs on `PATH`):

    set LADYBIRD_BUILD_DIRECTORY=%CD%\Build\release
    set LADYBIRD_LIBRARY_DIRECTORY=%CD%\Build\release\lib
    set PATH=%CD%\Build\release\bin;%PATH%
    cargo test --locked --offline -p libmediadecoders_rust --lib windows_media_foundation_video_decoder -- --nocapture
    cargo test --locked --offline -p libmediadecoders_rust --lib decode_completion_queue

- At `3a6885d26f4`: the build (new C++: `PlatformFeaturesFFI.cpp`, the two C functions at the end of
  `D3D12VideoDevice.cpp`), the Rust tests above, and `TestLibMedia` (the C++ twins still exist here, so both sets
  can be compared). The Rust twins, same names as the C++ cases:
  `windows_media_foundation::windows_media_foundation_video_decoder::tests::{avc_in_mp4_with_reordered_frames,
  avc_in_matroska, hevc_10bit, h264_reference_only_frames_are_decoded_but_not_produced,
  flush_restarts_decoding_from_a_keyframe, hevc_frames_carry_the_high_dynamic_range_metadata_in_their_bitstream,
  hevc_frames_carry_their_own_hdr10_plus_scene_peaks, hevc_frames_carry_their_own_dolby_vision_scene_peaks}` and
  `...::tests::d3d12_decode::{h264_frames_are_shared,
  h264_keeps_decoding_while_the_most_frames_the_budget_allows_are_held,
  h264_input_given_while_the_most_outputs_wait_is_decoded_once_they_are_taken, h265_10_bit_frames_are_shared,
  h264_size_change_keeps_reordered_frames, h265_size_change_keeps_reordered_frames,
  h265_stream_that_shrinks_below_the_texture_size_needs_another_decoder}`. Like the C++ ones, they skip (and print
  why) when Media Foundation has no decoder for the codec or no Direct3D 12 device can be created. The Direct3D 12
  ones run over `crate::tests::hardware_decode_test_harness` (a port of the parts of `HardwareDecodeTestHarness.h`
  that they use). Rust runs tests in parallel threads, unlike the C++ suite: the device and the features are set up
  once, under a mutex, by the test-only C functions `ladybird_media_d3d12_video_device_create_for_testing()` and
  `ladybird_media_initialize_video_decoder_server_features_for_testing()`. If the parallel decoders on one device
  misbehave, run with `-- --test-threads=1` and tell the owner.
- At `e37f95db17b` only (deleted in the next commit), the differential checks. They need the C++ decoder, so build
  this commit first (`ninja -C Build\release LibMediaCodecs LibCore`), then:

      cargo test --locked --offline -p libmediadecoders_rust --lib windows_media_foundation::differential_check -- --ignored --nocapture

  `cpp_and_rust_media_foundation_software_video_decoders_produce_identical_output` finds the C++ software decoder as
  the first of `ladybird_media_platform_software_video_decoders()`, and
  `cpp_and_rust_media_foundation_direct3d12_video_decoders_produce_identical_output` the C++ Direct3D 12 one as the
  first of `ladybird_media_hardware_video_decoders()` (a test-only C function at this commit), after setting up the
  features and the device. For every video track of every media file under `Tests/LibMedia` and `Tests/LibWeb` that
  the C++ decoder's capabilities accept, both decoders run in lockstep through four scenarios (whole stream; flush,
  then the first 5 samples without end of stream; flush, then from the first keyframe after the middle; flush, then
  the whole stream with the first 3 samples as `DecodeIntent::Reference`). After every sample and after end of
  stream, every frame either hands out (waiting while `has_any_decode_in_progress()`) is compared exactly:
  capabilities, creation result, name, each `receive_coded_data` result category, and per frame the timestamp,
  duration, size, bit depth, subsampling, color metadata (`{:?}`), alpha type, and in software a hash of the whole
  pixel buffer, on the device the texture's DXGI format and size and the surface's size and format name. Pixels on
  the device are not compared (no readback was written). Expect "frames compared" lines for `avc.mp4`,
  `avc_in_matroska.mkv`, `hevc_10bit.mp4`, the HDR HEVC files, `h264_keyframe_resize.mkv`, `h265_keyframe_resize.mkv`
  and whichever H.264/HEVC files are under `Tests/LibWeb`. Media Foundation is deterministic for the same input, and the Rust
  copy reproduces the C++ copy byte for byte (P010 shifted down by 6), so any difference is a porting bug. Fix the
  Rust decoder (as a `fixup!` of `3a6885d26f4`) until both pass, then go to the tip.
- At `e7d76cd81a4`: the build, `TestLibMedia` (`TestD3D12Decode` now has only its D3D12VA cases), the Rust tests,
  `mediaserver_service-test` (the MediaServer's platform software decoders are now the Rust decoder followed by the
  empty C++ set), and `python Meta\ladybird.py run test-web -f media` and `-f video`.

### What to check by hand

- H.264 and HEVC play in software in the MediaServer (hardware decoding off, or no GPU), and the debug info names
  "Media Foundation"; on the GPU through the decoder server, "Media Foundation (Direct3D 12)".
- HDR HEVC (`Tests/LibMedia/hevc_hdr_metadata_in_sei.mp4`, the HDR10+ and Dolby Vision files) keeps its metadata in both
  modes: the Rust decoder takes it from `VideoBitstreamAnalysis` when it reads the frame itself, and from the metadata
  the client sends (`receive_analyzed_coded_data`) in the decoder server.
- Handle counts of ladybird-video and the MediaServer stay flat over long H.264/HEVC playback on the GPU. Each shared
  texture's NT handle is created once per texture (cached in `VideoSurfaceCache` until the format changes or a
  flush) and closed when the last `VideoSurface` holding it drops; the event handle is closed with the decoder.
- Fallback: with no Direct3D 12 device (no `--gpu-device`, or creation failed), `capabilities(..., Direct3D12)` answers
  none and the decoder server falls through to D3D12VA/software; a stream that shrinks below 144 pixels on the GPU
  ends with `NotImplemented` and the next decoder takes over.
- The in-box H.264 decoder does not stall when 8 frames are held (the budget) and 4 more wait.

### `windows`-crate calls whose shape differs from the C++ call (checked against `windows-0.62.2`)

Features added to `libmediadecoders_rust` (`Cargo.lock` unchanged: same crate, same version): `Win32_Graphics_Direct3D12`,
`Win32_Graphics_Dxgi_Common`, `Win32_Security` (the attribute parameters of `CreateEventW` and `CreateSharedHandle`
are behind it), `Win32_System_Threading`.

1. `MFSetAttributeSize`/`MFGetAttributeSize` are inline helpers of `mfapi.h`, not in the crate: the Rust calls
   `SetUINT64`/`GetUINT64(&MF_MT_FRAME_SIZE)` with `(width << 32) | height`, which is what the helpers do.
2. `MFCreateDXGIDeviceManager(&mut u32, &mut Option<IMFDXGIDeviceManager>) -> Result<()>`; a success without a manager
   is treated as the failure.
3. `IMFDXGIDeviceManager::ResetDevice(device.device(), token)`: the `&ID3D12Device` goes as `Param<IUnknown>`.
4. `ProcessMessage(MFT_MESSAGE_SET_D3D_MANAGER, device_manager.as_raw() as usize)`: the raw interface pointer, as the
   C++ `reinterpret_cast<ULONG_PTR>(&device_manager)`; no reference is transferred by the call itself.
5. `IMFDXGIBuffer::GetUnknown(&MF_D3D12_SYNCHRONIZATION_OBJECT, &IMFD3D12SynchronizationObjectCommands::IID, &mut raw)`
   and `GetResource(&ID3D12Resource::IID, &mut raw)`, then `from_raw` (takes the reference, like `IID_PPV_ARGS` into a
   `ComPtr`). A null pointer with success is treated as the failure (C++ did not check).
6. `GetSubresourceIndex() -> Result<u32>`, compared with `Ok(0)`.
7. `CreateEventW(None, false, false, PCWSTR::null()) -> Result<HANDLE>`, also checked with `is_invalid()`; the handle is
   owned by a `ReadyEvent` that `CloseHandle`s it on drop (C++ `~Transform`). `WaitForSingleObject(event, INFINITE)`
   returns a `WAIT_EVENT` compared with `WAIT_OBJECT_0`.
8. `GetBlob(&MF_MT_MINIMUM_DISPLAY_APERTURE, &mut [u8; size_of::<MFVideoArea>()], None)`, then `read_unaligned` into an
   `MFVideoArea` (C++ passed the struct's bytes).
9. `buffer.cast::<IMF2DBuffer>()` (QueryInterface, as `buffer.As`), `Lock2D(&mut *mut u8, &mut i32)`, `Unlock2D()`,
   `Lock(&mut p, None, Some(&mut length))`, `Unlock()` in a `ScopeGuard`.
10. `GetSampleTime()`/`GetSampleDuration()` return `Result<i64>`; `unwrap_or(0)` matches the C++ locals that were 0
    before the unchecked calls. `GetGUID(&MF_MT_SUBTYPE)` falls back to `GUID::zeroed()` (C++ `GUID_NULL`).
11. `ID3D12Device::CreateSharedHandle(texture, None, GENERIC_ALL.0, PCWSTR::null()) -> Result<HANDLE>`; the handle is
    adopted into an `OwnedHandle` inside the `libipc_rust::wire::File` of the Rust `VideoSurface` (C++
    `Core::Handle::adopt`). An error is formatted with the crate's `Display` ("message (0x...)") instead of
    `Error::from_windows_error`.
12. `GetDeviceRemovedReason` is called through the vtable to get the raw `HRESULT`, compared with `S_OK` as the C++ does
    (the crate's wrapper returns `Ok` for every non-negative `HRESULT`).
13. The process's device is borrowed with `ID3D12Device::from_raw_borrowed` from the pointer that
    `ladybird_media_d3d12_video_device()` lends (no AddRef/Release); the C++ device is never destroyed.
14. `ProcessInput(0, &sample, 0)` with an AddRef'd clone of the pending sample (the C++ copied the `ComPtr` too). The
    completion thread clones each `DecodedOutput` (one AddRef/Release of the `IMFSample` per frame) where the C++
    moved it out of the queue entry.
15. Surface ids: `RandomState::new().hash_one(texture pointer)` where the C++ used `get_random<u64>()`.
16. As in the audio decoder (item 10 of section 1 below): every failing `HRESULT` goes through
    `windows_result::Error::from`, which calls `GetErrorInfo()`, including the expected `MF_E_NOTACCEPTING` and
    `MF_E_TRANSFORM_NEED_MORE_INPUT`.

### Deviations from 1:1 (by design)

- `D3D12VideoDevice::the()` is checked (`if let Some`) where the C++ dereferenced it unconditionally: in
  `wait_until_decoded`, `give_pending_input_to_transform`, `collect_available_outputs` (only end-process checks),
  `create_device_manager` and the export in `share_output_texture` (an error). In Direct3D 12 mode the device exists.
- `OutputFormat::subtype` is left out (the C++ wrote it and never read it).
- The decoder holds a `VideoBitstreamAnalysis`: `receive_coded_data` reads the frame's metadata itself and
  `receive_analyzed_coded_data` takes the sender's, like the other Rust decoders; `flush` forgets the stream.
- `Transform` is built once the `IMFTransform` exists; the event is created first and moved into it.
- The pixel copy asserts that each destination line is inside its plane, and the layout inside the slot; the C++
  used unchecked pointers into a span it had sliced (which `VERIFY`s).
- Capabilities are memoized in one `LazyLock<Mutex<HashMap<CodecID, bool>>>` (`SUPPORT_BY_CODEC`, on the linter's
  allow-list); the C++ had a function-local mutex and map keyed by `u32`.
- The Rust `DecodeCompletionQueue::start` moves the completer into the thread instead of storing it.

### Where I was unsure

- Whether the in-box decoders hand out `IMF2DBuffer`s with a positive pitch (else "Bottom-up ... not supported", as
  in C++), and whether `MFT_OUTPUT_STREAM_PROVIDES_SAMPLES` holds for the D3D12 transform (the shared helpers decide).
- Thread use: the transform is created and fed on the producer's (MediaServer) or the decoder server's decode
  thread, and the completion thread waits on `IMFSample`s it is handed, all in the MTA that `CoIncrementMTAUsage`
  keeps (same as the C++). The decoder is `unsafe impl Send`, not `Sync`.
- `LibMediaCodecs` still links `mfplat mfuuid` and delay-loads `ole32.dll` although no C++ in it calls Media
  Foundation or COM any more; left alone. Remove them if the build is happy without.
- The comment "Media Foundation decodes H.264 and HEVC on the GPU, and FFmpeg decodes VP9 and AV1 there." stays above
  the C++ hardware list in `HardwareVideoDecoders.cpp`, which now holds only D3D12VA; the Media Foundation entry is in
  the Rust list.
- The C++ set of platform software decoders (`DecoderRegistrations.{h,cpp}`, `ladybird_media_platform_software_video_decoders`
  and the MediaServer's `decoders::ffi::platform_software_video_decoders`) is now empty everywhere and could go, as
  the audio set did in `7608e599b4b`; not done.


Branch `libmedia-rust-port`. Range: `79f0a567f1a..926fa08029e` (29 commits). Everything below was written on a Mac and
only type-checked for `x86_64-pc-windows-msvc` (`cargo check` and `cargo clippy`, plain and with
`--cfg cpp_media_libraries`, `-Dwarnings`, `--all-targets`, for `libmediadecoders_rust`, `mediaserver_service`,
`videodecoderserver_service`: zero errors). No C++ in the range was compiled for Windows, nothing was linked or run.

Do not rewrite these commits; add fixes on top (or as `fixup!` commits of the commit at fault, if the owner prefers).

Follow-ups on top, also only type-checked for Windows (same `cargo check`/`cargo clippy` matrix, now also for
`libipc_rust` and `libaudio_rust`, zero errors, no `-A` of any lint): `7608e599b4b` removes the C++ audio decoder
path that Rust used (see the `7608e599b4b` row in section 2), `be97e7888d7` (fixup of `be97e7888d7`) shares the
linking of the C++ libraries of the Rust unit tests, `154fa5d90b9` (fixup of `154fa5d90b9`) fixes the disallowed
`std::slice::from_raw_parts` in `transport_handle_ffi.rs`. The tip is `154fa5d90b9`.

## Results on Windows (2026-12-11)

Verified on Windows 11 with clang-cl, `Build/release`, branch `libmedia-rust-port-windows-verification` (off
`899e2bc5fbf`). The fixes are three commits on that branch, meant to fold into `libmedia-rust-port`:

- `Meta+LibAudio+LibMedia+MediaServer: Link Rust unit tests on Windows`: none of the `<crate>-test` targets linked.
  `has_lagom_library` only knew `.so`/`.dylib` and was given the DLL directory (`bin`), not that of the import
  libraries (`lib`); now it looks for `lagom-<name>.lib`, CMake passes `$<TARGET_LINKER_FILE_DIR:...>`, and
  `test_rust_crate` prepends the runtime directory to `PATH`. link.exe also rejects unresolved symbols in unused code
  (the `ipc_handle_broker_*` calls of `libipc_rust`, so `ipc` is linked; `libaudio_rust` links `core` and `ipc` with
  no `audiotestsupport`, which is `NOT WIN32`), and rejects duplicates of import-library symbols (libmedia_rust's
  `test_stubs` are left out under `cfg(cpp_media_codecs)` when lagom-mediacodecs is linked; MediaServer's test target
  sets `LADYBIRD_LINKS_AK=1` so `ak` does not compile its own `ladybird_math_*`). Fold into `be97e7888d7`.
- `LibCore: Leave a thread-bound value alone once thread-locals are gone`: Windows destroys lagom-core's C++
  thread-locals after Rust's, so `ThreadBound::drop` called `std::thread::current()` with no thread-locals left and
  aborted the MediaServer tests (`a_local_task_of_a_loop_that_is_gone_does_not_run`). Predates the range.
- `LibCore+MediaServer+VideoDecoderServer: End the Rust servers at once`: both Rust entries used `libc::_exit`, which on
  Windows is `ExitProcess` and hung in DLL detach, so a MediaServer whose last renderer left never died and never
  answered the Browser. `media-server-reconnects-after-it-exits` timed out every time and took ~28 media tests with
  it. Now `TerminateProcess`, as C++ `Core::Process::terminate_immediately`. MediaServer half predates the range
  (`86073636788`); VideoDecoderServer half is `2178695fd91`.

What passed (with those fixes):

- At `87032107f64`: full build; `TestLibMedia` (all suites, including the 8 `TestWindowsMediaFoundationAudioDecode`,
  `TestWindowsMediaFoundationDecode`, `TestD3D12Decode`); `libmediadecoders_rust-test` 38 passed, including the 8
  Rust WMF tests; the differential check: 13 AAC files, `0 of 4271104 samples differ`; `mediaserver_service-test`
  326 passed, including `ffmpeg_decoder_capabilities`, vorbis `input_after_the_end_of_stream_is_rejected_until_flushed`,
  `the_audio_decoders_decode_into_blocks` and all `remote_video_decoder::tests::real_server` tests.
- At the tip: full build; `libmediadecoders_rust-test` 38, `mediaserver_service-test` 326, `libaudio_rust-test` 38,
  `cargo test --release -p libcore_rust` 25; `test-web -f media` 307 passed / 2 skipped, `-f audio` 94 passed;
  `cargo clippy -D warnings --all-targets` of every changed crate, `cargo fmt --check`, the Rust linters.
- ctest at the tip: `TestLibMedia` passes. `Wasm` (needs `LADYBIRD_SOURCE_DIR`), `test-js-jit` (one stack-limit
  mismatch) fail for reasons outside the range; the LibWeb run's timeouts were the reconnect hang above.
- `ladybird-media.exe` now imports `combase.dll`, `mfplat.dll` and `oleaut32.dll` at load (raw-dylib), where the C++
  delay-loaded `ole32.dll`. None of the three imports `user32`/`gdi32` statically, and `ladybird-render.exe`
  (WebContent, what the delay load was for) and `ladybird-video.exe` import none of them, so nothing was changed.

Corrections to the notes below: there is no `videodecoderserver_service-test` target (the crate has no unit tests; the
MediaServer's `real_server` tests run it in-process). `Tests/LibWeb/WPT/wpt/webcodecs/sfx.adts` does not exist. The
library directory for a hand-run `cargo test` is `Build\release\lib`, with `Build\release\bin` on `PATH`. Not done
here: manual playback checks (handle counts over long hardware-decoded playback, H.265 with an extra layer through the
VideoDecoderServer, the debug info naming "Media Foundation").

## 0. Order of work

1. Build the tree at `87032107f64` (S4 registration commit: Rust and C++ Media Foundation audio decoders both present).
2. Run the S4 tests and the differential check there (section 1). Fix the Rust decoder until the check passes.
3. Build the tip `926fa08029e` (C++ audio decoder deleted), run everything in section 3.

Build (from a VS developer prompt, as usual for this checkout):

    python Meta\ladybird.py build
    ninja -C Build\release libmediadecoders_rust-test mediaserver_service-test libaudio_rust-test
    ctest --test-dir Build\release -j8 --output-on-failure

`<crate>-test` targets run `cargo test --lib` with `LADYBIRD_BUILD_DIRECTORY`/`LADYBIRD_LIBRARY_DIRECTORY` set, which is
what turns on `cfg(cpp_media_libraries)`. Without them the C++-dependent tests (all decoder tests) are left out
silently.

## 1. S4: Media Foundation audio decoder in Rust (my commits)

Commits:
- `bdd7eebfc1f` LibMediaCodecs: Port the Media Foundation audio decoder to Rust
- `87032107f64` LibMediaCodecs+MediaServer: Decode AAC with Media Foundation from Rust
- `926fa08029e` LibMediaCodecs: Remove the C++ Media Foundation audio decoder

Files:
- `Libraries/LibMediaCodecs/Rust/Cargo.toml`: `[target.'cfg(windows)'.dependencies] windows = "0.62"` (0.62.2 in the
  lock, as the Compositor) with `Win32_Foundation`, `Win32_Media_MediaFoundation`, `Win32_System_Com`. `Cargo.lock`
  gains only the edge `libmediadecoders_rust -> windows 0.62.2`.
- `Libraries/LibMediaCodecs/Rust/src/windows_media_foundation/mod.rs`: port of the helpers of
  `WindowsMediaFoundation.{h,cpp}` that the audio decoder uses (all of them: `sample_time_from_duration`,
  `duration_from_sample_time`, `media_foundation_is_started`, `create_decoder_transform`,
  `set_first_acceptable_output_type`, `create_input_sample`, `OutputStreamInfo`/`output_stream_info`,
  `ProcessedOutput`/`process_output`). The C++ copies stay for the C++ video decoder, untouched.
- `.../windows_media_foundation/windows_media_foundation_audio_decoder.rs`: port of
  `WindowsMediaFoundationAudioDecoder.{h,cpp}`; decoder name string "Media Foundation".
- `.../windows_media_foundation_audio_decoder/tests.rs`: the 8 C++ test cases of
  `TestWindowsMediaFoundationAudioDecode.cpp`, same names: `decodes_aac_lc`, `discarded_output_is_dropped`,
  `he_aac_output_stays_contiguous_across_the_frames_that_sbr_delays`, `flushing_restarts_output_at_the_next_packet`,
  `a_new_configuration_takes_over_once_the_previous_output_is_written`,
  `surround_channels_are_written_in_the_order_of_their_channel_map`, `aac_without_a_configuration_is_left_to_another_decoder`,
  `input_after_the_end_of_stream_is_rejected_until_flushed`. Gated `#[cfg(all(test, cpp_media_libraries))]` inside the
  `#[cfg(windows)]` module.
- `Libraries/LibMediaCodecs/WindowsMediaFoundation/WindowsChannelMaskFFI.{h,cpp}` (new C++, Windows only, in
  `LibMediaCodecs/CMakeLists.txt` WIN32 sources): `ladybird_media_windows_channel_mask_to_channel_map(u32,
  Audio::ChannelMap*)` wraps `Audio::windows_channel_mask_to_channel_map` (LibAudio, shared with AudioServer), as
  `CoreAudioChannelLayoutFFI` does on macOS. Verify it compiles and is exported (`MEDIACODECS_API`).
- `Services/MediaServer/Rust/src/decoders/decoder_registrations.rs`: `#[cfg(windows)]` registration of the Rust decoder
  right before `ffi::audio_decoders()` (where the C++ one came first), i.e. index 0 on Windows. `7608e599b4b` removes
  `ffi::audio_decoders()`; the list is a static slice (WMF, FFmpeg on Windows).
- `87032107f64` only: `FFMPEG_AUDIO_DECODER_INDEX` is 2 on Windows in
  `Services/MediaServer/Rust/src/decoder_registrations/tests.rs` and
  `.../producers/decoded_audio_producer/tests/vorbis_decode.rs` (Rust WMF, C++ WMF, FFmpeg); back to 1 at the tip.
- `Meta/Linters/check_rust_process_wide_state.py`: allows `windows_media_foundation/mod.rs:STARTED` and
  `windows_media_foundation_audio_decoder.rs:TRANSFORM_IS_AVAILABLE`.
- Tip deletes `WindowsMediaFoundationAudioDecoder.{h,cpp}`, `Tests/LibMedia/TestWindowsMediaFoundationAudioDecode.cpp`,
  the audio registration in `DecoderRegistrations.cpp` (`audio_decoders()` now returns `{}` on every platform) and the
  differential check.

### Differential check (only at `87032107f64`; deleted at the tip)

`Libraries/LibMediaCodecs/Rust/src/windows_media_foundation/differential_check.rs`, test
`cpp_and_rust_media_foundation_audio_decoders_produce_identical_output`, `#[ignore]`, behind
`cfg(all(windows, test, cpp_media_libraries))`. It finds the C++ registration through `ladybird_media_audio_decoders()`
(the one whose capabilities accept AAC), walks every media file under `Tests/LibMedia` and `Tests/LibWeb`, and for every
audio track the C++ decoder accepts runs both decoders in lockstep: capabilities, creation result, name, each
`receive_coded_data` result category, and after every packet and after end of stream the full list of blocks
(`{sample_specification:?} {timing:?} {frame_count}` exactly, plus every sample bit-for-bit). Scenarios: whole stream;
flush and restart at n/3, 2n/3, n-2; a flush after 5 packets without end of stream; then restart at n/2. Prints a
summary, the number of differing samples and the maximum absolute difference; fails on any difference. Run:

    git checkout 87032107f64
    ninja -C Build\release LibMediaCodecs LibCore
    set LADYBIRD_BUILD_DIRECTORY=%CD%\Build\release
    set LADYBIRD_LIBRARY_DIRECTORY=%CD%\Build\release\lib
    set PATH=%CD%\Build\release\bin;%PATH%
    cargo test --locked --offline -p libmediadecoders_rust --lib windows_media_foundation -- --include-ignored --nocapture

(`--ignored` alone runs only the differential check; `--include-ignored` also runs the 8 ported tests.) Expect the
"blocks compared" lines for `aac_lc_in_matroska.mka`, `aac_5_1_in_matroska.mka`, `he_aac_in_matroska.mka`,
`aac_lc_legacy_codec_id_in_matroska.mka`, `bbb.adts`, `Tests/LibWeb/WPT/wpt/webcodecs/sfx.adts` and the MP4/M4A AAC
files. Media Foundation is deterministic for the same input, and the Rust converts i16 the same way
(`f32::from(v) / 32768.0`) and copies floats bit-for-bit, so any difference is a porting bug.

### COM and threading, established from the C++

- Nothing in the decoder path calls `CoInitializeEx`. The first `create_decoder_transform()` in a process calls
  `CoIncrementMTAUsage()` (cookie never released) and `MFStartup(MF_VERSION, MFSTARTUP_NOSOCKET)` once (C++: a
  function-local static in LibMediaCodecs; Rust: `OnceLock` in libmediadecoders_rust); `MFShutdown` is never called.
  Decoder threads never enter an apartment and are implicitly in the MTA that the usage count keeps alive.
- The Rust and the C++ copies each start once. COM counts MTA users and MF counts startups, so two starts in one process
  (MediaServer at `87032107f64` has both audio decoders; at the tip it still has the C++ WMF software video decoder
  through `platform_software_video_decoders`) are harmless.
- The audio decoder is created on the DecodedAudioProducer's decode thread (or `decode_audio_stream`'s), used there,
  dropped there or with the producer; capabilities are queried (and the probe transform activated) on whatever thread
  asks. This is exactly how the C++ decoder was used behind `CppAudioDecoderHandle` (`unsafe impl Send`). The Rust
  decoder is `unsafe impl Send` with the same justification; it is not `Sync`.

### Binding shapes that differ from the C++ call (re-check each on Windows)

Checked against `windows-0.62.2/src/Windows/Win32/Media/MediaFoundation/mod.rs` and `System/Com/mod.rs`.

1. `MFTEnumEx(guid, MFT_ENUM_FLAG, Option<*const MFT_REGISTER_TYPE_INFO>, Option<*const _>, *mut *mut
   Option<IMFActivate>, *mut u32)`: input type `Some(&info)`, output type `None` (C++ `nullptr`). The array is read as
   `[Option<IMFActivate>]`; each element is released by `drop_in_place` (C++ `Release()`), then `CoTaskMemFree(Some(p))`,
   in a `ScopeGuard`. Null entries are skipped (`.flatten()`); the C++ would have dereferenced them.
2. `IMFActivate::ActivateObject::<IMFTransform>()` returns `Result<IMFTransform>` (C++ `IID_PPV_ARGS`).
3. `GetGUID(&KEY)`, `GetUINT32(&KEY)`, `GetSampleTime()`, `GetOutputStreamInfo(0)`, `GetOutputAvailableType(0, i)`,
   `ConvertToContiguousBuffer()`, `MFCreateMediaType()`, `MFCreateSample()`, `MFCreateMemoryBuffer(n)`,
   `MFCreateAlignedMemoryBuffer(n, a)`, `CoIncrementMTAUsage()` return the value instead of writing an out-param. Where
   the C++ read a pre-initialised local after an unchecked call (subtype `GUID_NULL`, bits per sample 0), the Rust uses
   `unwrap_or(GUID::zeroed())` / `unwrap_or(0)`; sample rate and channel count failures fold into the `== 0` checks
   (same result and message, channel count formatted as 0 as the C++ did).
4. `SetBlob(&MF_MT_USER_DATA, &user_data)`: slice for pointer+size.
5. `IMFTransform::ProcessOutput(0, &mut [MFT_OUTPUT_DATA_BUFFER; 1], &mut status)`: slice for count+array.
   `pSample`/`pEvents` are `ManuallyDrop<Option<_>>`. The Rust puts a clone (AddRef) of the allocated sample in
   `pSample`, takes both fields back with `ManuallyDrop::into_inner` after the call, drops `pEvents` (C++ `Release`), and
   uses the allocated sample if there was one (dropping the clone), else adopts the transform's sample (C++ `Attach`).
   Differences: one extra AddRef/Release pair on caller-allocated samples, and on a failed call a sample the transform
   wrote is released instead of leaked. Verify that an AAC MFT (which allocates nothing itself: expect
   `transform_provides_samples == false`) still fills the provided sample.
6. `IMFMediaBuffer::Lock(&mut p, Option<*mut u32>, Option<*mut u32>)`: `None` where C++ passed `nullptr`. Unlock is a
   `ScopeGuard` (C++ `ScopeGuard`), and the locked bytes are read through `ak::slice_from_raw_parts(p, current_length)`.
7. `ProcessInput(0, &sample, 0)`, `SetInputType(0, input_type, 0)`, `SetOutputType(0, &type, 0)`, `AddBuffer(&buffer)`
   take `Param<_>` references: no reference is transferred, as in C++.
8. `CoTaskMemFree(Option<*const c_void>)`.
9. `SetUINT32(&MFSampleExtension_Discontinuity, TRUE.0 as u32)`.
10. Error handling: `windows_core::Result` is `Ok` for every non-negative HRESULT (as `SUCCEEDED`). Every failure goes
    through `windows_result::Error::from(HRESULT)`, which calls `GetErrorInfo()` on the thread. That happens for the
    expected failures too (`MF_E_TRANSFORM_NEED_MORE_INPUT` once per packet, `MF_E_NOTACCEPTING`, absent
    `MF_MT_AUDIO_CHANNEL_MASK`, `MF_E_NO_MORE_TYPES`). Harmless functionally (it consumes the thread's IErrorInfo), but
    look at it in a profile; if it shows, call the vtable directly for `ProcessOutput`.
11. HRESULTs are formatted `{:#x}` of `code().0 as u32`, giving `0xc00d6d72`, as the C++ `{:#x}` of `static_cast<u32>`.
12. Linking: the windows crate binds `mfplat.dll` and `combase.dll` with `raw-dylib`. The C++ links `mfplat`/`mfuuid`
    import libraries and *delay-loads* `ole32.dll` (`ladybird_delay_load(LibMediaCodecs ole32.dll)`). The Rust imports
    `CoIncrementMTAUsage`/`CoTaskMemFree` from `combase.dll` at load time of the MediaServer executable. Check that the
    MediaServer still starts (and that whatever the delay load protects, e.g. the sandbox or startup cost, still holds).
    GUID constants are compiled in, so `mfuuid` is not needed by Rust.

### Deviations from 1:1 in the Rust decoder (by design)

- `copy_output_sample(&mut self, sample)` takes the current transform from `self.transform` instead of a `Transform&`
  parameter (the only C++ caller passed `*m_transform`; Rust cannot borrow it from `self` twice).
- `pending_coded_frame_timestamps` is a `VecDeque` (C++ `Vector<Duration, 4>` with `take_first()`).
- The C++ header comment on `struct Transform` about keeping Windows headers out of the header is dropped (no Rust
  meaning).
- `negotiate_output_format` tries PCM after Float with a `match` instead of reassigning an `ErrorOr`.
- Allocation of `Transform` and the user-data vector are infallible `Box`/`Vec` (C++ `DECODER_TRY_ALLOC` for the
  `Transform`).
- `set_first_acceptable_output_type` iterates `0..=u32::MAX` (the C++ `DWORD` would wrap after 2^32 types).

### What to verify for S4

- Build: `WindowsChannelMaskFFI.cpp` compiles; MediaServer links (raw-dylib imports in the Rust archive).
- At `87032107f64`: the 8 Rust tests; the differential check; `TestLibMedia` still runs the 8 C++ cases
  (`TestWindowsMediaFoundationAudioDecode`); `mediaserver_service` tests `ffmpeg_decoder_capabilities`, vorbis
  `input_after_the_end_of_stream_is_rejected_until_flushed` (FFmpeg at index 2), and
  `decoders::ffi::tests::the_audio_decoders_decode_into_blocks` (runs every AAC decoder, so both WMF decoders on
  `bbb.adts`).
- At the tip: the same Rust tests with FFmpeg at index 1; `ctest` (TestLibMedia without the audio file).
- Manual: play an AAC `<audio>` (e.g. `Tests/LibWeb/...` AAC MSE tests: `./Meta/ladybird.py run test-web -f media`
  and `-f audio`) and check that the MediaServer debug info names "Media Foundation" for AAC.

## 2. Other Windows-specific hunks in the range that nobody built

| Commit | File | What changed | Verify |
|---|---|---|---|
| `c2770fbfe29` | `Libraries/LibMediaCodecs/WindowsMediaFoundation/WindowsMediaFoundationVideoDecoder.cpp` | No longer calls `follow_bitstream_metadata()` / `bitstream_metadata_tracker()`; takes HDR metadata from `coded_frame.bitstream_metadata().high_dynamic_range_metadata`; `flush()` no longer calls `forget_stream()`. | Compiles; `TestWindowsMediaFoundationDecode` (esp. `hevc_frames_carry_the_high_dynamic_range_metadata_in_their_bitstream`, `hevc_frames_carry_their_own_hdr10_plus_scene_peaks`, `hevc_frames_carry_their_own_dolby_vision_scene_peaks`) and `TestD3D12Decode`; HDR HEVC through the VideoDecoderServer (D3D12 mode) keeps its metadata (the server passes the client's metadata via `receive_analyzed_coded_data`). |
| `c2770fbfe29` | `Tests/LibMedia/TestWindowsMediaFoundationDecode.cpp`, `Tests/LibMedia/HardwareDecodeTestHarness.h` | Decoders are wrapped with `reading_bitstream_of(...)` (`BitstreamReadingVideoDecoder.h`) so frames carry metadata. | Compile with ClangCL; tests above pass. |
| `c2770fbfe29`, `fe02e6b068f` | `Libraries/LibMediaCodecs/FFmpeg/FFmpegHardwareVideoDecoder.{h,cpp}` (D3D12VA on Windows) | H.265 base-layer restriction moved out: `restricts_to_base_layer()` added; the decoder sends the frame as given (the sender restricts it). | `TestD3D12Decode` H.265 cases; H.265 with an alpha/extra layer through the VideoDecoderServer. |
| `c36a333dbf3` | `Libraries/LibMediaCodecs/HardwareVideoDecoders.cpp` | macOS branch removed; the Windows branch is now `#if defined(AK_OS_WINDOWS)` (was `#elif`). | Compiles; Windows hardware list unchanged (WMF D3D12 then FFmpeg D3D12VA). |
| `15aeeb0ca2a`, `926fa08029e` | `Libraries/LibMediaCodecs/DecoderRegistrations.cpp` | Audio set: macOS part removed, then the WMF audio entry removed; `audio_decoders()` is `return {};`. `platform_software_video_decoders()` (WMF software video) unchanged. | Compiles; `ladybird_media_platform_software_video_decoders` still returns the WMF software decoder (`mediaserver_service` test `there_are_no_platform_software_video_decoders` is `cfg(not(windows))`). |
| `752f23ea06e` | `Libraries/LibMediaCodecs/DecoderFFI.{h,cpp}` | `LadybirdMediaVideoSurface` (120 bytes, static_asserted) and `video_surface_to_ffi`: Windows fills `shared_texture_handle` (`reinterpret_cast<intptr_t>(surface.shared_texture_handle().native())`), `width`, `height`, `bit_depth`. `LadybirdMediaVideoFrame` is 264 bytes with `surface` at 144. | The `static_assert`s hold under ClangCL (`intptr_t`/`void*` 8 bytes, same padding as Rust's `#[repr(C)]` mirror in `Libraries/LibMediaCodecs/Rust/src/ffi.rs`). |
| `752f23ea06e` | `Libraries/LibMediaCodecs/Rust/src/ffi.rs` (`#[cfg(windows)] video_surface_from_ffi`) | Borrows the NT handle (`BorrowedHandle::borrow_raw`) and duplicates it into the Rust `VideoSurface`; the C++ storage is released when the last Rust frame drops. | D3D12 frames from the VideoDecoderServer reach the Compositor (play H.264/HEVC/VP9/AV1 with hardware decode on); no handle leak over a long playback (Task Manager handle count of ladybird-video and the MediaServer stays flat). |
| `2178695fd91` | `Services/VideoDecoderServer/main.cpp`, `CMakeLists.txt`, new crate `Services/VideoDecoderServer/Rust` | Main calls `video_decoder_server_initialize(mach_server_name.bytes(), {hardware decoders}, host_software_decoders)` after the D3D12 device and the sandbox; Rust takes the startup transport through `ipc_windows_take_over_startup_descriptor`. `ladybird_windows_bin(VideoDecoderServer CONSOLE)` kept. | ladybird-video starts and serves decoders; `videodecoderserver_service-test`; `mediaserver_service` `remote_video_decoder` tests (`tests/real_server.rs`, run the server in-process). |
| `ffd77bb3524` | `Services/MediaServer/Rust/src/remote_video_decoder/tests/real_server.rs`, `Tests/CMakeLists.txt` | Tests run the Rust server in-process instead of the C++ test hook. | Windows IPC in tests: `TransportSocketWindows` needs the peer pid before attachments (see memory `reference_ci_only_lints`): check these tests pass. |
| `b501b06280b`, `c9bc5770a8a` | `Libraries/LibMediaCodecs/FFmpeg/FFmpegDecoderShim.{h,cpp}`, `Rust/src/ffmpeg/ffmpeg_decoder_shim.rs` | New C shim structs (plain aggregates, static_asserted), options point at a `ChannelMap`. | Compiles under ClangCL with the bundled FFmpeg; FFmpeg audio/video Rust tests. |
| `33cbfed2901` | `Libraries/LibMediaCodecs/Rust/src/ffmpeg/ffmpeg_helpers.rs` | `#[cfg(windows)] hardware_concurrency()` = `std::thread::available_parallelism()` (falls back to 1). C++ Windows uses `GetSystemInfo().dwNumberOfProcessors` (current processor group); `available_parallelism` honours process affinity/job limits and all groups, so the FFmpeg thread count (`min(.., 4)`) can differ on machines with fewer than 4 usable CPUs. | Expected to be harmless; note it if FFmpeg thread counts matter. |
| `be97e7888d7`, fixed by `be97e7888d7` | `Libraries/LibMediaCodecs/Rust/build.rs`, `Libraries/LibAudio/Rust/build.rs`, `Services/MediaServer/Rust/build.rs`, `Meta/RustBuildSupport/src/lib.rs` | All three scripts now call `ladybird_build_support::link_lagom_libraries`. On Windows it emits `cargo::rustc-link-search=native=<LADYBIRD_LIBRARY_DIRECTORY>` and `cargo::rustc-link-lib=dylib=lagom-<name>`, and no `-Wl,-rpath` (before, the LibMediaCodecs and LibAudio scripts passed `-L`/`-Wl,-rpath`/`-l` as raw link args, which link.exe does not understand, and MediaServer's passed `-Wl,-rpath` everywhere). rustc-link-lib also reaches the binaries of dependent crates; link.exe only imports a DLL whose symbols are used, so that should be harmless. | `libmediadecoders_rust-test`, `libaudio_rust-test`, `mediaserver_service-test` link; the DLLs must be on `PATH` when the tests run. Also see the next row. |
| (pre-existing, `0736766e4ea`/`d54aa9220f5`) | `Meta/RustBuildSupport/src/lib.rs` (`has_lagom_library`), the CMake `test_rust_crate` calls | `has_lagom_library` only looks for `liblagom-<name>.so`/`.dylib`, so with `LADYBIRD_BUILD_DIRECTORY` set the LibMediaCodecs and MediaServer build scripts fail ("... has no liblagom-mediacodecs ...") and the LibAudio one leaves its C++ tests out. `LADYBIRD_LIBRARY_DIRECTORY` is `$<TARGET_FILE_DIR:...>`, the directory of the DLL; the import libraries `lagom-<name>.lib` that link.exe needs may be in another one (`lib` rather than `bin`). Not changed. | If the `-test` targets fail this way: look for `lagom-<name>.dll` (or `.lib`) on Windows, and point the link search at the directory of the import libraries. |
| `154fa5d90b9` (branch), fixed by `154fa5d90b9` | `Libraries/LibIPC/Rust/src/transport_handle_ffi.rs:140` (and `:86` on Linux) | Used `std::slice::from_raw_parts`, which the workspace `clippy.toml` disallows, so cross-target clippy failed in `libipc_rust`; now `ak::slice_from_raw_parts`. Cross-target clippy runs no longer need `-A clippy::disallowed_methods`. | `libipc_rust` tests on Windows. |
| `7608e599b4b` | `Libraries/LibMediaCodecs/DecoderFFI.{h,cpp}`, `DecoderRegistrations{,FFI}.{h,cpp}`, `AudioDecoderRegistry.h` (deleted) | The empty C++ audio decoder set, `ladybird_media_audio_decoders()` and the 8 `ladybird_media_audio_decoder_*` functions are removed; `DecoderFFI.h` no longer includes `AudioDecoderRegistry.h`, `LibAudio/SampleSpecification.h` or `AudioBlock.h` (`WindowsChannelMaskFFI.{h,cpp}` include what they use). `platform_software_video_decoders()` (WMF software video) unchanged. | Compiles under ClangCL. |

## 3. Commands at the tip

    python Meta\ladybird.py build
    ctest --test-dir Build\release -j8 --output-on-failure
    ninja -C Build\release libmediadecoders_rust-test mediaserver_service-test libaudio_rust-test
    python Meta\ladybird.py run test-web -f media
    python Meta\ladybird.py run test-web -f audio
    cargo clippy --locked --offline -p libmediadecoders_rust -p mediaserver_service -p videodecoderserver_service --all-targets -- -D warnings

## WebRTC received audio through the Rust decoder (commits `c49fddf3a9b`, `32d89f1f7a9`, `226572d1233`)

| Commit | File | What changed | Verify |
|---|---|---|---|
| `c49fddf3a9b` | `Libraries/LibMediaClient/Rust/{Cargo.toml,build.rs,src/ffi.rs}`, `Libraries/LibWeb/MediaClient/AudioDecoder.{h,cpp}` | `libmediaclient_rust` (in LibWeb's archive) now depends on `libmediadecoders_rust` with `default-features = false`; four `media_client_audio_decoder_*` exports; the cbindgen header forward-declares `Audio::SampleSpecification` and `Media::AudioBlock`. The `WEB_API` facade `MediaClient::AudioDecoder` calls them. | LibWeb links (the shim's `ladybird_media_ffmpeg_*` come from `lagom-mediacodecs.dll`, which LibWeb links); WebContent's DLL exports the facade. |
| `c49fddf3a9b` | `Libraries/LibMediaCodecs/Rust/{Cargo.toml,src/lib.rs}` | New default feature `platform-decoders` gates `windows_media_foundation` (and the macOS modules and `decoder_registrations`). LibWeb's copy is built without it, so the WMF audio decoder, `STARTED` and `TRANSFORM_IS_AVAILABLE` are not in LibWeb. MediaServer and VideoDecoderServer still get it by default. | `cargo clippy -p libmediadecoders_rust --no-default-features --all-targets -- -D warnings` on Windows (cross-checked from macOS, clean); MediaServer still decodes AAC with Media Foundation. |
| `32d89f1f7a9` | `Libraries/LibWeb/WebRTC/RTCPeerConnection.{h,cpp}` | Received PCMU/PCMA/Opus decode through the facade (Rust FFmpeg decoder, bundled FFmpeg). | `python Meta\ladybird.py run test-web -f WebRTC` (`media-element-playback.html` and `audio-loopback.html` fail if decoding breaks). |
| `226572d1233` | `Libraries/LibMediaCodecs/{FFmpeg/FFmpegAudioDecoder.*,AudioDecoder.h,AudioDiscardIntervals.*,Codecs/AAC.*}`, `Tests/LibMedia/*` | C++ FFmpeg audio decoder, AudioDecoder interface, AudioDiscardIntervals, AAC SBR parser/record builder and their tests removed. | `TestLibMedia` builds under ClangCL. |

## Windows verification results (second round, 2026-12-11)

Built and run over SSH on the Windows desktop, in the default checkout on `libmedia-rust-port` at the pushed tip plus
the three fixes below (same tree as 80e05bf68b6's parent on the Mac
apart from these notes).

Fixed (cause, fix, where it is folded):
- `FFmpegD3D12VAVideoDecoder.cpp` did not compile (`-Wmissing-designated-field-initializers`): the VA-API stage added
  dma-buf fields to `LadybirdMediaFFmpegHardwareSurface` and the D3D12VA `export_frame` still named two fields. It
  now value-initialises the struct. Folded into ac48db8dfeb.
- `FFmpegAudioConverterFFI.cpp` did not compile (`NonnullOwnPtr` incomplete): `DecoderFFI.h` stopped including
  `VideoDecoderRegistry.h`, which carried `AK/NonnullOwnPtr.h` in on Windows. The file includes it itself now. Found
  by bisecting with `/showIncludes`. Folded into 34022173203.
- `libmedia_rust-test` and `libmediaclient_rust-test` did not link (LNK2019): their test targets passed no build
  directory, and link.exe refuses unresolved symbols in uncalled code. Both now pass the build and library
  directories and depend on LibCore, LibIPC and LibMediaCodecs; the decoder crate's test link list gains `ak`.
  Folded into be97e7888d7.

Passed with those fixes: `python Meta\ladybird.py build`; `TestLibMedia`; the Rust test targets
`libmediadecoders_rust-test`, `mediaserver_service-test`, `libaudio_rust-test`, `libmedia_rust-test` (779) and
`libmediaclient_rust-test` (42); `test-web -f media` 307 passed (2 skipped), `-f video` 69, `-f audio` 94,
`-f WebRTC` 32, all headless over SSH with no failures, timeouts or crashes.

Not run: the differential tests (Media Foundation video, D3D12VA) at the commits where they exist; anything that
needs a visible window (hardware playback per codec, HDR, handle counts over long playback); whether hardware
decoding stayed on during the test-web runs (a decoder-server crash loop falls back to software and the tests
still pass: check `helper-process-logs.html` or play a video by hand).
