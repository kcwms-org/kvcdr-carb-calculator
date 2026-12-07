use async_trait::async_trait;

use crate::{config::Config, error::AppError, models::{ExtractionResult, FoodItem}};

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

pub fn build_engine(name: &str, config: &Config) -> Result<Box<dyn AiEngine>, AppError> {
    match name {
        "claude" => Ok(Box::new(claude::ClaudeEngine::new(
            &config.anthropic_api_key,
            &config.ai_reasoning_model,
            &config.reasoning_prompt,
            timeouts(config),
            config.ai_params.reasoning.clone(),
        )?)),
        other => Err(AppError::UnknownEngine(other.to_string())),
    }
}

pub fn build_extraction_engine(name: &str, config: &Config) -> Result<Box<dyn ExtractionEngine>, AppError> {
    match name {
        "claude" => Ok(Box::new(claude::ClaudeExtractionEngine::new(
            &config.anthropic_api_key,
            &config.ai_extraction_model,
            &config.extraction_prompt,
            timeouts(config),
            config.ai_params.extraction.clone(),
        )?)),
        other => Err(AppError::UnknownEngine(other.to_string())),
    }
}
