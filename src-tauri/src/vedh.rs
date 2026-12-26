use crate::{
    error::{AuraError, AuraResult},
    gguf::GgufMetadata,
    models::{AppSettings, ModelRecord},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};
use tokio::{process::Command, sync::Mutex};
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PromptMessage {
    pub role: String,
    pub content: serde_json::Value,
}

#[derive(Debug, Clone)]
pub struct GenerationOutput {
    pub full_content: String,
    pub stopped: bool,
    pub token_count: Option<u32>,
    pub generation_ms: u64,
}

pub fn inspect(path: &Path) -> AuraResult<GgufMetadata> {
    if path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("gguf"))
    {
        let meta = crate::gguf::parse_gguf_metadata(path)?;
        if meta.architecture != "qwen2" || !path.with_file_name("tokenizer.json").is_file() {
            return Err(AuraError::InvalidModel(
                "Choose Qwen2 or Qwen2.5 Instruct GGUF beside its tokenizer.json".into(),
            ));
        }
        return Ok(meta);
    }
    let invalid = || {
        AuraError::InvalidModel(
            "Choose VEDH config.json beside tokenizer.json and exported weights.".into(),
        )
    };
    if path.file_name().and_then(|x| x.to_str()) != Some("config.json")
        || path.metadata()?.len() > 1048576
    {
        return Err(invalid());
    }
    let dir = path.parent().ok_or_else(invalid)?;
    if !dir.join("tokenizer.json").is_file() {
        return Err(invalid());
    }
    let cfg: serde_json::Value = serde_json::from_slice(&std::fs::read(path)?)?;
    let context_length = cfg["model"]["context_length"]
        .as_u64()
        .and_then(|v| u32::try_from(v).ok())
        .filter(|v| *v > 0)
        .ok_or_else(invalid)?;
    let mut weights = [
        ("model.vedhq", "INT8"),
        ("model.vedhq4", "INT4"),
        ("model.safetensors", "F32"),
    ]
    .into_iter()
    .filter(|(name, _)| dir.join(name).is_file());
    let (name, precision) = weights.next().ok_or_else(invalid)?;
    let size = dir.join(name).metadata()?.len();
    if size == 0 || weights.next().is_some() {
        return Err(invalid());
    }
    Ok(GgufMetadata {
        version: 1,
        name: cfg["model_name"].as_str().unwrap_or("VEDH").into(),
        architecture: "VEDH".into(),
        quantization: precision.into(),
        context_length,
        embedding_length: None,
        parameter_count: None,
        file_size: size,
        estimated_ram_bytes: size.saturating_add(512 * 1024 * 1024),
        is_embedding: false,
    })
}
#[derive(Clone)]
enum Engine {
    Vedh(PathBuf),
    Qwen(Arc<Mutex<crate::qwen::Qwen>>),
}
#[derive(Default)]
pub struct VedhManager {
    models: Mutex<HashMap<String, (Engine, PathBuf, Arc<AtomicBool>)>>,
    active_generations: Mutex<HashMap<String, Arc<AtomicBool>>>,
    worker: Mutex<()>,
}
fn limits(cmd: &mut Command, settings: &AppSettings) -> AuraResult<()> {
    let mut sys = sysinfo::System::new();
    sys.refresh_memory();
    let mb = (sys.available_memory() / 1048576).saturating_sub(1024);
    if mb < 128 {
        return Err(AuraError::InsufficientMemory(
            "Free more RAM before starting VEDH.".into(),
        ));
    }
    cmd.kill_on_drop(true)
        .arg("--max-memory-mb")
        .arg(mb.to_string())
        .arg("--max-context")
        .arg(settings.context_length.to_string());
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn requires_one_export_and_tokenizer() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let config = dir.join("config.json");
        std::fs::write(&config, r#"{"model":{"context_length":512}}"#).unwrap();
        std::fs::write(dir.join("model.vedhq4"), b"weights").unwrap();
        assert!(inspect(&config).is_err());
        std::fs::write(dir.join("tokenizer.json"), "{}").unwrap();
        assert_eq!(inspect(&config).unwrap().quantization, "INT4");
        std::fs::write(dir.join("model.safetensors"), b"weights").unwrap();
        assert!(inspect(&config).is_err());
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn cli_contract_and_stop() {
        use std::os::unix::fs::PermissionsExt;
        let tmp = tempfile::tempdir().unwrap();
        let bin = tmp.path().join("vedh-cli");
        std::fs::write(
            &bin,
            r#"#!/bin/sh
test "$1" = generate || exit 2
test "$6" = --prompt || exit 3
echo '{"generated_text":"Hello","generated_token_ids":[2]}'
"#,
        )
        .unwrap();
        std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o700)).unwrap();
        let manager = VedhManager::new();
        manager.models.lock().await.insert(
            "m".into(),
            (
                Engine::Vedh(bin),
                tmp.path().into(),
                Arc::new(AtomicBool::new(false)),
            ),
        );
        let flag = manager.register_generation("chat").await;
        let settings = AppSettings::default();
        let result = manager
            .stream_chat_completion("m", vec![], &settings, flag.clone(), |_, _| {})
            .await
            .unwrap();
        assert_eq!(result.full_content, "Hello");
        assert_eq!(result.token_count, Some(1));
        assert!(manager.cancel_generation("chat").await);
        assert!(
            manager
                .stream_chat_completion("m", vec![], &settings, flag, |_, _| panic!())
                .await
                .unwrap()
                .stopped
        );
        manager.stop_model("m").await.unwrap();
        assert!(manager.active_models().await.is_empty());
    }
}

