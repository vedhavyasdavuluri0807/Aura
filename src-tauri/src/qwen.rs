use crate::{
    models::AppSettings,
    vedh::{GenerationOutput, PromptMessage},
};
use candle_core::{quantized::gguf_file, Device, Tensor};
use candle_transformers::{generation::LogitsProcessor, models::quantized_qwen2::ModelWeights};
use std::{fs::File, io::BufReader, path::Path, time::Instant};
use tokenizers::Tokenizer;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
pub struct Qwen {
    model: ModelWeights,
    tokenizer: Tokenizer,
    context: usize,
}

impl Qwen {
    pub fn load(path: &Path) -> Result<Self> {
        let tokenizer = Tokenizer::from_file(path.with_file_name("tokenizer.json"))?;
        let mut file = BufReader::new(File::open(path)?);
        let gg = gguf_file::Content::read(&mut file)?;
        let number = |name: &str| -> Result<usize> {
            Ok(gg
                .metadata
                .get(name)
                .ok_or("Missing Qwen metadata")?
                .to_u32()? as usize)
        };
        let heads = number("qwen2.attention.head_count")?;
        let kv = number("qwen2.attention.head_count_kv")?;
        let width = number("qwen2.embedding_length")?;
        let context = number("qwen2.context_length")?;
        if heads == 0
            || kv == 0
            || heads % kv != 0
            || width == 0
            || width % heads != 0
            || width / heads > 512
            || width / heads % 2 != 0
            || !(1..=262144).contains(&context)
            || number("qwen2.block_count")? > 128
        {
            return Err("Invalid or unsupported Qwen dimensions".into());
        }
        let vocab = gg
            .tensor_infos
            .get("token_embd.weight")
            .ok_or("Missing embeddings")?
            .shape
            .dims2()?
            .0;
        if ["<|im_start|>", "<|im_end|>"]
            .iter()
            .any(|t| tokenizer.token_to_id(t).is_none())
            || tokenizer
                .get_vocab(true)
                .values()
                .any(|&id| id as usize >= vocab)
        {
            return Err("Choose the matching Qwen Instruct tokenizer.json".into());
        }
        Ok(Self {
            model: ModelWeights::from_gguf(gg, &mut file, &Device::Cpu)?,
            tokenizer,
            context,
        })
    }

