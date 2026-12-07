# AI request parameters

`ai-params.json` holds extra Claude Messages API parameters merged into every request body.
Parameters are keyed by engine name, then phase. Everything is optional; each phase maps
parameter name to value:

```json
{
  "claude": {
    "extraction": { "temperature": 0 },
    "reasoning":  { "max_tokens": 2048 }
  }
}
```

- The top-level key is the engine (`claude` today); each engine reads only its own section,
  so other AI platforms can add theirs with their own parameter names.
- `extraction` applies to phase 1 (item extraction); `reasoning` to phase 2 (carb estimation).
- Any key the Messages API accepts can be used, so new parameters need no code change.
  Values override app defaults (`max_tokens` defaults to 1024).
- For `claude`, `model`, `system`, `messages` and `stream` are reserved; the app refuses to start if set.
- Models differ in what they accept. Claude 5 models reject `temperature` (HTTP 400), so leave
  it out for them. `temperature: 0` on older models gives deterministic extraction, which
  improves cache hits.
- Override the path with `AI_PARAMS_FILE` (must exist if set). The file is read at startup.
