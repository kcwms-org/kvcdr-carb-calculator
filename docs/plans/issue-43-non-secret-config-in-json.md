# Issue #43 — only store secrets in env variables

## Summary
The issue asks why every setting except `ANTHROPIC_API_KEY` can't live in
`config/ai-params.json`. The goal: env vars hold only secrets. All other settings
(models, timeouts, cache TTL, port, engine) move to a checked-in JSON file, which is
reviewable, versioned, and baked into the Docker image.

## Root cause / context
`src/config.rs` reads every setting from env vars. Only `config/ai-params.json` (extra Claude
request params, keyed by engine then phase, from #41/#42) is file-based. On App Platform,
non-secret values currently live in the app spec, outside version control.

## Proposed approach
1. Add a settings file, e.g. `config/settings.json`, with the non-secret keys:
   `default_engine`, `cache_ttl_secs`, `server_port`, `ai_connect_timeout_secs`,
   `ai_request_timeout_secs`, and per-engine models, e.g.
   `{"engines": {"claude": {"extraction_model": "...", "reasoning_model": "..."}}}`.
   Models should be per engine so other AI platforms fit, as in the params file.
2. Option A (recommended): one file. Extend `ai-params.json` with a sibling section, and rename it to
   `config/settings.json`. Each engine gets `models` and `params` (`extraction` / `reasoning`).
   Option B: keep `ai-params.json` as is and add `settings.json` next to it.
3. `Config::from_env` becomes `Config::load`: read the JSON (serde structs with
   `#[serde(deny_unknown_fields)]` and defaults equal to today's), then read secrets from env.
4. Env vars become optional overrides, not the source of truth, for deploy-time tweaks
   (`SERVER_PORT` and `AI_*` stay honored; precedence is env > file > default). This keeps the
   change non-breaking for the current App Platform spec and local `.env` files.
5. Secrets stay env-only: `ANTHROPIC_API_KEY`, and `REDIS_URL` (may embed a password).
   Dockerfile already copies `config/`. Update `.env.example`, `CLAUDE.md`, `config/README.md`.
6. Tests: parse defaults, partial files, unknown-field rejection, env-over-file precedence.

## Decisions (from issue owner)
- Env vars are removed, not kept as overrides (sole user, no compatibility need).
- Settings go into the existing `config/ai-params.json` (one file, no rename).
- `REDIS_URL` stays an env var, alongside `ANTHROPIC_API_KEY`.
Resulting layout: top-level scalars plus `engines.<name>.{extraction,reasoning}.{model,params}`.

## Risks & open questions
1. Should env vars remain as overrides (recommended; non-breaking), or be removed entirely?
2. One file (rename `ai-params.json`) or two? Renaming breaks anyone with `AI_PARAMS_FILE` set.
3. `REDIS_URL`: treat as a secret (env only)? It often contains credentials.
4. `SERVER_PORT`: platforms like App Platform may inject `PORT`; keep an env override.
5. Config changes now require a rebuild and redeploy instead of a spec edit.
No stash was needed (working tree was clean).

## Acceptance criteria
- With only `ANTHROPIC_API_KEY` set in the environment, the server starts with the file's settings.
- Env vars, when set, override file values; invalid values fail at startup with a clear message.
- Secrets cannot be read from the JSON file (not part of the schema).
- Docs, `.env.example` and tests updated; CI passes.
