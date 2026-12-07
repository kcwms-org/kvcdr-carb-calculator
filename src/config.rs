use anyhow::{Context, Result};
use serde_json::{Map, Value};
use std::env;

/// Keys the app owns in the request body; they cannot be set from the params file.
const RESERVED_PARAMS: &[&str] = &["model", "system", "messages", "stream"];

/// Extra Claude Messages API parameters (e.g. `temperature`, `max_tokens`) merged into
/// each request body, loaded from a JSON file.
#[derive(Clone, Debug, Default)]
pub struct AiParams {
    pub extraction: Map<String, Value>,
    pub reasoning: Map<String, Value>,
}

impl AiParams {
    /// Parses `{"extraction": {...}, "reasoning": {...}}`. Both sections are optional;
    /// unknown top-level sections and reserved body keys are rejected.
    pub fn parse(json: &str) -> Result<Self> {
        let root: Value = serde_json::from_str(json).context("AI params file is not valid JSON")?;
        let Value::Object(root) = root else {
            anyhow::bail!("AI params file must be a JSON object");
        };
        let mut params = Self::default();
        for (section, value) in root {
            let Value::Object(map) = value else {
                anyhow::bail!("AI params section \"{section}\" must be a JSON object");
            };
            if let Some(key) = map.keys().find(|k| RESERVED_PARAMS.contains(&k.as_str())) {
                anyhow::bail!("AI params section \"{section}\" may not set reserved key \"{key}\"");
            }
            match section.as_str() {
                "extraction" => params.extraction = map,
                "reasoning" => params.reasoning = map,
                _ => anyhow::bail!(
                    "unknown AI params section \"{section}\" (expected \"extraction\" or \"reasoning\")"
                ),
            }
        }
        Ok(params)
    }

    /// Loads from `AI_PARAMS_FILE` (must exist if set), else `config/ai-params.json`
    /// (optional; missing means no extra parameters).
    pub fn from_env() -> Result<Self> {
        match env::var("AI_PARAMS_FILE") {
            Ok(path) => {
                let text = std::fs::read_to_string(&path)
                    .with_context(|| format!("Failed to read AI_PARAMS_FILE {path}"))?;
                Self::parse(&text).with_context(|| format!("Invalid AI params file {path}"))
            }
            Err(_) => match std::fs::read_to_string("config/ai-params.json") {
                Ok(text) => Self::parse(&text).context("Invalid config/ai-params.json"),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
                Err(e) => Err(e).context("Failed to read config/ai-params.json"),
            },
        }
    }
}

#[derive(Clone, Debug)]
pub struct Config {
    pub anthropic_api_key: String,
    pub default_engine: String,
    pub ai_extraction_model: String,
    pub ai_reasoning_model: String,
    pub extraction_prompt: String,
    pub reasoning_prompt: String,
    pub cache_ttl_secs: u64,
    pub server_port: u16,
    pub redis_url: Option<String>,
    pub ai_connect_timeout_secs: u64,
    pub ai_request_timeout_secs: u64,
    pub ai_params: AiParams,
}

impl Config {
    pub fn from_env() -> Result<Self> {
        dotenvy::dotenv().ok();

        let default_engine = env::var("DEFAULT_ENGINE").unwrap_or_else(|_| "claude".to_string());

        Ok(Self {
            anthropic_api_key: env::var("ANTHROPIC_API_KEY")
                .context("ANTHROPIC_API_KEY must be set")?,
            ai_extraction_model: env::var("AI_EXTRACTION_MODEL")
                .unwrap_or_else(|_| "claude-haiku-4-5-20251001".to_string()),
            ai_reasoning_model: env::var("AI_REASONING_MODEL")
                .unwrap_or_else(|_| "claude-sonnet-4-6".to_string()),
            extraction_prompt: std::fs::read_to_string("prompts/extraction.txt")
                .context("Failed to read prompts/extraction.txt")?,
            reasoning_prompt: std::fs::read_to_string("prompts/reasoning.txt")
                .context("Failed to read prompts/reasoning.txt")?,
            default_engine,
            cache_ttl_secs: env::var("CACHE_TTL_SECS")
                .unwrap_or_else(|_| "86400".to_string())
                .parse()
                .context("CACHE_TTL_SECS must be a valid integer")?,
            server_port: env::var("SERVER_PORT")
                .unwrap_or_else(|_| "3000".to_string())
                .parse()
                .context("SERVER_PORT must be a valid port number")?,
            redis_url: env::var("REDIS_URL").ok(),
            ai_connect_timeout_secs: env::var("AI_CONNECT_TIMEOUT_SECS")
                .unwrap_or_else(|_| "10".to_string())
                .parse()
                .context("AI_CONNECT_TIMEOUT_SECS must be a valid integer")?,
            ai_request_timeout_secs: env::var("AI_REQUEST_TIMEOUT_SECS")
                .unwrap_or_else(|_| "45".to_string())
                .parse()
                .context("AI_REQUEST_TIMEOUT_SECS must be a valid integer")?,
            ai_params: AiParams::from_env()?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_sections() {
        let p = AiParams::parse(r#"{"extraction":{"temperature":0},"reasoning":{"max_tokens":2048}}"#).unwrap();
        assert_eq!(p.extraction["temperature"], 0);
        assert_eq!(p.reasoning["max_tokens"], 2048);
    }

    #[test]
    fn sections_are_optional() {
        let p = AiParams::parse("{}").unwrap();
        assert!(p.extraction.is_empty() && p.reasoning.is_empty());
    }

    #[test]
    fn rejects_reserved_unknown_and_malformed() {
        assert!(AiParams::parse(r#"{"extraction":{"model":"x"}}"#).is_err());
        assert!(AiParams::parse(r#"{"other":{}}"#).is_err());
        assert!(AiParams::parse(r#"{"extraction":5}"#).is_err());
        assert!(AiParams::parse("[]").is_err());
        assert!(AiParams::parse("nope").is_err());
    }
}
