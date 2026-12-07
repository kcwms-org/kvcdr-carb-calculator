# Issue #47 — apostrophe in submission causes errors

## Summary
A text submission containing "McDonald's" fails (504 at the edge, `x-do-orig-status: 502`),
while the same text with "McDonalds" succeeds. The issue asks whether the client needs the fix.

## Root cause / context
Hypothesis from code reading; not yet reproduced or confirmed in logs.

- Nothing in the request path treats apostrophes specially. No client change appears necessary.
- The reasoning model is `claude-sonnet-5-5` with no `params`. It runs adaptive thinking by
  default (effort `high`), so `content[0]` can be a `thinking` block.
- `call_claude` (`src/engines/claude.rs`) reads only `content[0]["text"]`. A leading thinking
  block yields `No text content in Claude response`, which is a 502.
- Thinking also counts against `max_tokens` (default 1024), so the answer can be truncated, and
  it adds latency.
- Why the apostrophe seems to matter: cache name normalization turns `McDonald's` into
  `mcdonald s` but `McDonalds` into `mcdonald`. If the extracted names keep the brand, the two
  get different cache keys, so one can hit the cache while the other calls the reasoning model.
  Model variability is another explanation.

## Proposed approach
1. In `call_claude`, take the text from the `type == "text"` blocks, not `content[0]`.
   Report `stop_reason` in the error when there is no text or it is `max_tokens`.
2. In `config/ai-params.json`, give reasoning a larger `max_tokens` (e.g. 4096) and
   `output_config: {"effort": "low"}`. If latency is still high, use
   `thinking: {"type": "between_tools"}`.
3. Add unit tests for a response with a leading thinking block, and for one with no text.
4. Optional: strip apostrophes before splitting words in `normalize_name`.

## Risks & open questions
- Check runtime logs for `No text content in Claude response` to confirm the cause.
- The URL in the issue (`kvcdr-carb-caluator-app-hiehc`) differs from the ingress documented in
  `CLAUDE.md` (`kvcdr-carb-calculator-y9daf`). Confirm which app and commit served the request.
- If the logs show a different error (e.g. Anthropic 429/529 or a timeout), revisit this plan.

## Acceptance criteria
- Both submissions from the issue return 200 with items.
- A response that starts with a thinking block parses correctly (tested).
- `cargo build`, `cargo clippy -- -D warnings` and `cargo test` pass.
