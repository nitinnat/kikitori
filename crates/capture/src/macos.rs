use cpal::traits::DeviceTrait;

use crate::Error;

pub fn host() -> Result<cpal::Host, Error> {
    Ok(cpal::default_host())
}

/// An input stream on an output device makes cpal create a Core Audio process tap of every
/// process playing to that device, wrapped in a private aggregate device.
pub fn source(
    _: &cpal::Host,
    output: cpal::Device,
) -> Result<(cpal::Device, cpal::StreamConfig), Error> {
    let config = output.default_output_config()?.config();
    Ok((output, config))
}
