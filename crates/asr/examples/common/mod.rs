use asr::{Config, Transcriber};

/// Loads the models named by `ASR_MODEL` (sherpa-onnx's offline model config as JSON) and
/// `ASR_VAD` (path to `silero_vad.onnx`).
pub fn transcriber() -> Result<Transcriber, Box<dyn std::error::Error>> {
    let model = std::env::var("ASR_MODEL").map_err(|_| "set ASR_MODEL")?;
    let vad_model = std::env::var("ASR_VAD").map_err(|_| "set ASR_VAD")?;
    Ok(Transcriber::new(Config {
        model: serde_json::from_str(&model)?,
        vad_model,
    })?)
}

pub fn print(at: f64, event: &types::Transcript) {
    match event {
        types::Transcript::Partial(text) => println!("{at:8.2}  partial  {text}"),
        types::Transcript::Final(text) => println!("{at:8.2}  FINAL    {text}"),
    }
}
