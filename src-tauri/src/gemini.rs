use crate::models::{ChatMessage, TokenUsage};
use anyhow::{anyhow, Result};
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use futures_util::StreamExt;
use reqwest::Client;
use serde_json::{json, Value};
use std::fs;
use std::path::Path;
use std::time::Duration;
use tokio_util::sync::CancellationToken;

const BASE_API_URL: &str = "https://generativelanguage.googleapis.com/v1beta/models";

#[derive(Clone)]
pub struct GeminiClient {
    http: Client,
}

#[derive(Debug, Clone)]
pub struct ModelCallConfig {
    pub api_key: String,
    pub model_id: String,
    pub thinking_enabled: bool,
    pub output_token_limit: Option<i32>,
    pub supports_thinking: Option<bool>,
}

impl GeminiClient {
    pub fn new() -> Self {
        let http = Client::builder()
            .connect_timeout(Duration::from_secs(30))
            .timeout(Duration::from_secs(15 * 60))
            .build()
            .unwrap_or_else(|_| Client::new());
        Self { http }
    }

    pub async fn generate_stream<F>(
        &self,
        cfg: &ModelCallConfig,
        system_prompt: &str,
        user_content: &str,
        image_paths: &[String],
        mut on_chunk: F,
        ct: &CancellationToken,
    ) -> Result<(String, TokenUsage)>
    where
        F: FnMut(String),
    {
        if cfg.api_key.trim().is_empty() || cfg.model_id.trim().is_empty() {
            return Err(anyhow!(
                "Model not configured. Please enter a valid API key and select a model in Settings."
            ));
        }

        let mut parts = vec![json!({ "text": user_content })];
        for path in image_paths {
            if ct.is_cancelled() {
                return Err(anyhow!("Generation was cancelled."));
            }
            let p = Path::new(path);
            if p.exists() {
                if let Ok(bytes) = fs::read(p) {
                    let mime = match p
                        .extension()
                        .and_then(|e| e.to_str())
                        .map(|e| e.to_lowercase())
                        .as_deref()
                    {
                        Some("jpg") | Some("jpeg") => "image/jpeg",
                        Some("webp") => "image/webp",
                        _ => "image/png",
                    };
                    parts.push(json!({
                        "inlineData": {
                            "mimeType": mime,
                            "data": B64.encode(bytes)
                        }
                    }));
                }
            }
        }

        let payload = build_request_body(
            cfg,
            system_prompt,
            vec![json!({
                "role": "user",
                "parts": parts
            })],
        );

        self.execute_stream_with_retry(cfg, &payload, true, &mut on_chunk, ct)
            .await
    }

    pub async fn send_chat_stream<F>(
        &self,
        cfg: &ModelCallConfig,
        system_prompt: &str,
        lecture_markdown: &str,
        previous_messages: &[ChatMessage],
        user_message: &str,
        mut on_chunk: F,
        ct: &CancellationToken,
    ) -> Result<(String, TokenUsage)>
    where
        F: FnMut(String),
    {
        if cfg.api_key.trim().is_empty() || cfg.model_id.trim().is_empty() {
            return Err(anyhow!(
                "Model not configured. Please enter a valid API key and select a model in Settings."
            ));
        }

        let mut contents = vec![
            json!({
                "role": "user",
                "parts": [{ "text": format!("Here are the lecture notes to reference:\n\n{lecture_markdown}") }]
            }),
            json!({
                "role": "model",
                "parts": [{ "text": "I've reviewed the lecture notes. I'm ready to answer any follow-up questions you have about this material. What would you like to know?" }]
            }),
        ];

        for msg in previous_messages {
            if !msg.is_user && msg.content.to_lowercase().starts_with("i've reviewed") {
                continue;
            }
            if msg.content.trim().is_empty() {
                continue;
            }
            contents.push(json!({
                "role": if msg.is_user { "user" } else { "model" },
                "parts": [{ "text": msg.content }]
            }));
        }

        contents.push(json!({
            "role": "user",
            "parts": [{ "text": user_message }]
        }));

        let payload = build_request_body(cfg, system_prompt, contents);
        self.execute_stream_with_retry(cfg, &payload, false, &mut on_chunk, ct)
            .await
    }

