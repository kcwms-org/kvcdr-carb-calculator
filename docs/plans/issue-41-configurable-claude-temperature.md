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

## Proposed approach
1. `src/config.rs`: add optional env vars `AI_EXTRACTION_TEMPERATURE` and
   `AI_REASONING_TEMPERATURE` (`Option<f64>`). Unset or empty means the parameter is
   omitted. Parse errors fail at startup like the other vars.
2. Make the extraction default "omitted" rather than `0.0`. Operators who want deterministic
   output on older models set `AI_EXTRACTION_TEMPERATURE=0`. Extraction determinism feeds
   the cache key, so call this change out in the docs.
3. Thread the values through `build_engine()` / `build_extraction_engine()` in
   `src/engines/mod.rs` into the engine structs. Replace the hardcoded `Some(0.0)` / `None`
   in `claude.rs` with the configured values.
4. Optional hardening: if the API returns 400 mentioning `temperature` while one was sent,
   log a warning that names the env var to unset.
5. Update `.env.example` and the env var list in `CLAUDE.md`/`AGENTS.md`. Add unit tests
   that the request body includes `temperature` only when configured. This needs the body
   construction split out of `call_claude` into a pure function.

## Risks & open questions
- Default behavior change: extraction no longer sends `temperature: 0` unless configured.
  Cache-hit rates could drop slightly on older models. Alternative: keep `0.0` as the
  default and let `AI_EXTRACTION_TEMPERATURE=none` disable it. Preferred default?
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