impl VedhManager {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn discover(path: Option<&str>) -> Option<PathBuf> {
        let p = PathBuf::from(path?);
        if p.is_absolute()
            && p.is_file()
            && matches!(p.file_name()?.to_str()?, "vedh-cli" | "vedh-cli.exe")
        {
            Some(p)
        } else {
            None
        }
    }
    pub async fn active_models(&self) -> HashSet<String> {
        self.models.lock().await.keys().cloned().collect()
    }
    pub async fn start_model(&self, model: &ModelRecord, settings: &AppSettings) -> AuraResult<()> {
        let path = Path::new(&model.file_path);
        let meta = inspect(path)?;
        let dir = path.parent().unwrap().to_owned();
        let _guard = self.worker.lock().await;
        if meta.architecture == "qwen2" {
            let path = path.to_owned();
            let engine = tokio::task::spawn_blocking(move || {
                let mut sys = sysinfo::System::new();
                sys.refresh_memory();
                if sys.available_memory()
                    < meta.estimated_ram_bytes.saturating_add(1024 * 1024 * 1024)
                {
                    return Err(AuraError::InsufficientMemory(
                        "Free RAM or choose a smaller GGUF.".into(),
                    ));
                }
                crate::qwen::Qwen::load(&path).map_err(|e| AuraError::ModelRuntime(e.to_string()))
            })
            .await
            .map_err(|e| AuraError::ModelRuntime(e.to_string()))??;
            self.models.lock().await.insert(
                model.id.clone(),
                (
                    Engine::Qwen(Arc::new(Mutex::new(engine))),
                    dir,
                    Arc::new(AtomicBool::new(false)),
                ),
            );
            return Ok(());
        }
        let bin = Self::discover(settings.vedh_cli_path.as_deref()).ok_or_else(|| {
            AuraError::ModelRuntime("Choose a trusted vedh-cli executable in Settings.".into())
        })?;
        let mut cmd = Command::new(&bin);
        cmd.args(["info", "--model-dir"]).arg(&dir);
        limits(&mut cmd, settings)?;
        let out = tokio::time::timeout(Duration::from_secs(120), cmd.output())
            .await
            .map_err(|_| AuraError::ModelRuntime("Model check timed out".into()))??;
        if !out.status.success()
            || serde_json::from_slice::<serde_json::Value>(&out.stdout)?["effective_ctx"]
                .as_u64()
                .is_none()
        {
            return Err(AuraError::ModelRuntime(
                "VEDH could not load the export. Check its format and available RAM.".into(),
            ));
        }
        self.models.lock().await.insert(
            model.id.clone(),
            (Engine::Vedh(bin), dir, Arc::new(AtomicBool::new(false))),
        );
        Ok(())
    }
    pub async fn stop_model(&self, id: &str) -> AuraResult<()> {
        if let Some((_, _, flag)) = self.models.lock().await.remove(id) {
            flag.store(true, Ordering::SeqCst);
        }
        Ok(())
    }
    pub async fn stop_all(&self) {
        for (_, (_, _, flag)) in self.models.lock().await.drain() {
            flag.store(true, Ordering::SeqCst);
        }
    }
    pub async fn cancel_generation(&self, conversation_id: &str) -> bool {
        let gens = self.active_generations.lock().await;
        if let Some(flag) = gens.get(conversation_id) {
            flag.store(true, Ordering::SeqCst);
            true
        } else {
            false
        }
    }

