# CLAUDE.md

This file provides guidance to Claude Code when working in this repository.

## Project

`kvcdr-carb-calculator` — Rust/Axum HTTP API that estimates carbohydrates per food item using Claude vision AI. Accepts a multipart image upload, a text description, or both.

## Commands

```bash
cargo build         # Build
cargo run           # Start server (requires .env with ANTHROPIC_API_KEY)
cargo test          # Run tests
cargo clippy        # Lint
```

## Architecture

```
src/
├── main.rs               # Axum router, server startup
├── config.rs             # Config loaded from env vars (dotenvy)
├── error.rs              # AppError (thiserror) + IntoResponse impl
├── models/mod.rs         # FoodItem, AnalyzeResponse, ImageData
├── engines/
│   ├── mod.rs            # AiEngine + ExtractionEngine traits + factory
│   └── claude.rs         # Claude reasoning + extraction engines
├── cache/mod.rs          # Moka L1 + optional Redis L2 cache; key built from normalized extracted items
│   └── normalize.rs      # Name/quantity/unit normalization for the cache key
└── routes/
    └── analyze.rs        # POST /analyze multipart handler
```

## Endpoints

`POST /analyze` — multipart/form-data fields:
- `image` — optional image file (JPEG, PNG, GIF, WebP). DO App Platform enforces a ~1 MB ingress limit, so clients **must resize/compress phone camera photos before upload** (target: ≤1 MB, e.g. 1280px longest edge at JPEG quality ~80).
- `text` — optional text description
- `datetime` — optional RFC 3339 meal timestamp; defaults to server time, rejected if in the future

At least one of `image` or `text` is required.

Returns `AnalyzeResponse` JSON with per-item carb breakdown, total, engine used, cache hit flag, datetime, and the uploaded image (base64) echoed back.

`GET /health` — returns `OK`. Used by App Platform health check.

`GET /swagger-ui` and `GET /api-docs/openapi.json` — interactive OpenAPI docs.

## Environment Variables

See `.env.example`:
```
ANTHROPIC_API_KEY=...
DEFAULT_ENGINE=claude
CACHE_TTL_SECS=86400
SERVER_PORT=3000
AI_EXTRACTION_MODEL=claude-haiku-4-5-20251001
AI_REASONING_MODEL=claude-sonnet-4-6
AI_CONNECT_TIMEOUT_SECS=10         # per Claude API call
AI_REQUEST_TIMEOUT_SECS=45         # per Claude API call; timeout -> 504 JSON error
REDIS_URL=redis://localhost:6379   # optional
AI_PARAMS_FILE=config/ai-params.json  # optional; JSON of extra Claude request params
```

Extra Claude request parameters (`temperature`, `max_tokens`, any future argument) live in
`config/ai-params.json`, keyed by engine then `extraction`/`reasoning` phase, and merged into
the request body. See `config/README.md`.

## Deployment

Deployed to **DigitalOcean App Platform** (app id `10008a08-078b-420d-81a6-2ec817254292`, region `atl`). The platform builds from the repo's `Dockerfile`, sets env vars from the app spec, and deploys on push to `main`.

Domain: `carb-calculator.kevcoder.com`
Default ingress: `https://kvcdr-carb-calculator-y9daf.ondigitalocean.app`

### Useful `doctl` commands

```bash
# Live app spec (env vars, build config, health check)
doctl apps spec get 10008a08-078b-420d-81a6-2ec817254292

# Deployment history / status
doctl apps list-deployments 10008a08-078b-420d-81a6-2ec817254292

# Tail runtime logs
doctl apps logs 10008a08-078b-420d-81a6-2ec817254292 --type run --follow

# Trigger a redeploy without a code change
doctl apps create-deployment 10008a08-078b-420d-81a6-2ec817254292
```

### Logging

Logs are JSON on stdout (captured by App Platform runtime logs). Every request logs a
`request complete` line with status and `elapsed_ms`; every Claude call logs `claude api call
complete` (or `claude api call failed` / `claude api returned an error`) with phase, model,
duration, and Anthropic `request_id`; every error response is logged with its full message.

### Ingress limit

App Platform caps request bodies at roughly 1 MB. The API accepts up to 20 MB at the Axum layer for local-dev convenience, but in production large bodies are rejected at the platform edge before they reach the app. Clients are responsible for resizing images before upload.

## CI

`.github/workflows/ci.yml` runs on PRs to `main`, in two parallel jobs:

- **Build, lint, and test** — `cargo build`, `cargo clippy -D warnings`, `cargo test`, then a
  `cargo build --release` whose binary is uploaded as the run artifact
  `kvcdr-carb-calculator-<sha>` (retained 14 days, downloadable from the run summary).
- **Validate Docker build** — builds the `Dockerfile` with Buildx (GHA layer cache), then boots
  the image with a dummy `ANTHROPIC_API_KEY` and polls `/health` for up to 30s. This catches
  Dockerfile regressions before merge, since App Platform otherwise only builds after push to
  `main`.

Note that `dtolnay/rust-toolchain@stable` floats, so a new clippy release can introduce lints
that fail CI on untouched code.

## PR Workflow

After pushing a PR, if the user explicitly asks to monitor and auto-merge:
1. Start a background poll loop checking `gh pr checks <number> --watch`
2. Once all checks pass, merge with `gh pr merge <number> --squash --auto` (or `--merge` if squash is not appropriate)
3. Report the result

Only do this when explicitly asked — do not auto-merge by default.

## Adding a New AI Engine

1. Add `src/engines/<name>.rs` implementing the `AiEngine` trait (and `ExtractionEngine` if it should also handle phase-1 extraction)
2. Register it in `build_engine()` / `build_extraction_engine()` in `src/engines/mod.rs`

## Git Configuration

Configure the per-repo git author name:

```bash
git config user.name "dev.ai@<machine-name>"
```

Replace `<machine-name>` with the hostname of your development machine. The git email uses the global config.
