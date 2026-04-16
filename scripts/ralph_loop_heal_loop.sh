#!/usr/bin/env bash
# Run the Ralph loop self-healer on an interval (default: every 4 minutes).
#
# Usage:
#   export RALPH_PROJECT_PATH=/path/to/ralph/workspace   # e.g. Jekyll site under work
#   export HEAL_PROJECT_PATH=/path/to/adk-ralph         # Rust repo with Cargo.toml (default: same as RALPH)
#   ./scripts/ralph_loop_heal_loop.sh
#
# If RALPH_PROJECT_PATH has `.ralph/last_loop_error.txt`, it is passed as `--error` while
# healing HEAL_PROJECT_PATH (so Jekyll loops can still drive fixes in adk-ralph).
#
# Optional:
#   HEAL_INTERVAL_SEC=120 ./scripts/ralph_loop_heal_loop.sh
#   HEAL_EXTRA_ARGS='--dry-run' ./scripts/ralph_loop_heal_loop.sh

set -uo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
HEAL_SCRIPT="${ROOT}/scripts/ralph_loop_healer.py"
INTERVAL_SEC="${HEAL_INTERVAL_SEC:-240}"

if [[ -z "${RALPH_PROJECT_PATH:-}" ]]; then
  echo "Set RALPH_PROJECT_PATH to the Ralph workspace (where .ralph/ and tasks live)." >&2
  exit 2
fi

# Heal the Rust runner (adk-ralph) when the Ralph workspace is not a Cargo project.
if [[ -n "${HEAL_PROJECT_PATH:-}" ]]; then
  PROJECT_HEAL="$HEAL_PROJECT_PATH"
elif [[ -f "${RALPH_PROJECT_PATH}/Cargo.toml" ]]; then
  PROJECT_HEAL="$RALPH_PROJECT_PATH"
else
  PROJECT_HEAL="$ROOT"
fi
RALPH_ERR_FILE="${RALPH_PROJECT_PATH}/.ralph/last_loop_error.txt"
ERR_ARGS=()
if [[ -f "$RALPH_ERR_FILE" ]] && [[ "$(cd "$PROJECT_HEAL" && pwd)" != "$(cd "$RALPH_PROJECT_PATH" && pwd)" ]]; then
  ERR_ARGS=(--error "$(<"$RALPH_ERR_FILE")")
fi

# LM Studio / OpenAI-compatible endpoint for the healer
if [[ -f "${ROOT}/.env" ]]; then
  set -a
  # shellcheck source=/dev/null
  source "${ROOT}/.env"
  set +a
fi

_ts() { date "+%Y-%m-%d %H:%M:%S"; }

echo "Healer loop: ralph_project=${RALPH_PROJECT_PATH} heal_project=${PROJECT_HEAL} interval=${INTERVAL_SEC}s base=${OPENAI_BASE_URL:-${LM_STUDIO_OPENAI_BASE_URL:-default}}"
echo "Press Ctrl+C to stop."

# Run at least once, then repeat forever (do-while style for periodic healing).
while true; do
  echo "$(_ts) running ralph_loop_healer once…"
  # shellcheck disable=SC2086
  if uv run "${HEAL_SCRIPT}" once --project "${PROJECT_HEAL}" "${ERR_ARGS[@]}" ${HEAL_EXTRA_ARGS:-}; then
    :
  else
    rc=$?
    echo "$(_ts) healer exited with ${rc} (continuing after sleep)" >&2
  fi
  echo "$(_ts) sleeping ${INTERVAL_SEC}s…"
  sleep "${INTERVAL_SEC}"
done