    async fn execute_stream_with_retry<F>(
        &self,
        cfg: &ModelCallConfig,
        payload: &Value,
        allow_partial_on_error: bool,
        on_chunk: &mut F,
        ct: &CancellationToken,
    ) -> Result<(String, TokenUsage)>
    where
        F: FnMut(String),
    {
        const MAX_RETRIES: u32 = 3;
        let mut attempt: u32 = 0;

        loop {
            attempt += 1;
            match self
                .stream_once(cfg, payload, allow_partial_on_error, on_chunk, ct)
                .await
            {
                Ok(res) => return Ok(res),
                Err(err) => {
                    if ct.is_cancelled() {
                        return Err(anyhow!("Generation was cancelled."));
                    }
                    let msg = err.to_string();
                    if attempt <= MAX_RETRIES && is_transient_error(&msg) {
                        let backoff_secs = 2u64.pow(attempt);
                        tokio::select! {
                            _ = ct.cancelled() => return Err(anyhow!("Generation was cancelled.")),
                            _ = tokio::time::sleep(Duration::from_secs(backoff_secs)) => {}
                        }
                        continue;
                    }
                    return Err(err);
                }
            }
        }
    }

    async fn stream_once<F>(
        &self,
        cfg: &ModelCallConfig,
        payload: &Value,
        allow_partial_on_error: bool,
        on_chunk: &mut F,
        ct: &CancellationToken,
    ) -> Result<(String, TokenUsage)>
    where
        F: FnMut(String),
    {
        let url = format!(
            "{BASE_API_URL}/{}:streamGenerateContent?alt=sse",
            cfg.model_id.trim()
        );

        let resp = tokio::select! {
            _ = ct.cancelled() => return Err(anyhow!("Generation was cancelled.")),
            res = self.http
                .post(&url)
                .header("x-goog-api-key", cfg.api_key.trim())
                .header("content-type", "application/json")
                .json(payload)
                .send() => res.map_err(|e| anyhow!("Network error contacting Gemini: {e}"))?,
        };

        let status = resp.status();
        if !status.is_success() {
            let body = resp.text().await.unwrap_or_default();
            return Err(anyhow!(
                "Gemini API error ({} {}): {}",
                status.as_u16(),
                status.canonical_reason().unwrap_or(""),
                extract_api_error_message(&body)
            ));
        }

        let mut stream = resp.bytes_stream();
        let mut sse_buffer = String::new();
        let mut full_text = String::new();
        let mut usage = TokenUsage::default();

        loop {
            let next_item = tokio::select! {
                _ = ct.cancelled() => return Err(anyhow!("Generation was cancelled.")),
                item = stream.next() => item,
            };

            let Some(chunk_res) = next_item else {
                break;
            };

            match chunk_res {
                Ok(bytes) => {
                    sse_buffer.push_str(&String::from_utf8_lossy(&bytes));
                    while let Some(pos) = sse_buffer.find('\n') {
                        let line = sse_buffer[..pos].trim_end_matches('\r').to_string();
                        sse_buffer.drain(..=pos);

                        if let Some(data) = line.strip_prefix("data:") {
                            let data = data.trim();
                            if data.is_empty() || data == "[DONE]" {
                                continue;
                            }
                            if let Ok(json_val) = serde_json::from_str::<Value>(data) {
                                process_sse_chunk(&json_val, &mut full_text, &mut usage, on_chunk);
                            }
                        }
                    }
                }
                Err(err) => {
                    if ct.is_cancelled() {
                        return Err(anyhow!("Generation was cancelled."));
                    }
                    if allow_partial_on_error && !full_text.is_empty() {
                        return Ok((full_text, usage));
                    }
                    return Err(anyhow!("Gemini stream interrupted: {err}"));
                }
            }
        }

        // Flush any trailing line in sse_buffer
        if let Some(data) = sse_buffer.trim().strip_prefix("data:") {
            let data = data.trim();
            if !data.is_empty() && data != "[DONE]" {
                if let Ok(json_val) = serde_json::from_str::<Value>(data) {
                    process_sse_chunk(&json_val, &mut full_text, &mut usage, on_chunk);
                }
            }
        }

        Ok((full_text, usage))
    }
}

