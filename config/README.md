# Settings

`ai-params.json` holds every non-secret setting. It is required, read once at startup, and
copied into the Docker image, so changes need a restart or redeploy. Secrets
(`ANTHROPIC_API_KEY`, `REDIS_URL`) stay in environment variables.

```json
{
  "default_engine": "claude",
  "server_port": 3000,
  "cache_ttl_secs": 86400,
  "ai_connect_timeout_secs": 10,
  "ai_request_timeout_secs": 45,
  "engines": {
    "claude": {
      "extraction": { "model": "claude-haiku-4-5-20251001", "params": { "temperature": 0 } },
      "reasoning":  { "model": "claude-sonnet-4-6", "params": { "max_tokens": 2048 } }
    }
  }
}
```

- The top five keys are optional and default to the values above. `engines` is required and
  must contain `default_engine`.
- Each engine has an `extraction` (phase 1) and `reasoning` (phase 2) block. `model` is
  required; `params` is optional.
- `params` is merged into the request body, so any key the provider accepts works without a
  code change. Values override app defaults (Claude's `max_tokens` defaults to 1024).
- Each engine reads only its own entry, so other AI platforms use their own model names and
  parameter names. For `claude`, `model`, `system`, `messages` and `stream` are reserved in
  `params`.
- Models differ in what they accept. Claude 5 models reject `temperature` (HTTP 400), so
  leave it out for them. `temperature: 0` on older models gives deterministic extraction,
  which improves cache hits.
- Unknown keys are rejected at startup, so typos fail fast.
