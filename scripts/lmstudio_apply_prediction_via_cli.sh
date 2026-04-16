#!/usr/bin/env bash
# Apply LM Studio prediction settings using supported CLIs:
#   1) `lms load` — load-time: model key, --identifier (matches @local:code → use "code"), --context-length
#   2) `curl` → POST /v1/chat/completions — per-request: temperature, top_p, top_k, repeat_penalty,
#      reasoning_effort, and optional lmstudio.context_overflow_policy (see LM Studio docs / issues).
#
# Prereqs: LM Studio has been opened once; `lms` on PATH (~/.lmstudio/bin/lms). Server listening (e.g. 41985).
#
# Usage:
#   LMSTUDIO_BASE=http://localhost:41985 \
#   LMSTUDIO_API_KEY=lm-studio \
#   MODEL_KEY=openai/gpt-oss-20b \
#   IDENTIFIER=code \
#   CONTEXT_LENGTH=65536 \
#   ./scripts/lmstudio_apply_prediction_via_cli.sh
#
# Flags:
#   --smoke-only   Skip `lms load`; only POST a tiny chat to verify sampling + lmstudio block.
#   --dry-run      Print commands instead of running.

set -uo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
# shellcheck source=/dev/null
[[ -f "${ROOT}/.env" ]] && set -a && source "${ROOT}/.env" && set +a

LMSTUDIO_BASE="${LMSTUDIO_BASE:-http://localhost:41985}"
LMSTUDIO_API_KEY="${LMSTUDIO_API_KEY:-${LM_STUDIO_API_KEY:-lm-studio}}"
MODEL_KEY="${MODEL_KEY:-openai/gpt-oss-20b}"
IDENTIFIER="${IDENTIFIER:-code}"
CONTEXT_LENGTH="${CONTEXT_LENGTH:-65536}"

SMOKE_ONLY=0
DRY_RUN=0
for a in "$@"; do
  case "$a" in
    --smoke-only) SMOKE_ONLY=1 ;;
    --dry-run) DRY_RUN=1 ;;
  esac
done

run() {
  if [[ "$DRY_RUN" -eq 1 ]]; then
    printf '%q ' "$@"
    echo
  else
    "$@"
  fi
}

if ! command -v lms >/dev/null 2>&1; then
  echo "lms not found. Install LM Studio and ensure ~/.lmstudio/bin is on PATH." >&2
  exit 1
fi

if [[ "$SMOKE_ONLY" -eq 0 ]]; then
  echo "Loading model (identifier=@local:${IDENTIFIER} style) …"
  run lms load "$MODEL_KEY" --identifier "$IDENTIFIER" --context-length "$CONTEXT_LENGTH" -y
fi

# Maps your UI JSON to OpenAI-compat + LM Studio extensions.
# context_overflow_policy: see https://github.com/lmstudio-ai/lmstudio-bug-tracker/issues/532
PAYLOAD="$(IDENTIFIER="$IDENTIFIER" python3 <<'PY'
import json, os

ident = os.environ["IDENTIFIER"]
body = {
    "model": ident,
    "messages": [{"role": "user", "content": "Reply with exactly: OK"}],
    "temperature": 1,
    "top_p": 0.95,
    "top_k": 65,
    "repeat_penalty": 1.1,
    "max_tokens": 8,
    "stream": False,
    "reasoning_effort": "high",
    "lmstudio": {"context_overflow_policy": "rollingWindow"},
}
print(json.dumps(body))
PY
)"

echo "POST ${LMSTUDIO_BASE}/v1/chat/completions (smoke) …"
if [[ "$DRY_RUN" -eq 1 ]]; then
  echo curl -sS "${LMSTUDIO_BASE}/v1/chat/completions" \
    -H "Authorization: Bearer ***" \
    -H "Content-Type: application/json" \
    -d "'$PAYLOAD'"
else
  RESP="$(curl -sS "${LMSTUDIO_BASE}/v1/chat/completions" \
    -H "Authorization: Bearer ${LMSTUDIO_API_KEY}" \
    -H "Content-Type: application/json" \
    -d "$PAYLOAD")"
  echo "$RESP" | head -c 2000
  echo
  if echo "$RESP" | grep -q '"error"'; then
    echo "--- /v1 returned an error. Trying /api/v0/chat/completions for lmstudio-only fields …" >&2
    RESP2="$(curl -sS "${LMSTUDIO_BASE}/api/v0/chat/completions" \
      -H "Authorization: Bearer ${LMSTUDIO_API_KEY}" \
      -H "Content-Type: application/json" \
      -d "$PAYLOAD")"
    echo "$RESP2" | head -c 2000
    echo
  fi
fi

echo "Done. Note: sampling and reasoning_effort apply per request from clients (e.g. Ralph);"
echo "reload with this script or bake the same JSON into your caller for every completion."