fn process_sse_chunk<F>(
    val: &Value,
    full_text: &mut String,
    usage: &mut TokenUsage,
    on_chunk: &mut F,
) where
    F: FnMut(String),
{
    if let Some(um) = val.get("usageMetadata") {
        if let Some(p) = um.get("promptTokenCount").and_then(|v| v.as_i64()) {
            if p > 0 {
                usage.input_tokens = p;
            }
        }
        let cand = um
            .get("candidatesTokenCount")
            .and_then(|v| v.as_i64())
            .unwrap_or(0);
        let thoughts = um
            .get("thoughtsTokenCount")
            .and_then(|v| v.as_i64())
            .unwrap_or(0);
        if cand + thoughts > 0 {
            usage.output_tokens = cand + thoughts;
        }
    }

    if let Some(candidates) = val.get("candidates").and_then(|c| c.as_array()) {
        for cand in candidates {
            if let Some(parts) = cand
                .get("content")
                .and_then(|c| c.get("parts"))
                .and_then(|p| p.as_array())
            {
                for part in parts {
                    // Exclude internal reasoning thoughts from final note markdown
                    if part.get("thought").and_then(|t| t.as_bool()) == Some(true) {
                        continue;
                    }
                    if let Some(text) = part.get("text").and_then(|t| t.as_str()) {
                        if !text.is_empty() {
                            full_text.push_str(text);
                            on_chunk(text.to_string());
                        }
                    }
                }
            }
        }
    }
}

fn build_request_body(cfg: &ModelCallConfig, system_prompt: &str, contents: Vec<Value>) -> Value {
    let lower_id = cfg.model_id.to_lowercase();
    let max_tokens = match cfg.output_token_limit {
        Some(limit) if limit > 65536 => 65536,
        Some(limit) if limit > 0 => limit,
        _ => {
            if lower_id.contains("1.5") || lower_id.contains("1.0") {
                8192
            } else {
                65536
            }
        }
    };

    let mut gen_config = json!({
        "maxOutputTokens": max_tokens,
        "temperature": 0.7
    });

    let thinking_capable = cfg.supports_thinking.unwrap_or_else(|| {
        lower_id.contains("gemini-4")
            || lower_id.contains("gemini-3")
            || lower_id.contains("gemini-2.5")
            || lower_id.contains("gemini-2.0")
            || lower_id.contains("thinking")
    });

    if cfg.thinking_enabled && thinking_capable {
        gen_config["thinkingConfig"] = json!({
            "thinkingBudget": -1
        });
    }

    let mut body = json!({
        "contents": contents,
        "generationConfig": gen_config
    });

    if !system_prompt.trim().is_empty() {
        body["systemInstruction"] = json!({
            "parts": [{ "text": system_prompt }]
        });
    }

    body
}

fn is_transient_error(msg: &str) -> bool {
    let lower = msg.to_lowercase();
    msg.contains("429")
        || msg.contains("503")
        || msg.contains("500")
        || lower.contains("quota")
        || lower.contains("high demand")
        || lower.contains("timeout")
        || lower.contains("timed out")
        || lower.contains("connection")
        || lower.contains("network error")
        || lower.contains("reset by peer")
}

fn extract_api_error_message(body: &str) -> String {
    if let Ok(val) = serde_json::from_str::<Value>(body) {
        if let Some(msg) = val
            .get("error")
            .and_then(|e| e.get("message"))
            .and_then(|m| m.as_str())
        {
            return msg.to_string();
        }
    }
    let trimmed = body.trim();
    if trimmed.len() > 300 {
        format!("{}...", &trimmed[..300])
    } else {
        trimmed.to_string()
    }
}
