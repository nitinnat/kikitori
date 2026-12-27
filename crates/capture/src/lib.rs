//! System-audio capture: everything the computer is playing, as 16 kHz mono f32.
//!
//! Each OS has one module exposing `start(sink) -> Result<Stream, Error>`, where dropping
//! the stream stops capture. Adding an OS means adding a module and a `cfg` line here.

mod resample;

#[cfg(target_os = "macos")]
#[path = "macos.rs"]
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
pub struct Capture(#[allow(dead_code)] os::Stream);

impl Capture {
    /// Starts capturing all system output. `on_chunk` receives 16 kHz mono samples on the
    /// OS audio thread, so it must not block.
    ///
    /// On macOS no chunks arrive while nothing is playing, the samples are all zero if
    /// permission to record system audio was refused, and the first call blocks until the
    /// user answers the permission prompt.
    pub fn start(on_chunk: impl FnMut(&[f32]) + Send + 'static) -> Result<Self, Error> {
        os::start(on_chunk).map(Self)
    }

    pub fn stop(self) {}
}
