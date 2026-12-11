use crate::models::{GeminiModelInfo, ModelValidationResult};
use once_cell::sync::Lazy;
use regex::Regex;
use reqwest::Client;
use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::Mutex;

const MODELS_API_URL: &str = "https://generativelanguage.googleapis.com/v1beta/models";
const PRICING_DOC_URL: &str = "https://ai.google.dev/gemini-api/docs/pricing.md.txt";
const MODELS_DOC_URL: &str = "https://ai.google.dev/gemini-api/docs/models.md.txt";
const DOCS_CACHE_TTL: Duration = Duration::from_secs(6 * 60 * 60);

static SECTION_SPLIT_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"(?m)^##\s+").unwrap());
static MODEL_CODE_LINK_RE: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"\*\[`([a-z0-9\-\.]+)`\]\(/docs/models/").unwrap());
static BACKTICK_MODEL_ID_RE: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"`((?:gemini|gemma|lyria|genie)[a-z0-9\-\.]*)`").unwrap());
static INPUT_PRICE_FREE_RE: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"(?i)\*\s*Input price\s*\r?\n\s*\*\s*([^\r\n]+)").unwrap());
static INPUT_PRICE_PAID_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)\*\s*Input price\s*\r?\n\s*\*\s*[^\r\n]+\r?\n\s*\*\s*(\$[0-9]+(?:\.[0-9]+)?)")
        .unwrap()
});
static OUTPUT_PRICE_PAID_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(
        r"(?i)\*\s*Output price[^\r\n]*\r?\n\s*\*\s*[^\r\n]+\r?\n\s*\*\s*(\$[0-9]+(?:\.[0-9]+)?)",
    )
    .unwrap()
});
static GEN_NUM_RE: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"(?i)gemini-(\d+(?:\.\d+)?)").unwrap());

#[derive(Debug, Clone)]
pub struct ScrapedModelMetadata {
    pub is_free: Option<bool>,
    pub is_deprecated: bool,
    pub is_shut_down: bool,
    pub is_non_text_specialized: bool,
    pub pricing_summary: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ModelsApiResponse {
    #[serde(default)]
    models: Vec<RawModelEntry>,
    #[serde(rename = "nextPageToken")]
    next_page_token: Option<String>,
}

#[derive(Debug, Deserialize)]
struct RawModelEntry {
    #[serde(default)]
    name: String,
    #[serde(default, rename = "displayName")]
    display_name: String,
    #[serde(default)]
    description: String,
    #[serde(default, rename = "supportedGenerationMethods")]
    supported_generation_methods: Vec<String>,
    #[serde(rename = "inputTokenLimit")]
    input_token_limit: Option<i32>,
    #[serde(rename = "outputTokenLimit")]
    output_token_limit: Option<i32>,
    thinking: Option<bool>,
}

#[derive(Clone)]
pub struct ModelCatalogService {
    http: Client,
    docs_cache: Arc<Mutex<Option<(Instant, HashMap<String, ScrapedModelMetadata>)>>>,
}

impl ModelCatalogService {
    pub fn new() -> Self {
        let http = Client::builder()
            .timeout(Duration::from_secs(15))
            .build()
            .unwrap_or_else(|_| Client::new());
        Self {
            http,
            docs_cache: Arc::new(Mutex::new(None)),
        }
    }

    pub async fn validate_and_fetch_models(&self, api_key: &str) -> ModelValidationResult {
        let trimmed = api_key.trim();
        if trimmed.is_empty() {
            return ModelValidationResult {
                is_key_valid: false,
                validation_message: "API key is not configured.".to_string(),
                models: vec![],
            };
        }

        let docs_fut = self.get_scraped_docs_metadata();
        let rest_fut = self.fetch_rest_models(trimmed);
        let (doc_meta, rest_res) = tokio::join!(docs_fut, rest_fut);

        let api_models = match rest_res {
            Ok(list) => list,
            Err(err_msg) => {
                return ModelValidationResult {
                    is_key_valid: false,
                    validation_message: err_msg,
                    models: vec![],
                };
            }
        };

        let mut filtered = Vec::new();
        for raw in api_models {
            let meta = doc_meta.get(&raw.id.to_lowercase());
            if let Some(info) = classify_text_generation_model(&raw, meta) {
                filtered.push(info);
            }
        }

        if filtered.is_empty() {
            return ModelValidationResult {
                is_key_valid: true,
                validation_message:
                    "API key is valid, but no compatible text models were returned.".to_string(),
                models: vec![],
            };
        }

        let sorted = sort_models(filtered);
        let count = sorted.len();
        ModelValidationResult {
            is_key_valid: true,
            validation_message: format!("Connected ({count} text models)"),
            models: sorted,
        }
    }