    pub fn generate(
        &mut self,
        messages: Vec<PromptMessage>,
        settings: &AppSettings,
        stop: impl Fn() -> bool,
        mut emit: impl FnMut(&str, &str),
    ) -> Result<GenerationOutput> {
        self.model.clear_kv_cache();
        let start = Instant::now();
        let mut prompt = String::new();
        for msg in messages {
            let body = msg
                .content
                .as_str()
                .ok_or("Qwen supports text attachments only")?;
            let body = body.replace("<|", "< |");
            prompt.push_str(&format!("<|im_start|>{}\n{}<|im_end|>\n", msg.role, body));
        }
        prompt.push_str("<|im_start|>assistant\n");
        let encoded = self.tokenizer.encode(prompt, false)?;
        let ids = encoded.get_ids();
        let limit = self.context.min(settings.context_length as usize);
        if ids.is_empty() || ids.len() >= limit {
            return Err("Context full. Shorten the conversation or increase context length.".into());
        }
        let mut sampler = LogitsProcessor::new(
            42,
            Some(settings.temperature as f64),
            Some(settings.top_p as f64),
        );
        let mut decoder = self.tokenizer.decode_stream(true);
        let mut text = String::new();
        let mut count = 0;
        let mut pos = 0;
        let mut last = [0u32];
        let mut stopped = false;
        let output_limit = (limit - ids.len()).min(settings.max_tokens as usize);
        while count < output_limit {
            if stop() {
                stopped = true;
                break;
            }
            let chunk = if pos < ids.len() {
                &ids[pos..ids.len().min(pos + 128)]
            } else {
                &last[..]
            };
            let input = Tensor::new(chunk, &Device::Cpu)?.unsqueeze(0)?;
            let logits = self.model.forward(&input, pos)?;
            pos += chunk.len();
            if pos < ids.len() {
                continue;
            }
            let token = sampler.sample(&logits.squeeze(0)?)?;
            if ["<|im_end|>", "<|endoftext|>", "<|im_start|>"]
                .iter()
                .any(|t| self.tokenizer.token_to_id(t) == Some(token))
            {
                break;
            }
            last[0] = token;
            count += 1;
            if let Some(piece) = decoder.step(token)? {
                text.push_str(&piece);
                emit(&piece, &text);
            }
        }
        Ok(GenerationOutput {
            full_content: text,
            stopped,
            token_count: Some(count as u32),
            generation_ms: start.elapsed().as_millis() as u64,
        })
    }
    pub fn release_cache(&mut self) {
        self.model.clear_kv_cache();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use candle_core::{
        quantized::{gguf_file::Value, GgmlDType, QTensor},
        DType,
    };
    #[test]
    fn runs_cpu_layer_and_streams() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let path = tmp.path().join("tiny.gguf");
        std::fs::write(
            tmp.path().join("tokenizer.json"),
            r#"{"model":{"type":"WordLevel","vocab":{"hello":0,"<|im_start|>":1,"<|im_end|>":2,"unknown":3},"unk_token":"unknown"}}"#,
        )?;
        let ones = |shape: Vec<usize>| {
            QTensor::quantize(
                &Tensor::ones(shape, DType::F32, &Device::Cpu)?,
                GgmlDType::F32,
            )
        };
        let matrix = ones(vec![32, 32])?;
        let vector = ones(vec![32])?;
        let embedding = ones(vec![4, 32])?;
        let mut weights = vec![0f32; 128];
        weights[..32].fill(1.);
        let output = QTensor::quantize(
            &Tensor::from_vec(weights, (4, 32), &Device::Cpu)?,
            GgmlDType::Q4_0,
        )?;
        gguf_file::write(
            &mut File::create(&path)?,
            &[
                ("general.architecture", &Value::String("qwen2".into())),
                ("qwen2.attention.head_count", &Value::U32(1)),
                ("qwen2.attention.head_count_kv", &Value::U32(1)),
                ("qwen2.embedding_length", &Value::U32(32)),
                ("qwen2.context_length", &Value::U32(64)),
                ("qwen2.block_count", &Value::U32(1)),
                ("qwen2.attention.layer_norm_rms_epsilon", &Value::F32(1e-5)),
            ],
            &[
                ("token_embd.weight", &embedding),
                ("output_norm.weight", &vector),
                ("output.weight", &output),
                ("blk.0.attn_q.weight", &matrix),
                ("blk.0.attn_k.weight", &matrix),
                ("blk.0.attn_v.weight", &matrix),
                ("blk.0.attn_q.bias", &vector),
                ("blk.0.attn_k.bias", &vector),
                ("blk.0.attn_v.bias", &vector),
                ("blk.0.attn_output.weight", &matrix),
                ("blk.0.ffn_gate.weight", &matrix),
                ("blk.0.ffn_down.weight", &matrix),
                ("blk.0.ffn_up.weight", &matrix),
                ("blk.0.attn_norm.weight", &vector),
                ("blk.0.ffn_norm.weight", &vector),
            ],
        )?;
        assert_eq!(crate::vedh::inspect(&path)?.architecture, "qwen2");
        let mut engine = Qwen::load(&path)?;
        let settings = AppSettings {
            max_tokens: 3,
            temperature: 0.,
            ..Default::default()
        };
        let mut streamed = String::new();
        let out = engine.generate(
            vec![],
            &settings,
            || false,
            |piece, _| streamed.push_str(piece),
        )?;
        assert_eq!(out.token_count, Some(3));
        assert_eq!(streamed, "hello hello hello");
        assert_eq!(streamed, out.full_content);
        assert!(
            engine
                .generate(vec![], &settings, || true, |_, _| panic!())?
                .stopped
        );
        Ok(())
    }
}
