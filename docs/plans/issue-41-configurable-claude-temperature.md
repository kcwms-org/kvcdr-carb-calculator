# Issue #41 — need to make claude submission configurable

## Summary
Setting `AI_EXTRACTION_MODEL=claude-haiku-5-5` makes every `/analyze` call fail with a 502.
Anthropic returns `400 invalid_request_error: "temperature" is deprecated for this model.`
The request body is hardcoded, so newer models that reject some parameters can't be used.

## Root cause / context
`call_claude` in `src/engines/claude.rs` builds the request body. The extraction engine
passes `Some(0.0)` (line ~263), so `temperature` is always sent. The reasoning engine passes
`None`. Newer models (Claude 5 family) reject `temperature`. Nothing in `config.rs` lets
the operator change this per model.

## Proposed approach (revised: JSON params file)
Per the issue owner, parameters come from a JSON file of arbitrary key/value pairs rather
than individual env vars, so future arguments need no code change.
1. `config/ai-params.json` keyed by engine, each with optional `extraction` and `reasoning` objects, merged over
   the request body defaults (`max_tokens` 1024). Path overridable via `AI_PARAMS_FILE`;
   a missing default file means no extra params, a missing explicit file is an error.
2. `AiParams` in `src/config.rs` parses and validates (per-engine reserved keys, e.g. claude's `model`, `system`,
   `messages`, `stream`, rejected; unknown phases rejected).
3. Engines take their params map; `build_request_body` in `claude.rs` is a pure function
   covered by unit tests. The hardcoded `Some(0.0)` is removed.
4. Dockerfile copies `config/`; `.env.example`, `CLAUDE.md`, `config/README.md` updated.

## Risks & open questions
- Default behavior change: the shipped file is empty, so extraction no longer sends
  `temperature: 0`. Cache-hit rates could drop slightly on older models; add it to the file.
- Other parameters may be deprecated on future models (`top_p`, `top_k`). Out of scope here.
- `max_tokens` is hardcoded at 1024. Making it configurable is a possible follow-up.
- No stash was needed (working tree was clean).

## Acceptance criteria
- With `AI_EXTRACTION_MODEL=claude-haiku-5-5` and no temperature env var, `/analyze`
  succeeds with no 400.
- With `AI_EXTRACTION_TEMPERATURE=0` on a model that accepts it, the request includes
  `"temperature": 0.0`.
- Invalid values fail at startup with a clear message.
- Tests, clippy, and docs (`.env.example`, project instructions) are updated.