    pub async fn register_generation(&self, conversation_id: &str) -> Arc<AtomicBool> {
        let mut gens = self.active_generations.lock().await;
        if let Some(existing) = gens.get(conversation_id) {
            existing.store(true, Ordering::SeqCst);
        }
        let flag = Arc::new(AtomicBool::new(false));
        gens.insert(conversation_id.to_string(), flag.clone());
        flag
    }

    pub async fn unregister_generation(&self, conversation_id: &str, flag: &Arc<AtomicBool>) {
        let mut gens = self.active_generations.lock().await;
        if let Some(current) = gens.get(conversation_id) {
            if Arc::ptr_eq(current, flag) {
                gens.remove(conversation_id);
            }
        }
    }

    pub async fn stream_chat_completion<F>(
        &self,
        model_id: &str,
        messages: Vec<PromptMessage>,
        settings: &AppSettings,
        cancel_flag: Arc<AtomicBool>,
        mut on_delta: F,
    ) -> AuraResult<GenerationOutput>
    where
        F: FnMut(&str, &str) + Send + 'static,
    {
        let (bin, dir, unloaded) = self
            .models
            .lock()
            .await
            .get(model_id)
            .cloned()
            .ok_or_else(|| AuraError::ModelRuntime("Start the selected model first.".into()))?;
        let bin = match bin {
            Engine::Vedh(path) => path,
            Engine::Qwen(model) => {
                let _guard = self.worker.lock().await;
                let settings = settings.clone();
                return tokio::task::spawn_blocking(move || {
                    let mut engine = model.blocking_lock();
                    let result = engine.generate(
                        messages,
                        &settings,
                        || cancel_flag.load(Ordering::SeqCst) || unloaded.load(Ordering::SeqCst),
                        on_delta,
                    );
                    engine.release_cache();
                    result.map_err(|e| AuraError::ModelRuntime(e.to_string()))
                })
                .await
                .map_err(|e| AuraError::ModelRuntime(e.to_string()))?;
            }
        };
        let mut prompt = String::new();
        for msg in messages {
            let content = msg.content.as_str().ok_or_else(|| {
                AuraError::ModelRuntime(
                    "VEDH currently supports text only. Remove image attachments.".into(),
                )
            })?;
            prompt.push_str(&format!("{}: {}\n", msg.role, content));
        }
        prompt.push_str("assistant:");
        if prompt.len() > 24000 || prompt.contains('\0') {
            return Err(AuraError::ModelRuntime(
                "Prompt is too long or contains nulls. Start a shorter chat.".into(),
            ));
        }
        let start = Instant::now();
        let run = async {
            let _guard = self.worker.lock().await;
            let mut cmd = Command::new(bin);
            cmd.args(["generate", "--model-dir"])
                .arg(&dir)
                .arg("--tokenizer")
                .arg(dir.join("tokenizer.json"))
                .arg("--prompt")
                .arg(prompt)
                .arg("--temperature")
                .arg(settings.temperature.to_string())
                .arg("--top-p")
                .arg(settings.top_p.to_string())
                .arg("--max-new-tokens")
                .arg(settings.max_tokens.to_string());
            limits(&mut cmd, settings)?;
            let out = cmd.output().await?;
            if !out.status.success() {
                return Err(AuraError::ModelRuntime(
                    "VEDH generation failed. Check the tokenizer, memory and model export.".into(),
                ));
            }
            let json: serde_json::Value = serde_json::from_slice(&out.stdout)?;
            let reply = json["generated_text"]
                .as_str()
                .ok_or_else(|| AuraError::ModelRuntime("Unexpected VEDH response".into()))?;
            on_delta(reply, reply);
            Ok(GenerationOutput {
                full_content: reply.into(),
                token_count: json["generated_token_ids"]
                    .as_array()
                    .map(|v| v.len() as u32),
                generation_ms: start.elapsed().as_millis() as u64,
                stopped: false,
            })
        };
        tokio::select! {
        biased;
        _=async{while !cancel_flag.load(Ordering::SeqCst)&& !unloaded.load(Ordering::SeqCst){tokio::time::sleep(Duration::from_millis(40)).await;}}=>Ok(GenerationOutput{full_content:String::new(),token_count:None,generation_ms:start.elapsed().as_millis() as u64,stopped:true}),
        result=run=>result,
        }
    }
}
