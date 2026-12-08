/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

use crate::connection_from_client::ProcessHooks;
use crate::connection_from_controller::{ConnectionFromController, find_controller};
use crate::decoder_registrations::install_media_server_decoders;
use crate::remote_video_decoder::{RemoteVideoDecoder, TransportCallback};
use crate::rust_panic::abort_on_panic;
use crate::sinks::audio_output_factory::AudioOutputFactory;
use ak::error::Error;
use libaudio_rust::client_connection::{ClientConnection, TransportCallback as AudioServerTransportCallback};
use libaudio_rust::output_session::OutputSession;
use libcore_rust::core_event_loop::CoreEventLoop;
use libipc_rust::transport::Transport;
use std::sync::Arc;

// Takes over the connection to the UI process, which is an inherited socket that INHERITED_HANDLES lists as
// ipc:socket:<fd>.
#[cfg(all(unix, not(target_vendor = "apple")))]
fn take_over_transport(_: &str) -> Result<Transport, String> {
    use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};

    const INHERITED_HANDLES: &str = "INHERITED_HANDLES";

    let handles = std::env::var(INHERITED_HANDLES).map_err(|_| format!("{INHERITED_HANDLES} is not set"))?;
    let fd: RawFd = handles
        .split(';')
        .find_map(|entry| entry.strip_prefix("ipc:socket:"))
        .and_then(|fd| fd.parse().ok())
        .ok_or_else(|| format!("{INHERITED_HANDLES} names no socket: '{handles}'"))?;
    // Our children must not think that they were handed this socket too.
    // SAFETY: No other thread is running yet, so nothing reads the environment meanwhile.
    unsafe { std::env::remove_var(INHERITED_HANDLES) };
    // SAFETY: The UI process gave this process its end of a connected socket, which nothing else here owns.
    let socket = unsafe { OwnedFd::from_raw_fd(fd) };
    // SAFETY: F_SETFD only changes the flags of the open descriptor.
    if unsafe { libc::fcntl(socket.as_raw_fd(), libc::F_SETFD, libc::FD_CLOEXEC) } < 0 {
        return Err(format!(
            "could not keep the socket from children: {}",
            std::io::Error::last_os_error()
        ));
    }
    Transport::new(socket).map_err(|error| format!("could not start the transport: {error}"))
}

// Takes over the connection to the UI process, which is an inherited pipe.
#[cfg(windows)]
fn take_over_transport(_: &str) -> Result<Transport, String> {
    use libipc_rust::transport_windows::OwnedDescriptor;
    use std::os::windows::io::{FromRawHandle, OwnedHandle, RawHandle};

    unsafe extern "C" {
        fn ipc_windows_take_over_startup_descriptor(handle: *mut RawHandle) -> bool;
    }

    let mut handle: RawHandle = std::ptr::null_mut();
    // SAFETY: The call writes the handle that the UI process handed over to the place that it is given.
    if !unsafe { ipc_windows_take_over_startup_descriptor(&raw mut handle) } {
        return Err("the UI process handed this process no transport".to_owned());
    }
    // SAFETY: The UI process gave this process its end of a pipe, which nothing else here owns.
    let descriptor = OwnedDescriptor::from_overlapped_handle(unsafe { OwnedHandle::from_raw_handle(handle) });
    Transport::new(descriptor).map_err(|error| format!("could not start the transport: {error}"))
}

// Takes over the connection to the UI process, which hands it out through the Mach bootstrap server it registered as
// server_name.
#[cfg(target_vendor = "apple")]
fn take_over_transport(server_name: &str) -> Result<Transport, String> {
    use libipc_rust::mach;

    if server_name.is_empty() {
        return Err("no --mach-server-name was given".to_owned());
    }
    let server_port = mach::look_up_from_bootstrap_server(server_name)
        .map_err(|error| format!("could not look up Mach server '{server_name}': {error}"))?;
    let (receive_right, send_right) =
        mach::bootstrap_transport_from_server_port(&server_port, mach::DEFAULT_BOOTSTRAP_REPLY_TIMEOUT_IN_MILLISECONDS)
            .map_err(|error| format!("could not bootstrap the transport: {error}"))?;
    Transport::new(receive_right, send_right).map_err(|error| format!("could not start the transport: {error}"))
}

// What the service is started with, which main.cpp lends for the duration of the call and declares the same.
#[repr(C)]
pub struct FfiOptions<'a> {
    mach_server_name: ak::Span<'a, u8>,
}

fn terminate_immediately(status: i32) {
    // SAFETY: _exit() takes no pointers, and ends the process at once.
    unsafe { libc::_exit(status) }
}

// The outputs of a session open through the AudioServer.
fn create_audio_output_factory(audio_output_session: &Arc<OutputSession>) -> Arc<AudioOutputFactory> {
    AudioOutputFactory::create_for_session(audio_output_session.clone())
}

fn initialize(mach_server_name: &str) -> Result<(), String> {
    let event_loop = CoreEventLoop::current();

    install_media_server_decoders();

    ConnectionFromController::create(
        take_over_transport(mach_server_name)?,
        event_loop.clone(),
        ProcessHooks {
            terminate_immediately,
            create_audio_output_factory,
        },
    );

    // Every playback stream opens through the AudioServer; this process never reaches a device itself.
    ClientConnection::set_transport_factory(
        &event_loop,
        Some(Box::new(|callback: AudioServerTransportCallback| {
            let Some(controller) = find_controller() else {
                callback(Err(Error::from_string_literal("The Browser's connection is gone")));
                return;
            };
            controller.request_audio_server_transport(Box::new(move |handle| {
                callback(handle.and_then(|handle| Transport::from_handle(handle.0).map_err(Error::from)));
            }));
        })),
    );
    RemoteVideoDecoder::set_server_broker(
        event_loop,
        Some(Box::new(move |callback: TransportCallback| {
            let Some(controller) = find_controller() else {
                callback(Err(Error::from_string_literal("The Browser's connection is gone")));
                return;
            };
            controller.request_video_decoder_server_transport(callback);
        })),
        Some(Box::new(move || {
            if let Some(controller) = find_controller() {
                controller.report_unresponsive_video_decoder_server();
            }
        })),
    );
    Ok(())
}

// Serves the UI process's controller connection, and the renderer connections it brokers, on the Core::EventLoop of
// the calling thread, which the caller runs once this returns 0.
//
// Safety: options must point to options whose bytes are readable.
#[allow(clippy::missing_safety_doc)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn media_server_initialize(options: *const FfiOptions<'_>) -> i32 {
    abort_on_panic(|| {
        // SAFETY: The caller promises that the options and the bytes they lend are readable.
        let mach_server_name = unsafe { &*options }.mach_server_name.as_slice();
        match initialize(&String::from_utf8_lossy(mach_server_name)) {
            Ok(()) => 0,
            Err(error) => {
                ak::warnln!("MediaServer: {error}");
                1
            }
        }
    })
}
