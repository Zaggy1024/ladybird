# Windows agent notes: what the Rust port changed on Windows without building it

Branch `libmedia-rust-port`. Range: `3945870415d..06fde7f9e74` (29 commits). Everything below was written on a Mac and
only type-checked for `x86_64-pc-windows-msvc` (`cargo check` and `cargo clippy`, plain and with
`--cfg cpp_media_libraries`, `-Dwarnings`, `--all-targets`, for `libmediadecoders_rust`, `mediaserver_service`,
`videodecoderserver_service`: zero errors). No C++ in the range was compiled for Windows, nothing was linked or run.

Do not rewrite these commits; add fixes on top (or as `fixup!` commits of the commit at fault, if the owner prefers).

Follow-ups on top, also only type-checked for Windows (same `cargo check`/`cargo clippy` matrix, now also for
`libipc_rust` and `libaudio_rust`, zero errors, no `-A` of any lint): `c2c0a02c7f7` removes the C++ audio decoder
path that Rust used (see the `c2c0a02c7f7` row in section 2), `7811393ed72` (fixup of `7811393ed72`) shares the
linking of the C++ libraries of the Rust unit tests, `75043fc4c56` (fixup of `75043fc4c56`) fixes the disallowed
`std::slice::from_raw_parts` in `transport_handle_ffi.rs`. The tip is `75043fc4c56`.

## Results on Windows (2026-12-11)

Verified on Windows 11 with clang-cl, `Build/release`, branch `libmedia-rust-port-windows-verification` (off
`ef5e59cc981`). The fixes are three commits on that branch, meant to fold into `libmedia-rust-port`:

- `Meta+LibAudio+LibMedia+MediaServer: Link Rust unit tests on Windows`: none of the `<crate>-test` targets linked.
  `has_lagom_library` only knew `.so`/`.dylib` and was given the DLL directory (`bin`), not that of the import
  libraries (`lib`); now it looks for `lagom-<name>.lib`, CMake passes `$<TARGET_LINKER_FILE_DIR:...>`, and
  `test_rust_crate` prepends the runtime directory to `PATH`. link.exe also rejects unresolved symbols in unused code
  (the `ipc_handle_broker_*` calls of `libipc_rust`, so `ipc` is linked; `libaudio_rust` links `core` and `ipc` with
  no `audiotestsupport`, which is `NOT WIN32`), and rejects duplicates of import-library symbols (libmedia_rust's
  `test_stubs` are left out under `cfg(cpp_media_codecs)` when lagom-mediacodecs is linked; MediaServer's test target
  sets `LADYBIRD_LINKS_AK=1` so `ak` does not compile its own `ladybird_math_*`). Fold into `7811393ed72`.
- `LibCore: Leave a thread-bound value alone once thread-locals are gone`: Windows destroys lagom-core's C++
  thread-locals after Rust's, so `ThreadBound::drop` called `std::thread::current()` with no thread-locals left and
  aborted the MediaServer tests (`a_local_task_of_a_loop_that_is_gone_does_not_run`). Predates the range.
- `LibCore+MediaServer+VideoDecoderServer: End the Rust servers at once`: both Rust entries used `libc::_exit`, which on
  Windows is `ExitProcess` and hung in DLL detach, so a MediaServer whose last renderer left never died and never
  answered the Browser. `media-server-reconnects-after-it-exits` timed out every time and took ~28 media tests with
  it. Now `TerminateProcess`, as C++ `Core::Process::terminate_immediately`. MediaServer half predates the range
  (`3d5c3a03bca`); VideoDecoderServer half is `4c23b06110c`.

What passed (with those fixes):

