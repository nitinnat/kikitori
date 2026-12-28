use cpal::traits::DeviceTrait;

use crate::Error;

pub fn host() -> Result<cpal::Host, Error> {
    Ok(cpal::default_host())
}

/// An input stream on a WASAPI output device makes cpal open it in loopback mode, which
/// records the device's shared-mode mix.
pub fn source(
    _: &cpal::Host,
    output: cpal::Device,
) -> Result<(cpal::Device, cpal::StreamConfig), Error> {
    let config = output.default_output_config()?.config();
    Ok((output, config))
}
