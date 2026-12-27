use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

use crate::{Error, Resampler};

pub type Stream = cpal::Stream;

impl From<cpal::Error> for Error {
    fn from(e: cpal::Error) -> Self {
        Self(e.to_string())
    }
}

pub fn start(mut on_chunk: impl FnMut(&[f32]) + Send + 'static) -> Result<Stream, Error> {
    let device = cpal::default_host()
        .default_output_device()
        .ok_or_else(|| Error("no default output device".into()))?;
    let config = device.default_output_config()?.config();
    let mut resampler = Resampler::new(config.sample_rate, config.channels.into());

    // An input stream on an output device makes cpal create a Core Audio process tap of
    // every process playing to that device, wrapped in a private aggregate device.
    let stream = device.build_input_stream(
        config,
        move |data: &[f32], _: &_| on_chunk(resampler.push(data)),
        |e| eprintln!("capture: {e}"),
        None,
    )?;
    stream.play()?;
    Ok(stream)
}
