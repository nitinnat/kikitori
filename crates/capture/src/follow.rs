use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

use crate::{Error, Resampler, os};

/// How often the default output device is checked for a change.
const POLL: Duration = Duration::from_millis(500);

impl From<cpal::Error> for Error {
    fn from(e: cpal::Error) -> Self {
        Self(e.to_string())
    }
}

/// Capture of whatever the default output device is, restarted on the new device when the
/// user switches output (plugs in headphones, connects AirPods). Dropping it stops capture.
pub struct Stream {
    stop: mpsc::Sender<()>,
    thread: Option<thread::JoinHandle<()>>,
}

impl Drop for Stream {
    fn drop(&mut self) {
        let _ = self.stop.send(());
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

pub fn start(on_chunk: impl FnMut(&[f32]) + Send + 'static) -> Result<Stream, Error> {
    let on_chunk = Arc::new(Mutex::new(on_chunk));
    let (stop, stopped) = mpsc::channel();
    let (started_tx, started) = mpsc::channel();
    let thread = thread::spawn(move || {
        let opened = os::host().and_then(|host| Ok((open(&host, &on_chunk)?, host)));
        let (mut current, host) = match opened {
            Ok((current, host)) => {
                let _ = started_tx.send(Ok(()));
                (Some(current), host)
            }
            Err(e) => {
                let _ = started_tx.send(Err(e));
                return;
            }
        };
        while let Err(RecvTimeoutError::Timeout) = stopped.recv_timeout(POLL) {
            let default = host.default_output_device().and_then(|d| d.id().ok());
            if default.as_ref() == current.as_ref().map(|(id, _)| id) {
                continue;
            }
            // Stop the old stream before starting the new one so their chunks never interleave.
            current.take();
            current = open(&host, &on_chunk)
                .inspect_err(|e| eprintln!("capture: {e}"))
                .ok();
        }
    });
    started
        .recv()
        .expect("capture thread ended before starting")?;
    Ok(Stream {
        stop,
        thread: Some(thread),
    })
}

/// Starts a stream recording the current default output, returned with that output's id.
fn open(
    host: &cpal::Host,
    on_chunk: &Arc<Mutex<impl FnMut(&[f32]) + Send + 'static>>,
) -> Result<(cpal::DeviceId, cpal::Stream), Error> {
    let output = host
        .default_output_device()
        .ok_or_else(|| Error("no default output device".into()))?;
    let id = output.id()?;
    let (device, config) = os::source(host, output)?;
    let mut resampler = Resampler::new(config.sample_rate, config.channels.into());
    let on_chunk = on_chunk.clone();
    let stream = device.build_input_stream(
        config,
        move |data: &[f32], _: &_| (*on_chunk.lock().unwrap())(resampler.push(data)),
        |e| eprintln!("capture: {e}"),
        None,
    )?;
    stream.play()?;
    Ok((id, stream))
}
