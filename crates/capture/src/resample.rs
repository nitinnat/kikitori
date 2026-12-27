use std::f64::consts::PI;

/// Zero crossings of the low-pass kernel on each side of its centre.
const LOBES: f64 = 10.0;

/// Downmixes interleaved frames to mono and resamples them to `SAMPLE_RATE` with a
/// Hann-windowed sinc low-pass.
pub struct Resampler {
    channels: usize,
    /// Input samples per output sample.
    step: f64,
    /// Kernel cutoff in cycles per input sample.
    cutoff: f64,
    half: usize,
    input: Vec<f32>,
    /// Position in `input` of the next output sample.
    pos: f64,
    output: Vec<f32>,
}

impl Resampler {
    pub fn new(rate: u32, channels: usize) -> Self {
        let step = rate as f64 / crate::SAMPLE_RATE as f64;
        let cutoff = 0.45 / step.max(1.0);
        let half = (LOBES / (2.0 * cutoff)).ceil() as usize;
        Self {
            channels,
            step,
            cutoff,
            half,
            input: Vec::new(),
            pos: half as f64,
            output: Vec::new(),
        }
    }

    pub fn push(&mut self, interleaved: &[f32]) -> &[f32] {
        let mono = interleaved
            .chunks_exact(self.channels)
            .map(|frame| frame.iter().sum::<f32>() / self.channels as f32);
        self.input.extend(mono);
        self.output.clear();

        while self.pos as usize + self.half < self.input.len() {
            let first = self.pos as usize - self.half + 1;
            let mut sum = 0.0;
            for (i, &sample) in self.input[first..first + 2 * self.half].iter().enumerate() {
                let x = (first + i) as f64 - self.pos;
                let sinc = match 2.0 * PI * self.cutoff * x {
                    0.0 => 1.0,
                    t => t.sin() / t,
                };
                let window = 0.5 + 0.5 * (PI * x / self.half as f64).cos();
                sum += sample as f64 * 2.0 * self.cutoff * sinc * window;
            }
            self.output.push(sum as f32);
            self.pos += self.step;
        }

        let consumed = self.pos as usize - self.half;
        self.input.drain(..consumed);
        self.pos -= consumed as f64;
        &self.output
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// RMS of a stereo sine after resampling, fed in uneven chunks, and the output length.
    fn rms(rate: u32, hz: f64) -> (f64, usize) {
        let input: Vec<f32> = (0..rate as usize)
            .flat_map(|i| [(2.0 * PI * hz * i as f64 / rate as f64).sin() as f32; 2])
            .collect();
        let mut resampler = Resampler::new(rate, 2);
        let out: Vec<f32> = input
            .chunks(2 * 471)
            .flat_map(|chunk| resampler.push(chunk).to_vec())
            .collect();
        let power = out[1000..].iter().map(|&s| (s as f64).powi(2)).sum::<f64>();
        ((power / (out.len() - 1000) as f64).sqrt(), out.len())
    }

    #[test]
    fn keeps_speech_band_and_removes_what_would_alias() {
        for rate in [44_100, 48_000, 96_000] {
            let (kept, len) = rms(rate, 1_000.0);
            assert!((kept - 0.707).abs() < 0.01, "{rate}: {kept}");
            assert!((15_900..=16_000).contains(&len), "{rate}: {len}");
            let (removed, _) = rms(rate, 12_000.0);
            assert!(removed < 0.01, "{rate}: {removed}");
        }
    }

    #[test]
    fn passes_16k_through() {
        let (kept, len) = rms(16_000, 1_000.0);
        assert!((kept - 0.707).abs() < 0.01, "{kept}");
        assert!((15_900..=16_000).contains(&len), "{len}");
    }
}
