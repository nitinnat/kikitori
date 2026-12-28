//! System-audio capture: everything the computer is playing, as 16 kHz mono f32.
//!
//! Capture goes through cpal. Each OS has one module exposing `host()` and `source(host,
//! output)`, the device and config whose input stream records what `output` plays; `follow`
//! runs that stream and moves it when the default output changes. Adding an OS means adding
//! a module and a `cfg` line here.

mod follow;
mod resample;

#[cfg(target_os = "macos")]
#[path = "macos.rs"]
mod os;
#[cfg(target_os = "windows")]
#[path = "windows.rs"]
mod os;
#[cfg(target_os = "linux")]
#[path = "linux.rs"]
mod os;

use resample::Resampler;

pub const SAMPLE_RATE: u32 = 16_000;

#[derive(Debug)]
pub struct Error(String);

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

/// A running capture. Dropping it stops capture.
pub struct Capture(#[allow(dead_code)] follow::Stream);

impl Capture {
    /// Starts capturing all system output. `on_chunk` receives 16 kHz mono samples on the
    /// OS audio thread, so it must not block.
    ///
    /// Capture follows the default output device when it changes, within half a second.
    ///
    /// On macOS and Windows no chunks arrive while nothing is playing. On macOS the samples
    /// are all zero if permission to record system audio was refused, and the first call
    /// blocks until the user answers the permission prompt. On Linux it needs a PulseAudio
    /// server, or PipeWire's.
    pub fn start(on_chunk: impl FnMut(&[f32]) + Send + 'static) -> Result<Self, Error> {
        follow::start(on_chunk).map(Self)
    }

    pub fn stop(self) {}
}
