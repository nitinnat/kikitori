use cpal::traits::{DeviceTrait, HostTrait};

use crate::Error;

/// PulseAudio, or PipeWire through its PulseAudio server (the default on current desktop
/// distributions). cpal speaks the protocol itself, so no system library is needed.
pub fn host() -> Result<cpal::Host, Error> {
    Ok(cpal::host_from_id(cpal::HostId::PulseAudio)?)
}

/// The monitor source of the output sink, which carries everything played to it. Both servers
/// name it after the sink.
pub fn source(
    host: &cpal::Host,
    output: cpal::Device,
) -> Result<(cpal::Device, cpal::StreamConfig), Error> {
    let name = format!("{}.monitor", output.id()?.id());
    let monitor = host
        .device_by_id(&cpal::DeviceId::new(cpal::HostId::PulseAudio, &name))
        .ok_or_else(|| Error(format!("no source named {name}")))?;
    let mut config = monitor.default_input_config()?.config();
    // Without a fixed size PulseAudio delivers about 100 ms at a time.
    config.buffer_size = cpal::BufferSize::Fixed(config.sample_rate / 100);
    Ok((monitor, config))
}