    async fn fetch_rest_models(&self, api_key: &str) -> Result<Vec<RawApiModel>, String> {
        let mut results = Vec::new();
        let mut page_token: Option<String> = None;

        loop {
            let mut req = self.http.get(MODELS_API_URL).header("x-goog-api-key", api_key);
            if let Some(ref token) = page_token {
                req = req.query(&[("pageSize", "100"), ("pageToken", token.as_str())]);
            } else {
                req = req.query(&[("pageSize", "100")]);
            }

            let resp = req
                .send()
                .await
                .map_err(|e| format!("Connection error: {e}"))?;
            let status = resp.status();
            let body = resp
                .text()
                .await
                .map_err(|e| format!("Failed to read response: {e}"))?;

            if !status.is_success() {
                if status.as_u16() == 400
                    || status.as_u16() == 401
                    || status.as_u16() == 403
                    || body.to_uppercase().contains("API_KEY_INVALID")
                {
                    return Err("Invalid API key.".to_string());
                }
                return Err(format!(
                    "Validation failed ({} {}).",
                    status.as_u16(),
                    status.canonical_reason().unwrap_or("")
                ));
            }

            let parsed: ModelsApiResponse = serde_json::from_str(&body)
                .map_err(|e| format!("Invalid JSON from Gemini API: {e}"))?;

            for entry in parsed.models {
                let id = entry
                    .name
                    .strip_prefix("models/")
                    .unwrap_or(&entry.name)
                    .trim()
                    .to_string();
                if id.is_empty() {
                    continue;
                }
                let display_name = if entry.display_name.trim().is_empty() {
                    id.clone()
                } else {
                    entry.display_name.trim().to_string()
                };
                results.push(RawApiModel {
                    id,
                    display_name,
                    supported_methods: entry.supported_generation_methods,
                    input_token_limit: entry.input_token_limit,
                    output_token_limit: entry.output_token_limit,
                    thinking_supported: entry.thinking,
                    description: entry.description,
                });
            }

            match parsed.next_page_token {
                Some(tok) if !tok.trim().is_empty() => page_token = Some(tok),
                _ => break,
            }
        }

        Ok(results)
    }

