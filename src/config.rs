use anyhow::{Context, Result};
use serde::Deserialize;
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::env;

/// Keys the app owns in an engine's request body; they cannot be set via `params`.
/// Engines not listed here have no reserved keys until they are added.
fn reserved_params(engine: &str) -> &'static [&'static str] {
    match engine {
        "claude" => &["model", "system", "messages", "stream"],
        _ => &[],
    }
}

const SETTINGS_PATH: &str = "config/ai-params.json";

fn default_engine() -> String {
    "claude".to_string()
}
fn default_cache_ttl_secs() -> u64 {
    86400
}
fn default_server_port() -> u16 {
    3000
}
fn default_connect_timeout_secs() -> u64 {
    10
}
fn default_request_timeout_secs() -> u64 {
    45
}

/// One phase (extraction or reasoning) of an engine: which model to call and any extra
/// request parameters (e.g. `temperature`, `max_tokens`) merged into the request body.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PhaseSettings {
    pub model: String,
    #[serde(default)]
    pub params: Map<String, Value>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EngineSettings {
    pub extraction: PhaseSettings,
    pub reasoning: PhaseSettings,
}

/// All non-secret settings, loaded from `config/ai-params.json`. Secrets
/// (`ANTHROPIC_API_KEY`, `REDIS_URL`) stay in environment variables.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    #[serde(default = "default_engine")]
    pub default_engine: String,
    #[serde(default = "default_cache_ttl_secs")]
    pub cache_ttl_secs: u64,
    #[serde(default = "default_server_port")]
    pub server_port: u16,
    #[serde(default = "default_connect_timeout_secs")]
    pub ai_connect_timeout_secs: u64,
    #[serde(default = "default_request_timeout_secs")]
    pub ai_request_timeout_secs: u64,
    pub engines: HashMap<String, EngineSettings>,
}

impl Settings {
    pub fn parse(json: &str) -> Result<Self> {
        let settings: Settings = serde_json::from_str(json).context("invalid settings JSON")?;
        for (engine, e) in &settings.engines {
            for (phase, p) in [("extraction", &e.extraction), ("reasoning", &e.reasoning)] {
                if let Some(key) = p.params.keys().find(|k| reserved_params(engine).contains(&k.as_str())) {
                    anyhow::bail!("\"{engine}.{phase}.params\" may not set reserved key \"{key}\"");
                }
            }
        }
        if !settings.engines.contains_key(&settings.default_engine) {
            anyhow::bail!("default_engine \"{}\" has no entry under \"engines\"", settings.default_engine);
        }
        Ok(settings)
    }

    fn load() -> Result<Self> {
        let text = std::fs::read_to_string(SETTINGS_PATH)
            .with_context(|| format!("Failed to read {SETTINGS_PATH}"))?;
        Self::parse(&text).with_context(|| format!("Invalid {SETTINGS_PATH}"))
    }
}

#[derive(Clone, Debug)]
pub struct Config {
    // Secrets (environment)
    pub anthropic_api_key: String,
    pub redis_url: Option<String>,
    // Prompts
    pub extraction_prompt: String,
    pub reasoning_prompt: String,
    // Settings (config/ai-params.json)
    pub default_engine: String,
    pub cache_ttl_secs: u64,
    pub server_port: u16,
    pub ai_connect_timeout_secs: u64,
    pub ai_request_timeout_secs: u64,
    pub engines: HashMap<String, EngineSettings>,
}

impl Config {
    pub fn load() -> Result<Self> {
        dotenvy::dotenv().ok();
        let settings = Settings::load()?;

        Ok(Self {
            anthropic_api_key: env::var("ANTHROPIC_API_KEY")
                .context("ANTHROPIC_API_KEY must be set")?,
            redis_url: env::var("REDIS_URL").ok(),
            extraction_prompt: std::fs::read_to_string("prompts/extraction.txt")
                .context("Failed to read prompts/extraction.txt")?,
            reasoning_prompt: std::fs::read_to_string("prompts/reasoning.txt")
                .context("Failed to read prompts/reasoning.txt")?,
            default_engine: settings.default_engine,
            cache_ttl_secs: settings.cache_ttl_secs,
            server_port: settings.server_port,
            ai_connect_timeout_secs: settings.ai_connect_timeout_secs,
            ai_request_timeout_secs: settings.ai_request_timeout_secs,
            engines: settings.engines,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FULL: &str = r#"{
        "default_engine": "claude", "server_port": 8080, "cache_ttl_secs": 60,
        "ai_connect_timeout_secs": 5, "ai_request_timeout_secs": 30,
        "engines": {"claude": {
            "extraction": {"model": "haiku", "params": {"temperature": 0}},
            "reasoning": {"model": "sonnet"}}}}"#;

    const MIN: &str = r#"{"engines": {"claude": {
        "extraction": {"model": "a"}, "reasoning": {"model": "b"}}}}"#;

    #[test]
    fn parses_full_settings() {
        let s = Settings::parse(FULL).unwrap();
        assert_eq!((s.server_port, s.cache_ttl_secs), (8080, 60));
        assert_eq!((s.ai_connect_timeout_secs, s.ai_request_timeout_secs), (5, 30));
        let c = &s.engines["claude"];
        assert_eq!(c.extraction.model, "haiku");
        assert_eq!(c.extraction.params["temperature"], 0);
        assert!(c.reasoning.params.is_empty());
    }

    #[test]
    fn scalars_default() {
        let s = Settings::parse(MIN).unwrap();
        assert_eq!(s.default_engine, "claude");
        assert_eq!((s.server_port, s.cache_ttl_secs), (3000, 86400));
        assert_eq!((s.ai_connect_timeout_secs, s.ai_request_timeout_secs), (10, 45));
    }

    #[test]
    fn rejects_bad_settings() {
        // reserved param key
        assert!(Settings::parse(r#"{"engines":{"claude":{"extraction":{"model":"a","params":{"model":"x"}},"reasoning":{"model":"b"}}}}"#).is_err());
        // unknown field (typo)
        assert!(Settings::parse(r#"{"server_prot":1,"engines":{}}"#).is_err());
        // missing model
        assert!(Settings::parse(r#"{"engines":{"claude":{"extraction":{},"reasoning":{"model":"b"}}}}"#).is_err());
        // default engine not configured
        assert!(Settings::parse(r#"{"default_engine":"openai","engines":{"claude":{"extraction":{"model":"a"},"reasoning":{"model":"b"}}}}"#).is_err());
        assert!(Settings::parse("nope").is_err());
    }
}
