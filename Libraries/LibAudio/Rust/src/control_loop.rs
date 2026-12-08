/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

use libcore_rust::event_loop_handle::EventLoopHandle;

// The control loop is the event loop of the thread that a connection to the AudioServer and its sessions belong to.
// On that thread the function runs at once; any other thread posts it to the loop.
pub(crate) fn run_on_control_loop(control_loop: &EventLoopHandle, function: impl FnOnce() + Send + 'static) {
    if control_loop.is_current() {
        function();
        return;
    }
    control_loop.deferred_invoke(function);
}
