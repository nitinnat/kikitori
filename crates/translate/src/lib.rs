//! Translation with a local model run through llama.cpp. The model, its prompt and its
//! decoding settings come from the language pack; nothing here knows the languages.
//!
//! Decoding is greedy. The prompt holds only the line, so `context` is not used yet.

use std::error::Error;
use std::num::NonZeroU32;

use llama_cpp_2::LogOptions;
use llama_cpp_2::context::LlamaContext;
use llama_cpp_2::context::params::LlamaContextParams;
use llama_cpp_2::llama_backend::LlamaBackend;
use llama_cpp_2::llama_batch::LlamaBatch;
use llama_cpp_2::model::LlamaModel;
use llama_cpp_2::model::params::LlamaModelParams;
use llama_cpp_2::sampling::LlamaSampler;
use llama_cpp_2::token::LlamaToken;
use llama_cpp_2::vocab::LlamaVocab;
use serde::Deserialize;

/// Tokens of prompt and answer together.
const CONTEXT: u32 = 1024;

#[derive(Clone, Debug, Deserialize)]
pub struct Config {
    /// Path to a GGUF model.
    pub model: String,
    /// The whole prompt in the model's own format, special tokens written out, with `{line}`
    /// where the line goes.
    pub prompt: String,
    pub max_tokens: usize,
    /// Text that ends the answer, besides the model's end-of-generation tokens.
    #[serde(default)]
    pub stop: Vec<String>,
}

self_cell::self_cell!(
    /// The context is kept between lines: making one takes about 20 ms.
    struct Loaded {
        owner: LlamaModel,
        #[covariant]
        dependent: LlamaContext,
    }
);

pub struct Llama {
    loaded: Loaded,
    _backend: LlamaBackend,
    config: Config,
    /// Set when the tokenizer turns "\n" into the unknown token but the vocabulary has a
    /// newline token, as llama.cpp does with some T5-style (unigram) tokenizers.
    newline: Option<LlamaToken>,
}

impl Llama {
    /// Loads the model, on the GPU where there is one. Only one can be open per process.
    pub fn open(config: Config) -> Result<Self, Box<dyn Error>> {
        llama_cpp_2::send_logs_to_tracing(LogOptions::default().with_logs_enabled(false));
        let backend = LlamaBackend::init()?;
        let model =
            LlamaModel::load_from_file(&backend, &config.model, &LlamaModelParams::default())?;
        let vocab = model.vocab();
        let newline = (vocab.detokenize(&vocab.tokenize(b"\n", false, true), false, false)
            != b"\n")
            .then(|| {
                vocab
                    .tokens()
                    .find(|&t| vocab.text(t).is_some_and(|s| s.to_bytes() == b"\n"))
            })
            .flatten();
        let params = LlamaContextParams::default()
            .with_n_ctx(NonZeroU32::new(CONTEXT))
            .with_n_batch(CONTEXT);
        let loaded = Loaded::try_new(model, |model| model.new_context(&backend, params))?;
        Ok(Self {
            loaded,
            _backend: backend,
            config,
            newline,
        })
    }
}

fn tokenize(vocab: &LlamaVocab, newline: Option<LlamaToken>, prompt: &str) -> Vec<LlamaToken> {
    let Some(newline) = newline else {
        return vocab.tokenize(prompt.as_bytes(), false, true);
    };
    let mut tokens = Vec::new();
    for (i, part) in prompt.split('\n').enumerate() {
        if i > 0 {
            tokens.push(newline);
        }
        tokens.extend(vocab.tokenize(part.as_bytes(), false, true));
    }
    tokens
}

impl types::Translator for Llama {
    fn translate(&mut self, line: &str, _context: &[String]) -> Result<String, Box<dyn Error>> {
        let prompt = self.config.prompt.replace("{line}", line);
        let Self {
            loaded,
            config,
            newline,
            ..
        } = self;
        let answer = loaded.with_dependent_mut(|model, ctx| -> Result<_, Box<dyn Error>> {
            let vocab = model.vocab();
            let prompt = tokenize(&vocab, *newline, &prompt);
            ctx.clear_kv_cache();
            let mut sampler = LlamaSampler::greedy();
            let mut batch = LlamaBatch::new(CONTEXT as usize, 1);
            let last = prompt.len() - 1;
            for (i, &token) in prompt.iter().enumerate() {
                batch.add(token, i as i32, &[0], i == last)?;
            }
            let mut answer = Vec::new();
            for pos in prompt.len()..prompt.len() + config.max_tokens {
                ctx.decode(&mut batch)?;
                let token = sampler.sample(ctx, batch.n_tokens() - 1);
                if vocab.is_eog(token) {
                    break;
                }
                answer.extend(vocab.token_to_piece(token, false, None));
                if config
                    .stop
                    .iter()
                    .any(|s| String::from_utf8_lossy(&answer).contains(s.as_str()))
                {
                    break;
                }
                batch.clear();
                batch.add(token, pos as i32, &[0], true)?;
            }
            Ok(String::from_utf8_lossy(&answer).into_owned())
        })?;

        let end = config
            .stop
            .iter()
            .filter_map(|s| answer.find(s.as_str()))
            .min();
        let answer = &answer[..end.unwrap_or(answer.len())];
        // A caption is one line; models sometimes add a note or a second version after it.
        Ok(answer
            .lines()
            .map(str::trim)
            .find(|l| !l.is_empty())
            .unwrap_or("")
            .to_string())
    }
}