- At `81ba9b28dd0`: full build; `TestLibMedia` (all suites, including the 8 `TestWindowsMediaFoundationAudioDecode`,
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

1. Build the tree at `81ba9b28dd0` (S4 registration commit: Rust and C++ Media Foundation audio decoders both present).
2. Run the S4 tests and the differential check there (section 1). Fix the Rust decoder until the check passes.
3. Build the tip `06fde7f9e74` (C++ audio decoder deleted), run everything in section 3.

Build (from a VS developer prompt, as usual for this checkout):

    python Meta\ladybird.py build
    ninja -C Build\release libmediadecoders_rust-test mediaserver_service-test libaudio_rust-test
    ctest --test-dir Build\release -j8 --output-on-failure

`<crate>-test` targets run `cargo test --lib` with `LADYBIRD_BUILD_DIRECTORY`/`LADYBIRD_LIBRARY_DIRECTORY` set, which is
what turns on `cfg(cpp_media_libraries)`. Without them the C++-dependent tests (all decoder tests) are left out
silently.

## 1. S4: Media Foundation audio decoder in Rust (my commits)

Commits:
- `775d67e2264` LibMediaCodecs: Port the Media Foundation audio decoder to Rust
- `81ba9b28dd0` LibMediaCodecs+MediaServer: Decode AAC with Media Foundation from Rust
- `06fde7f9e74` LibMediaCodecs: Remove the C++ Media Foundation audio decoder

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
  right before `ffi::audio_decoders()` (where the C++ one came first), i.e. index 0 on Windows. `c2c0a02c7f7` removes
  `ffi::audio_decoders()`; the list is a static slice (WMF, FFmpeg on Windows).
- `81ba9b28dd0` only: `FFMPEG_AUDIO_DECODER_INDEX` is 2 on Windows in
  `Services/MediaServer/Rust/src/decoder_registrations/tests.rs` and
  `.../producers/decoded_audio_producer/tests/vorbis_decode.rs` (Rust WMF, C++ WMF, FFmpeg); back to 1 at the tip.
- `Meta/Linters/check_rust_process_wide_state.py`: allows `windows_media_foundation/mod.rs:STARTED` and
  `windows_media_foundation_audio_decoder.rs:TRANSFORM_IS_AVAILABLE`.
- Tip deletes `WindowsMediaFoundationAudioDecoder.{h,cpp}`, `Tests/LibMedia/TestWindowsMediaFoundationAudioDecode.cpp`,
  the audio registration in `DecoderRegistrations.cpp` (`audio_decoders()` now returns `{}` on every platform) and the
  differential check.

### Differential check (only at `81ba9b28dd0`; deleted at the tip)

`Libraries/LibMediaCodecs/Rust/src/windows_media_foundation/differential_check.rs`, test
`cpp_and_rust_media_foundation_audio_decoders_produce_identical_output`, `#[ignore]`, behind
`cfg(all(windows, test, cpp_media_libraries))`. It finds the C++ registration through `ladybird_media_audio_decoders()`
(the one whose capabilities accept AAC), walks every media file under `Tests/LibMedia` and `Tests/LibWeb`, and for every
audio track the C++ decoder accepts runs both decoders in lockstep: capabilities, creation result, name, each
`receive_coded_data` result category, and after every packet and after end of stream the full list of blocks
(`{sample_specification:?} {timing:?} {frame_count}` exactly, plus every sample bit-for-bit). Scenarios: whole stream;
flush and restart at n/3, 2n/3, n-2; a flush after 5 packets without end of stream; then restart at n/2. Prints a
summary, the number of differing samples and the maximum absolute difference; fails on any difference. Run:

    git checkout 81ba9b28dd0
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
  (MediaServer at `81ba9b28dd0` has both audio decoders; at the tip it still has the C++ WMF software video decoder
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
- At `81ba9b28dd0`: the 8 Rust tests; the differential check; `TestLibMedia` still runs the 8 C++ cases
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
| `452fb6ae8b0` | `Libraries/LibMediaCodecs/WindowsMediaFoundation/WindowsMediaFoundationVideoDecoder.cpp` | No longer calls `follow_bitstream_metadata()` / `bitstream_metadata_tracker()`; takes HDR metadata from `coded_frame.bitstream_metadata().high_dynamic_range_metadata`; `flush()` no longer calls `forget_stream()`. | Compiles; `TestWindowsMediaFoundationDecode` (esp. `hevc_frames_carry_the_high_dynamic_range_metadata_in_their_bitstream`, `hevc_frames_carry_their_own_hdr10_plus_scene_peaks`, `hevc_frames_carry_their_own_dolby_vision_scene_peaks`) and `TestD3D12Decode`; HDR HEVC through the VideoDecoderServer (D3D12 mode) keeps its metadata (the server passes the client's metadata via `receive_analyzed_coded_data`). |
| `452fb6ae8b0` | `Tests/LibMedia/TestWindowsMediaFoundationDecode.cpp`, `Tests/LibMedia/HardwareDecodeTestHarness.h` | Decoders are wrapped with `reading_bitstream_of(...)` (`BitstreamReadingVideoDecoder.h`) so frames carry metadata. | Compile with ClangCL; tests above pass. |
| `452fb6ae8b0`, `d0fd79c2192` | `Libraries/LibMediaCodecs/FFmpeg/FFmpegHardwareVideoDecoder.{h,cpp}` (D3D12VA on Windows) | H.265 base-layer restriction moved out: `restricts_to_base_layer()` added; the decoder sends the frame as given (the sender restricts it). | `TestD3D12Decode` H.265 cases; H.265 with an alpha/extra layer through the VideoDecoderServer. |
| `667a048646f` | `Libraries/LibMediaCodecs/HardwareVideoDecoders.cpp` | macOS branch removed; the Windows branch is now `#if defined(AK_OS_WINDOWS)` (was `#elif`). | Compiles; Windows hardware list unchanged (WMF D3D12 then FFmpeg D3D12VA). |
| `cc09c0b3514`, `06fde7f9e74` | `Libraries/LibMediaCodecs/DecoderRegistrations.cpp` | Audio set: macOS part removed, then the WMF audio entry removed; `audio_decoders()` is `return {};`. `platform_software_video_decoders()` (WMF software video) unchanged. | Compiles; `ladybird_media_platform_software_video_decoders` still returns the WMF software decoder (`mediaserver_service` test `there_are_no_platform_software_video_decoders` is `cfg(not(windows))`). |
| `ee0fcfc108b` | `Libraries/LibMediaCodecs/DecoderFFI.{h,cpp}` | `LadybirdMediaVideoSurface` (120 bytes, static_asserted) and `video_surface_to_ffi`: Windows fills `shared_texture_handle` (`reinterpret_cast<intptr_t>(surface.shared_texture_handle().native())`), `width`, `height`, `bit_depth`. `LadybirdMediaVideoFrame` is 264 bytes with `surface` at 144. | The `static_assert`s hold under ClangCL (`intptr_t`/`void*` 8 bytes, same padding as Rust's `#[repr(C)]` mirror in `Libraries/LibMediaCodecs/Rust/src/ffi.rs`). |
| `ee0fcfc108b` | `Libraries/LibMediaCodecs/Rust/src/ffi.rs` (`#[cfg(windows)] video_surface_from_ffi`) | Borrows the NT handle (`BorrowedHandle::borrow_raw`) and duplicates it into the Rust `VideoSurface`; the C++ storage is released when the last Rust frame drops. | D3D12 frames from the VideoDecoderServer reach the Compositor (play H.264/HEVC/VP9/AV1 with hardware decode on); no handle leak over a long playback (Task Manager handle count of ladybird-video and the MediaServer stays flat). |
| `4c23b06110c` | `Services/VideoDecoderServer/main.cpp`, `CMakeLists.txt`, new crate `Services/VideoDecoderServer/Rust` | Main calls `video_decoder_server_initialize(mach_server_name.bytes(), {hardware decoders}, host_software_decoders)` after the D3D12 device and the sandbox; Rust takes the startup transport through `ipc_windows_take_over_startup_descriptor`. `ladybird_windows_bin(VideoDecoderServer CONSOLE)` kept. | ladybird-video starts and serves decoders; `videodecoderserver_service-test`; `mediaserver_service` `remote_video_decoder` tests (`tests/real_server.rs`, run the server in-process). |
| `aacf68c087c` | `Services/MediaServer/Rust/src/remote_video_decoder/tests/real_server.rs`, `Tests/CMakeLists.txt` | Tests run the Rust server in-process instead of the C++ test hook. | Windows IPC in tests: `TransportSocketWindows` needs the peer pid before attachments (see memory `reference_ci_only_lints`): check these tests pass. |
| `43a6fb451d5`, `99633151b12` | `Libraries/LibMediaCodecs/FFmpeg/FFmpegDecoderShim.{h,cpp}`, `Rust/src/ffmpeg/ffmpeg_decoder_shim.rs` | New C shim structs (plain aggregates, static_asserted), options point at a `ChannelMap`. | Compiles under ClangCL with the bundled FFmpeg; FFmpeg audio/video Rust tests. |
| `84bafe8388d` | `Libraries/LibMediaCodecs/Rust/src/ffmpeg/ffmpeg_helpers.rs` | `#[cfg(windows)] hardware_concurrency()` = `std::thread::available_parallelism()` (falls back to 1). C++ Windows uses `GetSystemInfo().dwNumberOfProcessors` (current processor group); `available_parallelism` honours process affinity/job limits and all groups, so the FFmpeg thread count (`min(.., 4)`) can differ on machines with fewer than 4 usable CPUs. | Expected to be harmless; note it if FFmpeg thread counts matter. |
| `7811393ed72`, fixed by `7811393ed72` | `Libraries/LibMediaCodecs/Rust/build.rs`, `Libraries/LibAudio/Rust/build.rs`, `Services/MediaServer/Rust/build.rs`, `Meta/RustBuildSupport/src/lib.rs` | All three scripts now call `ladybird_build_support::link_lagom_libraries`. On Windows it emits `cargo::rustc-link-search=native=<LADYBIRD_LIBRARY_DIRECTORY>` and `cargo::rustc-link-lib=dylib=lagom-<name>`, and no `-Wl,-rpath` (before, the LibMediaCodecs and LibAudio scripts passed `-L`/`-Wl,-rpath`/`-l` as raw link args, which link.exe does not understand, and MediaServer's passed `-Wl,-rpath` everywhere). rustc-link-lib also reaches the binaries of dependent crates; link.exe only imports a DLL whose symbols are used, so that should be harmless. | `libmediadecoders_rust-test`, `libaudio_rust-test`, `mediaserver_service-test` link; the DLLs must be on `PATH` when the tests run. Also see the next row. |
| (pre-existing, `c649022d8e2`/`4f6aaa5284c`) | `Meta/RustBuildSupport/src/lib.rs` (`has_lagom_library`), the CMake `test_rust_crate` calls | `has_lagom_library` only looks for `liblagom-<name>.so`/`.dylib`, so with `LADYBIRD_BUILD_DIRECTORY` set the LibMediaCodecs and MediaServer build scripts fail ("... has no liblagom-mediacodecs ...") and the LibAudio one leaves its C++ tests out. `LADYBIRD_LIBRARY_DIRECTORY` is `$<TARGET_FILE_DIR:...>`, the directory of the DLL; the import libraries `lagom-<name>.lib` that link.exe needs may be in another one (`lib` rather than `bin`). Not changed. | If the `-test` targets fail this way: look for `lagom-<name>.dll` (or `.lib`) on Windows, and point the link search at the directory of the import libraries. |
| `75043fc4c56` (branch), fixed by `75043fc4c56` | `Libraries/LibIPC/Rust/src/transport_handle_ffi.rs:140` (and `:86` on Linux) | Used `std::slice::from_raw_parts`, which the workspace `clippy.toml` disallows, so cross-target clippy failed in `libipc_rust`; now `ak::slice_from_raw_parts`. Cross-target clippy runs no longer need `-A clippy::disallowed_methods`. | `libipc_rust` tests on Windows. |
| `c2c0a02c7f7` | `Libraries/LibMediaCodecs/DecoderFFI.{h,cpp}`, `DecoderRegistrations{,FFI}.{h,cpp}`, `AudioDecoderRegistry.h` (deleted) | The empty C++ audio decoder set, `ladybird_media_audio_decoders()` and the 8 `ladybird_media_audio_decoder_*` functions are removed; `DecoderFFI.h` no longer includes `AudioDecoderRegistry.h`, `LibAudio/SampleSpecification.h` or `AudioBlock.h` (`WindowsChannelMaskFFI.{h,cpp}` include what they use). `platform_software_video_decoders()` (WMF software video) unchanged. | Compiles under ClangCL. |

## 3. Commands at the tip

    python Meta\ladybird.py build
    ctest --test-dir Build\release -j8 --output-on-failure
    ninja -C Build\release libmediadecoders_rust-test mediaserver_service-test libaudio_rust-test
    python Meta\ladybird.py run test-web -f media
    python Meta\ladybird.py run test-web -f audio
    cargo clippy --locked --offline -p libmediadecoders_rust -p mediaserver_service -p videodecoderserver_service --all-targets -- -D warnings

## WebRTC received audio through the Rust decoder (commits `6a284c1f259`, `a2bb0100b82`, `a3394a955df`)

| Commit | File | What changed | Verify |
|---|---|---|---|
| `6a284c1f259` | `Libraries/LibMediaClient/Rust/{Cargo.toml,build.rs,src/ffi.rs}`, `Libraries/LibWeb/MediaClient/AudioDecoder.{h,cpp}` | `libmediaclient_rust` (in LibWeb's archive) now depends on `libmediadecoders_rust` with `default-features = false`; four `media_client_audio_decoder_*` exports; the cbindgen header forward-declares `Audio::SampleSpecification` and `Media::AudioBlock`. The `WEB_API` facade `MediaClient::AudioDecoder` calls them. | LibWeb links (the shim's `ladybird_media_ffmpeg_*` come from `lagom-mediacodecs.dll`, which LibWeb links); WebContent's DLL exports the facade. |
| `6a284c1f259` | `Libraries/LibMediaCodecs/Rust/{Cargo.toml,src/lib.rs}` | New default feature `platform-decoders` gates `windows_media_foundation` (and the macOS modules and `decoder_registrations`). LibWeb's copy is built without it, so the WMF audio decoder, `STARTED` and `TRANSFORM_IS_AVAILABLE` are not in LibWeb. MediaServer and VideoDecoderServer still get it by default. | `cargo clippy -p libmediadecoders_rust --no-default-features --all-targets -- -D warnings` on Windows (cross-checked from macOS, clean); MediaServer still decodes AAC with Media Foundation. |
| `a2bb0100b82` | `Libraries/LibWeb/WebRTC/RTCPeerConnection.{h,cpp}` | Received PCMU/PCMA/Opus decode through the facade (Rust FFmpeg decoder, bundled FFmpeg). | `python Meta\ladybird.py run test-web -f WebRTC` (`media-element-playback.html` and `audio-loopback.html` fail if decoding breaks). |
| `a3394a955df` | `Libraries/LibMediaCodecs/{FFmpeg/FFmpegAudioDecoder.*,AudioDecoder.h,AudioDiscardIntervals.*,Codecs/AAC.*}`, `Tests/LibMedia/*` | C++ FFmpeg audio decoder, AudioDecoder interface, AudioDiscardIntervals, AAC SBR parser/record builder and their tests removed. | `TestLibMedia` builds under ClangCL. |
