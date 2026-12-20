use crate::error::{AuraError, AuraResult};
use crate::models::{AppSettings, ModelRecord};
use crate::security::ensure_loopback_url;
use futures_util::StreamExt;
use rand::RngCore;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::HashMap;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use sysinfo::System;
use tokio::sync::Mutex;

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;
#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x08000000;

pub struct RunningModelProcess {
    pub model_id: String,
    pub port: u16,
    pub api_key: String,
    pub is_embedding: bool,
    child: Child,
}

impl RunningModelProcess {
    pub fn terminate(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Drop for RunningModelProcess {
    fn drop(&mut self) {
        self.terminate();
    }
}

pub struct LlamaManager {
    processes: Mutex<HashMap<String, RunningModelProcess>>,
    active_generations: Mutex<HashMap<String, Arc<AtomicBool>>>,
    client: Client,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpenAiMessage {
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

impl LlamaManager {
    pub fn new() -> Self {
        // Strictly no_proxy so local loopback traffic never passes through a proxy.
        let client = Client::builder()
            .no_proxy()
            .connect_timeout(Duration::from_secs(5))
            .build()
            .expect("Failed to build local HTTP client");
        Self {
            processes: Mutex::new(HashMap::new()),
            active_generations: Mutex::new(HashMap::new()),
            client,
        }
    }

    pub fn discover_llama_server(configured_path: Option<&str>) -> Option<PathBuf> {
        if let Some(p) = configured_path {
            let trimmed = p.trim();
            if !trimmed.is_empty() {
                let path = PathBuf::from(trimmed);
                if path.is_file() {
                    return Some(path);
                }
            }
        }

        let exe_name = if cfg!(target_os = "windows") {
            "llama-server.exe"
        } else {
            "llama-server"
        };

        // 1. Check alongside Aura executable
        if let Ok(current_exe) = std::env::current_exe() {
            if let Some(dir) = current_exe.parent() {
                let candidates = [dir.join(exe_name), dir.join("bin").join(exe_name)];
                for c in candidates {
                    if c.is_file() {
                        return Some(c);
                    }
                }
            }
        }

        // 2. Check PATH
        if let Some(paths) = std::env::var_os("PATH") {
            for dir in std::env::split_paths(&paths) {
                let cand = dir.join(exe_name);
                if cand.is_file() {
                    return Some(cand);
                }
            }
        }

        // 3. Common Windows winget / local install locations
        #[cfg(target_os = "windows")]
        {
            if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
                let winget_pkgs = PathBuf::from(&local_app_data)
                    .join("Microsoft")
                    .join("WinGet")
                    .join("Packages");
                if winget_pkgs.is_dir() {
                    if let Ok(entries) = std::fs::read_dir(&winget_pkgs) {
                        for entry in entries.flatten() {
                            let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
                            if name.contains("llamacpp") || name.contains("llama.cpp") {
                                for walked in walkdir::WalkDir::new(entry.path()).max_depth(3).into_iter().flatten() {
                                    if walked.file_type().is_file()
                                        && walked
                                            .file_name()
                                            .to_string_lossy()
                                            .eq_ignore_ascii_case(exe_name)
                                    {
                                        return Some(walked.path().to_path_buf());
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        None
    }

    fn allocate_loopback_port() -> AuraResult<u16> {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let port = listener.local_addr()?.port();
        Ok(port)
    }

    fn generate_session_key() -> String {
        let mut bytes = [0u8; 24];
        rand::thread_rng().fill_bytes(&mut bytes);
        hex::encode(bytes)
    }

    pub async fn active_ports(&self) -> HashMap<String, u16> {
        let mut map = HashMap::new();
        let mut procs = self.processes.lock().await;
        let mut dead = Vec::new();
        for (id, proc_info) in procs.iter_mut() {
            match proc_info.child.try_wait() {
                Ok(None) => {
                    map.insert(id.clone(), proc_info.port);
                }
                _ => {
                    dead.push(id.clone());
                }
            }
        }
        for id in dead {
            procs.remove(&id);
        }
        map
    }

    pub async fn get_running_info(&self, model_id: &str) -> Option<(u16, String, bool)> {
        let mut procs = self.processes.lock().await;
        if let Some(p) = procs.get_mut(model_id) {
            if let Ok(None) = p.child.try_wait() {
                return Some((p.port, p.api_key.clone(), p.is_embedding));
            }
            procs.remove(model_id);
        }
        None
    }

    pub async fn get_running_embedding_endpoint(&self, preferred_model_id: Option<&str>) -> Option<(u16, String)> {
        let mut procs = self.processes.lock().await;
        if let Some(pref) = preferred_model_id {
            if let Some(p) = procs.get_mut(pref) {
                if p.is_embedding && matches!(p.child.try_wait(), Ok(None)) {
                    return Some((p.port, p.api_key.clone()));
                }
            }
        }
        for p in procs.values_mut() {
            if p.is_embedding && matches!(p.child.try_wait(), Ok(None)) {
                return Some((p.port, p.api_key.clone()));
            }
        }
        None
    }

    pub async fn start_model(
        &self,
        model: &ModelRecord,
        settings: &AppSettings,
    ) -> AuraResult<u16> {
        // Check if already running
        if let Some((port, _, _)) = self.get_running_info(&model.id).await {
            return Ok(port);
        }

        // Validate model file exists
        let model_path = Path::new(&model.file_path);
        if !model_path.is_file() {
            return Err(AuraError::NotFound(format!(
                "Model file not found at '{}'. It may have been moved or deleted.",
                model.file_path
            )));
        }

        // Check available RAM before launching
        let mut sys = System::new_all();
        sys.refresh_memory();
        let avail_mem = sys.available_memory();
        if avail_mem > 0 && model.estimated_ram_bytes > avail_mem {
            let need_gb = model.estimated_ram_bytes as f64 / (1024.0 * 1024.0 * 1024.0);
            let avail_gb = avail_mem as f64 / (1024.0 * 1024.0 * 1024.0);
            return Err(AuraError::InsufficientMemory(format!(
                "Model '{}' requires approximately {:.2} GB of RAM, but only {:.2} GB is currently available. Unload other models or choose a smaller quantization.",
                model.name, need_gb, avail_gb
            )));
        }

        // Locate llama-server binary
        let server_bin = Self::discover_llama_server(settings.llama_server_path.as_deref()).ok_or_else(|| {
            AuraError::ModelRuntime(
                "llama.cpp server binary (llama-server) was not found. Install llama.cpp or set its path in Settings → Models.".to_string(),
            )
        })?;

        let port = Self::allocate_loopback_port()?;
        let api_key = Self::generate_session_key();
        let ctx_size = settings.context_length.min(model.context_length.max(512));

        let mut cmd = Command::new(&server_bin);
        cmd.arg("-m")
            .arg(model_path)
            .arg("--host")
            .arg("127.0.0.1")
            .arg("--port")
            .arg(port.to_string())
            .arg("-c")
            .arg(ctx_size.to_string())
            .arg("--api-key")
            .arg(&api_key)
            .arg("--no-webui")
            .stdout(Stdio::null())
            .stderr(Stdio::piped());

        if settings.gpu_layers > 0 {
            cmd.arg("-ngl").arg(settings.gpu_layers.to_string());
        } else if settings.gpu_layers < 0 {
            cmd.arg("-ngl").arg("99");
        }

        if model.is_embedding {
            cmd.arg("--embedding");
        }

        #[cfg(target_os = "windows")]
        cmd.creation_flags(CREATE_NO_WINDOW);

        let mut child = cmd.spawn().map_err(|e| {
            AuraError::ModelRuntime(format!("Failed to launch llama-server: {}", e))
        })?;

        let health_url = format!("http://127.0.0.1:{}/health", port);
        ensure_loopback_url(&health_url)?;

        // Poll /health until ready or process exits (up to 90s for large models)
        let deadline = Instant::now() + Duration::from_secs(90);
        let mut ready = false;
        while Instant::now() < deadline {
            if let Ok(Some(exit_status)) = child.try_wait() {
                let mut stderr_buf = String::new();
                if let Some(mut err_pipe) = child.stderr.take() {
                    use std::io::Read;
                    let _ = err_pipe.read_to_string(&mut stderr_buf);
                }
                let detail = stderr_buf
                    .lines()
                    .rev()
                    .take(6)
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                    .collect::<Vec<_>>()
                    .join(" | ");
                return Err(AuraError::ModelRuntime(format!(
                    "Model failed to start (exit {}). {}",
                    exit_status,
                    if detail.is_empty() {
                        "Check that the GGUF file is valid and RAM is sufficient.".to_string()
                    } else {
                        detail
                    }
                )));
            }

            if let Ok(resp) = self.client.get(&health_url).timeout(Duration::from_secs(2)).send().await {
                if resp.status().is_success() {
                    ready = true;
                    break;
                }
            }
            tokio::time::sleep(Duration::from_millis(300)).await;
        }

        if !ready {
            let _ = child.kill();
            let _ = child.wait();
            return Err(AuraError::ModelRuntime(
                "Timed out waiting for llama-server to finish loading the model.".to_string(),
            ));
        }

        let mut procs = self.processes.lock().await;
        procs.insert(
            model.id.clone(),
            RunningModelProcess {
                model_id: model.id.clone(),
                port,
                api_key,
                is_embedding: model.is_embedding,
                child,
            },
        );

        Ok(port)
    }

    pub async fn stop_model(&self, model_id: &str) -> AuraResult<()> {
        let mut procs = self.processes.lock().await;
        if let Some(mut proc_info) = procs.remove(model_id) {
            // Run blocking kill/wait cleanly
            tokio::task::spawn_blocking(move || {
                proc_info.terminate();
            })
            .await
            .map_err(|e| AuraError::ModelRuntime(format!("Failed stopping process: {}", e)))?;
        }
        Ok(())
    }

    pub async fn stop_all(&self) {
        let mut procs = self.processes.lock().await;
        let drained: Vec<RunningModelProcess> = procs.drain().map(|(_, p)| p).collect();
        for mut p in drained {
            p.terminate();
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
        messages: Vec<OpenAiMessage>,
        settings: &AppSettings,
        cancel_flag: Arc<AtomicBool>,
        mut on_delta: F,
    ) -> AuraResult<GenerationOutput>
    where
        F: FnMut(&str, &str),
    {
        let (port, api_key, _) = self.get_running_info(model_id).await.ok_or_else(|| {
            AuraError::ModelRuntime("The selected model is not running. Start it from Models or the model selector.".to_string())
        })?;

        let url = format!("http://127.0.0.1:{}/v1/chat/completions", port);
        ensure_loopback_url(&url)?;

        let payload = json!({
            "messages": messages,
            "stream": true,
            "temperature": settings.temperature,
            "top_p": settings.top_p,
            "max_tokens": settings.max_tokens,
        });

        let started = Instant::now();
        let resp = self
            .client
            .post(&url)
            .bearer_auth(&api_key)
            .json(&payload)
            .send()
            .await
            .map_err(|e| AuraError::ModelRuntime(format!("Failed to connect to local model: {}", e)))?;

        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            return Err(AuraError::ModelRuntime(format!(
                "Local model returned HTTP {}: {}",
                status, body
            )));
        }

        let mut stream = resp.bytes_stream();
        let mut buffer = String::new();
        let mut full_content = String::new();
        let mut pending_delta = String::new();
        let mut last_emit = Instant::now();
        let mut stopped = false;
        let mut completion_tokens: Option<u32> = None;

        while let Some(chunk_res) = stream.next().await {
            if cancel_flag.load(Ordering::SeqCst) {
                stopped = true;
                break;
            }

            let chunk = chunk_res
                .map_err(|e| AuraError::ModelRuntime(format!("Stream interrupted: {}", e)))?;
            buffer.push_str(&String::from_utf8_lossy(&chunk));

            while let Some(pos) = buffer.find('\n') {
                let line = buffer[..pos].trim().to_string();
                buffer.drain(..=pos);

                if line.is_empty() || !line.starts_with("data:") {
                    continue;
                }
                let data = line[5..].trim();
                if data == "[DONE]" {
                    break;
                }

                if let Ok(val) = serde_json::from_str::<serde_json::Value>(data) {
                    if let Some(usage) = val.get("usage").and_then(|u| u.get("completion_tokens")).and_then(|v| v.as_u64()) {
                        completion_tokens = Some(usage as u32);
                    }
                    if let Some(delta) = val
                        .get("choices")
                        .and_then(|c| c.get(0))
                        .and_then(|c| c.get("delta"))
                        .and_then(|d| d.get("content"))
                        .and_then(|s| s.as_str())
                    {
                        if !delta.is_empty() {
                            full_content.push_str(delta);
                            pending_delta.push_str(delta);
                        }
                    }
                }
            }

            // Micro-batch token emission (~20ms) for silky smooth streaming UI
            if !pending_delta.is_empty() && last_emit.elapsed() >= Duration::from_millis(20) {
                on_delta(&pending_delta, &full_content);
                pending_delta.clear();
                last_emit = Instant::now();
            }
        }

        if !pending_delta.is_empty() {
            on_delta(&pending_delta, &full_content);
        }

        let estimated_tokens = completion_tokens
            .or_else(|| {
                if full_content.is_empty() {
                    None
                } else {
                    Some(((full_content.len() as f32) / 4.0).ceil() as u32)
                }
            });

        Ok(GenerationOutput {
            full_content,
            stopped,
            token_count: estimated_tokens,
            generation_ms: started.elapsed().as_millis() as u64,
        })
    }

    pub async fn request_local_embedding(
        &self,
        port: u16,
        api_key: &str,
        text: &str,
    ) -> AuraResult<Vec<f32>> {
        let url = format!("http://127.0.0.1:{}/v1/embeddings", port);
        ensure_loopback_url(&url)?;
        let resp = self
            .client
            .post(&url)
            .bearer_auth(api_key)
            .json(&json!({ "input": text }))
            .timeout(Duration::from_secs(30))
            .send()
            .await
            .map_err(|e| AuraError::ModelRuntime(format!("Local embedding request failed: {}", e)))?;

        if !resp.status().is_success() {
            return Err(AuraError::ModelRuntime(format!(
                "Local embedding endpoint returned HTTP {}",
                resp.status()
            )));
        }

        let val: serde_json::Value = resp
            .json()
            .await
            .map_err(|e| AuraError::ModelRuntime(format!("Invalid embedding response: {}", e)))?;

        let vec_arr = val
            .get("data")
            .and_then(|d| d.get(0))
            .and_then(|item| item.get("embedding"))
            .and_then(|e| e.as_array())
            .ok_or_else(|| AuraError::ModelRuntime("Embedding response missing vector data.".to_string()))?;

        let mut out = Vec::with_capacity(vec_arr.len());
        for num in vec_arr {
            out.push(num.as_f64().unwrap_or(0.0) as f32);
        }
        Ok(out)
    }
}