    async fn get_scraped_docs_metadata(&self) -> HashMap<String, ScrapedModelMetadata> {
        {
            let guard = self.docs_cache.lock().await;
            if let Some((ts, ref cached)) = *guard {
                if ts.elapsed() < DOCS_CACHE_TTL {
                    return cached.clone();
                }
            }
        }

        let pricing_fut = async {
            tokio::time::timeout(
                Duration::from_secs(8),
                self.http.get(PRICING_DOC_URL).send(),
            )
            .await
            .ok()
            .and_then(|r| r.ok())
            .filter(|r| r.status().is_success())
            .map(|r| r.text())
        };
        let models_fut = async {
            tokio::time::timeout(
                Duration::from_secs(8),
                self.http.get(MODELS_DOC_URL).send(),
            )
            .await
            .ok()
            .and_then(|r| r.ok())
            .filter(|r| r.status().is_success())
            .map(|r| r.text())
        };

        let (p_opt, m_opt) = tokio::join!(pricing_fut, models_fut);
        let pricing_md = match p_opt {
            Some(f) => f.await.ok(),
            None => None,
        };
        let models_md = match m_opt {
            Some(f) => f.await.ok(),
            None => None,
        };

        let merged = merge_doc_metadata(pricing_md.as_deref(), models_md.as_deref());
        if !merged.is_empty() {
            let mut guard = self.docs_cache.lock().await;
            *guard = Some((Instant::now(), merged.clone()));
        }
        merged
    }
}

#[derive(Debug, Clone)]
pub struct RawApiModel {
    pub id: String,
    pub display_name: String,
    pub supported_methods: Vec<String>,
    pub input_token_limit: Option<i32>,
    pub output_token_limit: Option<i32>,
    pub thinking_supported: Option<bool>,
    pub description: String,
}

pub fn merge_doc_metadata(
    pricing_md: Option<&str>,
    models_md: Option<&str>,
) -> HashMap<String, ScrapedModelMetadata> {
    let mut result: HashMap<String, ScrapedModelMetadata> = HashMap::new();

    if let Some(p) = pricing_md {
        if !p.trim().is_empty() {
            for (id, meta) in parse_pricing_markdown(p) {
                result.insert(id.to_lowercase(), meta);
            }
        }
    }

    if let Some(m) = models_md {
        if !m.trim().is_empty() {
            for (id, m_meta) in parse_models_markdown(m) {
                let key = id.to_lowercase();
                if let Some(existing) = result.get_mut(&key) {
                    existing.is_deprecated = existing.is_deprecated || m_meta.is_shut_down;
                    existing.is_shut_down = existing.is_shut_down || m_meta.is_shut_down;
                    existing.is_non_text_specialized =
                        existing.is_non_text_specialized || m_meta.is_non_text_specialized;
                } else {
                    result.insert(key, m_meta);
                }
            }
        }
    }

    result
}

pub fn parse_pricing_markdown(markdown: &str) -> HashMap<String, ScrapedModelMetadata> {
    let mut map = HashMap::new();
    let sections: Vec<&str> = SECTION_SPLIT_RE.split(markdown).collect();

    for section in sections.iter().skip(1) {
        let heading = section.lines().next().unwrap_or("");

        let mut header_end = section.len();
        if let Some(idx) = section.find("{% hr") {
            header_end = header_end.min(idx);
        }
        if let Some(idx) = section.find("{% callout") {
            header_end = header_end.min(idx);
        }
        let header_slice = &section[..header_end];

        let mut seen = HashSet::new();
        let mut model_ids = Vec::new();
        for caps in MODEL_CODE_LINK_RE.captures_iter(header_slice) {
            let id = caps[1].trim().to_lowercase();
            if !id.is_empty() && seen.insert(id.clone()) {
                model_ids.push(id);
            }
        }
        if model_ids.is_empty() {
            continue;
        }

        let sec_lower = section.to_lowercase();
        let is_deprecated =
            sec_lower.contains("[deprecated]") || sec_lower.contains("is deprecated");
        let is_shut_down = sec_lower.contains("(shut down)");
        let is_non_text =
            is_non_text_title_or_id(heading) || model_ids.iter().any(|id| is_non_text_title_or_id(id));

        let is_free = determine_free_tier_from_pricing_section(section);
        let pricing_summary = extract_paid_price_summary(section, is_free);

        let meta = ScrapedModelMetadata {
            is_free,
            is_deprecated,
            is_shut_down,
            is_non_text_specialized: is_non_text,
            pricing_summary,
        };
        for id in model_ids {
            map.insert(id, meta.clone());
        }
    }

    map
}

pub fn parse_models_markdown(markdown: &str) -> HashMap<String, ScrapedModelMetadata> {
    let mut map: HashMap<String, ScrapedModelMetadata> = HashMap::new();
    let sections: Vec<&str> = SECTION_SPLIT_RE.split(markdown).collect();

    for section in sections.iter().skip(1) {
        let heading = section.lines().next().unwrap_or("").trim();
        let heading_lower = heading.to_lowercase();

        if heading_lower.starts_with("model version")
            || heading_lower.starts_with("model deprecation")
        {
            continue;
        }

        let in_previous = heading_lower.starts_with("previous models");
        let is_specialized = heading_lower.starts_with("specialized task models");

        for block in section.split("---") {
            let mut seen = HashSet::new();
            let mut ids = Vec::new();
            for caps in BACKTICK_MODEL_ID_RE.captures_iter(block) {
                let id = caps[1].trim().to_lowercase();
                if seen.insert(id.clone()) {
                    ids.push(id);
                }
            }
            if ids.is_empty() {
                continue;
            }

            let block_lower = block.to_lowercase();
            let block_shut_down = block_lower.contains("(shut down)");
            let block_has_dep = in_previous || block_lower.contains("is [deprecated]");

            for id in ids {
                let non_text = is_specialized
                    || is_non_text_title_or_id(&id)
                    || block_lower.contains("text-to-speech")
                    || block_lower.contains("speech-to-text")
                    || block_lower.contains("image generation")
                    || block_lower.contains("embedding")
                    || block_lower.contains("live api")
                    || (block_lower.contains("video") && block_lower.contains("omni"));

                let id_deprecated = in_previous
                    || (block_has_dep && heading_lower.contains(&id.replace('-', " ")));

                map.entry(id)
                    .and_modify(|existing| {
                        existing.is_deprecated = existing.is_deprecated || id_deprecated;
                        existing.is_shut_down = existing.is_shut_down || block_shut_down;
                        existing.is_non_text_specialized =
                            existing.is_non_text_specialized || non_text;
                    })
                    .or_insert(ScrapedModelMetadata {
                        is_free: None,
                        is_deprecated: id_deprecated,
                        is_shut_down: block_shut_down,
                        is_non_text_specialized: non_text,
                        pricing_summary: None,
                    });
            }
        }
    }

    map
}

fn determine_free_tier_from_pricing_section(section: &str) -> Option<bool> {
    let lower = section.to_lowercase();
    if lower.contains("is not available on the free tier")
        || lower.contains("does not support the free tier")
    {
        return Some(false);
    }

    if let Some(caps) = INPUT_PRICE_FREE_RE.captures(section) {
        let cell = caps[1].trim().to_lowercase();
        if cell.contains("free of charge") {
            return Some(true);
        }
        if cell.contains("not available") {
            return Some(false);
        }
    }

    if lower.contains("free of charge") {
        return Some(true);
    }

    None
}

fn extract_paid_price_summary(section: &str, is_free: Option<bool>) -> Option<String> {
    if let (Some(in_cap), Some(out_cap)) = (
        INPUT_PRICE_PAID_RE.captures(section),
        OUTPUT_PRICE_PAID_RE.captures(section),
    ) {
        let in_p = &in_cap[1];
        let out_p = &out_cap[1];
        return Some(if is_free == Some(true) {
            format!("Free Tier  •  Paid {in_p}/{out_p} per 1M")
        } else {
            format!("Paid Only  •  {in_p}/{out_p} per 1M")
        });
    }

    match is_free {
        Some(true) => Some("Free Tier Available".to_string()),
        Some(false) => Some("Paid Tier Only".to_string()),
        None => None,
    }
}

pub fn classify_text_generation_model(
    raw: &RawApiModel,
    doc_meta: Option<&ScrapedModelMetadata>,
) -> Option<GeminiModelInfo> {
    if doc_meta.map(|m| m.is_shut_down).unwrap_or(false) {
        return None;
    }

    if !raw.supported_methods.is_empty()
        && !raw
            .supported_methods
            .iter()
            .any(|m| m == "generateContent")
    {
        return None;
    }

    let id_lower = raw.id.to_lowercase();
    if !id_lower.starts_with("gemini-") {
        return None;
    }

    if doc_meta.map(|m| m.is_non_text_specialized).unwrap_or(false)
        || is_non_text_title_or_id(&raw.id)
        || is_non_text_title_or_id(&raw.display_name)
        || is_non_text_description(&raw.description)
    {
        return None;
    }

    if id_lower.contains("customtools") {
        return None;
    }

    let is_free = doc_meta
        .and_then(|m| m.is_free)
        .unwrap_or_else(|| fallback_is_free_tier(&raw.id, &raw.display_name));

    let is_deprecated = doc_meta
        .map(|m| m.is_deprecated)
        .unwrap_or_else(|| is_likely_deprecated(&raw.id, &raw.description));

    let supports_thinking = raw
        .thinking_supported
        .unwrap_or_else(|| supports_thinking_heuristic(&raw.id));

    let summary = doc_meta
        .and_then(|m| m.pricing_summary.clone())
        .or_else(|| {
            Some(
                if is_free {
                    "Free Tier Available"
                } else {
                    "Paid Tier Only"
                }
                .to_string(),
            )
        });

    Some(GeminiModelInfo {
        id: raw.id.clone(),
        display_name: raw.display_name.clone(),
        is_free,
        output_token_limit: raw.output_token_limit,
        input_token_limit: raw.input_token_limit,
        supports_thinking,
        is_deprecated,
        pricing_summary: summary,
    })
}

fn is_non_text_title_or_id(text: &str) -> bool {
    let lower = text.to_lowercase();
    const PATTERNS: &[&str] = &[
        "tts",
        "speech",
        "transcribe",
        "native-audio",
        "native audio",
        "-audio",
        "-live",
        " live",
        "image",
        "imagen",
        "banana",
        "nano",
        "omni",
        "genie",
        "veo",
        "lyria",
        "embedding",
        "robotics",
        "computer-use",
        "computer use",
        "deep-research",
        "deep research",
        "decision",
        "aqa",
        "bisect",
    ];
    PATTERNS.iter().any(|p| lower.contains(p))
}

fn is_non_text_description(description: &str) -> bool {
    let lower = description.to_lowercase();
    [
        "text-to-speech",
        "speech-to-text",
        "image generation",
        "video generation",
        "generate music",
        "embedding",
    ]
    .iter()
    .any(|p| lower.contains(p))
}

pub fn fallback_is_free_tier(model_id: &str, display_name: &str) -> bool {
    let combined = format!("{model_id} {display_name}").to_lowercase();

    if combined.contains("gemini-4") || combined.contains("gemini 4") {
        return combined.contains("hydrogen");
    }

    if combined.contains("pro")
        || combined.contains("ultra")
        || combined.contains("max")
        || combined.contains("carbon")
        || combined.contains("argon")
        || combined.contains("neon")
    {
        return false;
    }

    combined.contains("flash") || combined.contains("lite") || combined.contains("hydrogen")
}

fn is_likely_deprecated(model_id: &str, description: &str) -> bool {
    let lower = model_id.to_lowercase();
    lower.contains("gemini-1.0")
        || lower.contains("gemini-1.5")
        || lower.contains("gemini-2.0")
        || lower.contains("gemini-2.5")
        || description.to_lowercase().contains("deprecated")
}

pub fn supports_thinking_heuristic(model_id: &str) -> bool {
    let lower = model_id.to_lowercase();
    if lower.contains("1.0") || lower.contains("1.5") {
        return false;
    }
    lower.contains("gemini-4")
        || lower.contains("gemini-3")
        || lower.contains("gemini-2.5")
        || lower.contains("thinking")
}

pub fn sort_models(mut models: Vec<GeminiModelInfo>) -> Vec<GeminiModelInfo> {
    models.sort_by(|a, b| {
        (a.is_deprecated as u8)
            .cmp(&(b.is_deprecated as u8))
            .then_with(|| (!a.is_free as u8).cmp(&(!b.is_free as u8)))
            .then_with(|| {
                parse_generation_rank(&b.id)
                    .partial_cmp(&parse_generation_rank(&a.id))
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .then_with(|| get_variant_order(&a.id).cmp(&get_variant_order(&b.id)))
            .then_with(|| a.display_name.to_lowercase().cmp(&b.display_name.to_lowercase()))
    });
    models
}

fn parse_generation_rank(id: &str) -> f64 {
    GEN_NUM_RE
        .captures(id)
        .and_then(|c| c[1].parse::<f64>().ok())
        .unwrap_or(0.0)
}

fn get_variant_order(id: &str) -> u8 {
    let lower = id.to_lowercase();
    if lower.contains("latest") {
        4
    } else if lower.contains("preview") || lower.contains("exp") {
        3
    } else if lower.contains("lite") {
        2
    } else if lower.contains("hydrogen") || lower.contains("flash") || lower.contains("carbon") {
        0
    } else if lower.contains("neon") {
        1
    } else if lower.contains("argon") {
        2
    } else {
        1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_PRICING: &str = r#"
## Gemini 4 Carbon  {% id="gemini-4-carbon" %}
*[`gemini-4-carbon`](/docs/models/gemini-4-carbon)*
{% hr /%}
Gemini 4 Carbon is not available on the Free tier.
* Input price
* Not available
* $2.00
* Output price (including thinking tokens)
* Not available
* $10.00

## Gemini 4 Hydrogen  {% id="gemini-4-hydrogen" %}
*[`gemini-4-hydrogen`](/docs/models/gemini-4-hydrogen)*
{% hr /%}
* Input price
* Free of charge
* $1.50
* Output price (including thinking tokens)
* Free of charge
* $7.50

## Gemini 3.8 Flash  {% id="gemini-3.8-flash" %}
*[`gemini-3.8-flash`](/docs/models/gemini-3.8-flash)*
{% hr /%}
* Input price
* Free of charge
* $0.75
* Output price (including thinking tokens)
* Free of charge
* $3.75

## Gemini 2.5 Pro  {% id="gemini-2.5-pro" %}
*[`gemini-2.5-pro`](/docs/models/gemini-2.5-pro)*
{% hr /%}
{% callout type="caution" %}
Gemini 2.5 Pro (`gemini-2.5-pro`) is [deprecated](/docs/deprecations). Routes to [`gemini-3.8-flash`](/docs/models/gemini-3.8-flash).
{% /callout %}
* Input price
* Free of charge
* $1.25
"#;

    const SAMPLE_MODELS: &str = r#"
## All Gemini 4 models  {% id="all-gemini-4-models" %}
* `gemini-4-carbon`
---
* `gemini-4-hydrogen`

## Gemini 2.5 Pro  {% id="gemini-25-pro" %}
`gemini-2.5-pro` is [deprecated](/docs/deprecations) and will route to `gemini-3.8-flash`.

## Previous models  {% id="previous-models" %}
* [Gemini 2.0 Flash](/docs/models/gemini-2.0-flash) (Shut down)
* `gemini-2.0-flash`

## Model version name patterns  {% id="model-versions" %}
For example `gemini-3.6-flash` and `gemini-flash-latest` may be deprecated in future docs.
"#;

    #[test]
    fn parse_pricing_does_not_leak_deprecation_into_redirect_target() {
        let meta = merge_doc_metadata(Some(SAMPLE_PRICING), Some(SAMPLE_MODELS));

        let h = meta.get("gemini-4-hydrogen").unwrap();
        assert_eq!(h.is_free, Some(true));
        assert!(!h.is_deprecated);

        let c = meta.get("gemini-4-carbon").unwrap();
        assert_eq!(c.is_free, Some(false));

        let f38 = meta.get("gemini-3.8-flash").unwrap();
        assert_eq!(f38.is_free, Some(true));
        assert!(!f38.is_deprecated);

        let p25 = meta.get("gemini-2.5-pro").unwrap();
        assert!(p25.is_deprecated);

        let f20 = meta.get("gemini-2.0-flash").unwrap();
        assert!(f20.is_shut_down);
    }

    #[test]
    fn fallback_tier_classification_matches_expected() {
        assert!(fallback_is_free_tier("gemini-4-hydrogen", "Gemini 4 Hydrogen"));
        assert!(!fallback_is_free_tier("gemini-4-carbon", "Gemini 4 Carbon"));
        assert!(!fallback_is_free_tier("gemini-4-argon", "Gemini 4 Argon"));
        assert!(!fallback_is_free_tier("gemini-4-neon", "Gemini 4 Neon"));
        assert!(fallback_is_free_tier("gemini-3.8-flash", "Gemini 3.8 Flash"));
        assert!(!fallback_is_free_tier("gemini-3.1-pro-preview", "Gemini 3.1 Pro Preview"));
    }
}
