use async_trait::async_trait;

use crate::{config::{Config, EngineSettings}, error::AppError, models::{ExtractionResult, FoodItem}};

pub mod claude;

#[derive(Clone)]
pub struct AnalysisInput {
    pub image_bytes: Option<Vec<u8>>,
    pub image_mime: Option<String>,
    pub text: Option<String>,
}

// clippy's double_must_use fires on the async_trait expansion, not our code
#[allow(clippy::double_must_use)]
#[async_trait]
pub trait AiEngine: Send + Sync {
    fn name(&self) -> &str;
    async fn analyze(&self, input: AnalysisInput) -> Result<Vec<FoodItem>, AppError>;
}

// clippy's double_must_use fires on the async_trait expansion, not our code
#[allow(clippy::double_must_use)]
#[async_trait]
#[allow(dead_code)]
pub trait ExtractionEngine: Send + Sync {
    fn name(&self) -> &str;
    async fn extract(&self, input: AnalysisInput) -> Result<ExtractionResult, AppError>;
}

fn timeouts(config: &Config) -> claude::ClaudeTimeouts {
    claude::ClaudeTimeouts {
        connect: std::time::Duration::from_secs(config.ai_connect_timeout_secs),
        request: std::time::Duration::from_secs(config.ai_request_timeout_secs),
    }
}

fn engine_settings<'a>(name: &str, config: &'a Config) -> Result<&'a EngineSettings, AppError> {
    config
        .engines
        .get(name)
        .ok_or_else(|| AppError::UnknownEngine(name.to_string()))
}

pub fn build_engine(name: &str, config: &Config) -> Result<Box<dyn AiEngine>, AppError> {
    match name {
        "claude" => Ok(Box::new(claude::ClaudeEngine::new(
            &config.anthropic_api_key,
            &engine_settings(name, config)?.reasoning.model,
            &config.reasoning_prompt,
            timeouts(config),
            engine_settings(name, config)?.reasoning.params.clone(),
        )?)),
        other => Err(AppError::UnknownEngine(other.to_string())),
    }
}

pub fn build_extraction_engine(name: &str, config: &Config) -> Result<Box<dyn ExtractionEngine>, AppError> {
    match name {
        "claude" => Ok(Box::new(claude::ClaudeExtractionEngine::new(
            &config.anthropic_api_key,
            &engine_settings(name, config)?.extraction.model,
            &config.extraction_prompt,
            timeouts(config),
            engine_settings(name, config)?.extraction.params.clone(),
        )?)),
        other => Err(AppError::UnknownEngine(other.to_string())),
    }
}
