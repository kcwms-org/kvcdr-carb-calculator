use anyhow::{Context, Result};
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::env;

/// Keys the app owns in an engine's request body; they cannot be set from the params file.
/// Engines not listed here have no reserved keys until they are added.
fn reserved_params(engine: &str) -> &'static [&'static str] {
    match engine {
        "claude" => &["model", "system", "messages", "stream"],
        _ => &[],
    }
}

/// Extra request parameters (e.g. `temperature`, `max_tokens`) per engine and phase,
/// merged into each request body, loaded from a JSON file.
#[derive(Clone, Debug, Default)]
pub struct AiParams {
    engines: HashMap<String, EnginePhases>,
}

#[derive(Clone, Debug, Default)]
struct EnginePhases {
    extraction: Map<String, Value>,
    reasoning: Map<String, Value>,
}

impl AiParams {
    /// Parses `{"<engine>": {"extraction": {...}, "reasoning": {...}}}`. Phases are
    /// optional; unknown phases and reserved body keys are rejected.
    pub fn parse(json: &str) -> Result<Self> {
        let root: Value = serde_json::from_str(json).context("AI params file is not valid JSON")?;
        let Value::Object(root) = root else {
            anyhow::bail!("AI params file must be a JSON object");
        };
        let mut params = Self::default();
        for (engine, phases) in root {
            let Value::Object(phases) = phases else {
                anyhow::bail!("AI params for engine \"{engine}\" must be a JSON object");
            };
            let mut entry = EnginePhases::default();
            for (phase, value) in phases {
                let Value::Object(map) = value else {
                    anyhow::bail!("AI params \"{engine}.{phase}\" must be a JSON object");
                };
                if let Some(key) = map.keys().find(|k| reserved_params(&engine).contains(&k.as_str())) {
                    anyhow::bail!("AI params \"{engine}.{phase}\" may not set reserved key \"{key}\"");
                }
                match phase.as_str() {
                    "extraction" => entry.extraction = map,
                    "reasoning" => entry.reasoning = map,
                    _ => anyhow::bail!(
                        "unknown phase \"{phase}\" for engine \"{engine}\" (expected \"extraction\" or \"reasoning\")"
                    ),
                }
            }
            params.engines.insert(engine, entry);
        }
        Ok(params)
    }

    pub fn extraction(&self, engine: &str) -> Map<String, Value> {
        self.engines.get(engine).map(|e| e.extraction.clone()).unwrap_or_default()
    }

    pub fn reasoning(&self, engine: &str) -> Map<String, Value> {
        self.engines.get(engine).map(|e| e.reasoning.clone()).unwrap_or_default()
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
    fn parses_engines_and_phases() {
        let p = AiParams::parse(
            r#"{"claude":{"extraction":{"temperature":0},"reasoning":{"max_tokens":2048}},"openai":{"reasoning":{"max_completion_tokens":9}}}"#,
        )
        .unwrap();
        assert_eq!(p.extraction("claude")["temperature"], 0);
        assert_eq!(p.reasoning("claude")["max_tokens"], 2048);
        assert_eq!(p.reasoning("openai")["max_completion_tokens"], 9);
        assert!(p.extraction("openai").is_empty());
    }

    #[test]
    fn missing_engine_or_phase_is_empty() {
        let p = AiParams::parse("{}").unwrap();
        assert!(p.extraction("claude").is_empty() && p.reasoning("claude").is_empty());
        let p = AiParams::parse(r#"{"claude":{}}"#).unwrap();
        assert!(p.extraction("claude").is_empty());
    }

    #[test]
    fn rejects_reserved_unknown_and_malformed() {
        assert!(AiParams::parse(r#"{"claude":{"extraction":{"model":"x"}}}"#).is_err());
        assert!(AiParams::parse(r#"{"claude":{"other":{}}}"#).is_err());
        assert!(AiParams::parse(r#"{"claude":{"extraction":5}}"#).is_err());
        assert!(AiParams::parse(r#"{"claude":5}"#).is_err());
        assert!(AiParams::parse("[]").is_err());
        assert!(AiParams::parse("nope").is_err());
    }
}
