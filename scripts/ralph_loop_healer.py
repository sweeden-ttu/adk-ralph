# /// script
# requires-python = ">=3.10"
# dependencies = [
#   "httpx",
# ]
# ///
"""
RD-Agent-style feedback/heal loop for **adk-ralph** implementation failures.

Reads `.ralph/last_loop_error.txt` (written by the Rust Ralph loop on stream/agent errors),
runs `cargo check`, asks an OpenAI-compatible chat model for JSON edits, applies them under
`RALPH_PROJECT_PATH`.

Run (from anywhere, with uv):

  uv run /path/to/adk-ralph/scripts/ralph_loop_healer.py once --project /path/to/target

Watch mode polls `progress.json` mtime and re-runs when the error file is non-empty:

  uv run .../ralph_loop_healer.py watch --project /path/to/target --interval 15

Environment (same spirit as RD-Agent + local defaults):

  OPENAI_API_KEY / LM_STUDIO_API_KEY — bearer token
  OPENAI_BASE_URL or LM_STUDIO_OPENAI_BASE_URL — default LM Studio local
  RALPH_HEAL_MODEL — default ``openai/gpt-oss-20b``
"""

from __future__ import annotations

import argparse
import json
import os
import subprocess
import sys
import time
from dataclasses import dataclass
from pathlib import Path
from typing import Any

import httpx

DEFAULT_MODEL = "openai/gpt-oss-20b"
DEFAULT_LM_BASE = "http://localhost:53985/v1"


@dataclass
class HealConfig:
    project: Path
    model: str
    api_key: str
    base_url: str
    max_output_tokens: int = 16384


def _openai_base_url() -> str:
    return (
        os.environ.get("OPENAI_BASE_URL")
        or os.environ.get("LM_STUDIO_OPENAI_BASE_URL")
        or DEFAULT_LM_BASE
    ).rstrip("/")


def _api_key() -> str:
    return os.environ.get("OPENAI_API_KEY") or os.environ.get("LM_STUDIO_API_KEY") or "lm-studio"


def _model() -> str:
    return os.environ.get("RALPH_HEAL_MODEL") or os.environ.get("OPENAI_MODEL") or DEFAULT_MODEL


def last_error_path(project: Path) -> Path:
    return project / ".ralph" / "last_loop_error.txt"


def progress_path(project: Path) -> Path:
    name = os.environ.get("RALPH_PROGRESS_PATH", "progress.json")
    return project / name


def read_text(path: Path, max_chars: int) -> str:
    if not path.is_file():
        return ""
    data = path.read_text(encoding="utf-8", errors="replace")
    if len(data) > max_chars:
        return "…(truncated)\n" + data[-max_chars:]
    return data


def run_cargo_check(project: Path) -> str:
    try:
        p = subprocess.run(
            ["cargo", "check", "--message-format=short"],
            cwd=project,
            capture_output=True,
            text=True,
            timeout=600,
        )
        out = (p.stdout or "") + (p.stderr or "")
        if len(out) > 48_000:
            return out[-48_000:] + "\n…(truncated)\n"
        return out
    except (OSError, subprocess.TimeoutExpired) as e:
        return f"(cargo check failed to run: {e})"


def collect_rs_files(project: Path, limit: int = 40) -> list[Path]:
    paths: list[Path] = []
    skip = {"target", ".git", "node_modules"}

    for root, dirs, files in os.walk(project):
        rp = Path(root)
        parts = set(Path(root).relative_to(project).parts) if rp != project else set()
        dirs[:] = [d for d in dirs if d not in skip and d not in parts]
        for f in files:
            if f.endswith(".rs"):
                paths.append(rp / f)
                if len(paths) >= limit:
                    return sorted(paths)
    return sorted(paths)


def file_context_block(project: Path, paths: list[Path], per_file: int = 12_000) -> str:
    chunks: list[str] = []
    for p in paths:
        rel = p.relative_to(project).as_posix()
        try:
            body = p.read_text(encoding="utf-8", errors="replace")
        except OSError:
            continue
        if len(body) > per_file:
            body = body[:per_file] + "\n…(truncated)\n"
        chunks.append(f"--- FILE: {rel}\n{body}\n")
    return "".join(chunks)


def strip_json_fence(text: str) -> str:
    t = text.strip()
    if t.startswith("```json"):
        t = t[7:].lstrip()
    elif t.startswith("```"):
        t = t[3:].lstrip()
    if "```" in t:
        t = t[: t.rfind("```")]
    return t.strip()


def parse_edits_json(text: str) -> dict[str, Any]:
    raw = strip_json_fence(text)
    try:
        return json.loads(raw)
    except json.JSONDecodeError:
        i, j = raw.find("{"), raw.rfind("}")
        if i != -1 and j != -1 and i < j:
            return json.loads(raw[i : j + 1])
        raise


def safe_join(project: Path, rel: str) -> Path:
    rel = rel.strip().lstrip("./").replace("\\", "/")
    if not rel or ".." in Path(rel).parts:
        raise ValueError(f"unsafe path: {rel!r}")
    out = (project / rel).resolve()
    base = project.resolve()
    try:
        out.relative_to(base)
    except ValueError as exc:
        raise ValueError(f"path escapes project: {rel!r}") from exc
    return out


def apply_edits(project: Path, edits: list[dict[str, Any]]) -> list[Path]:
    written: list[Path] = []
    for ed in edits[:24]:
        path_s = str(ed.get("path", "")).strip()
        content = ed.get("content")
        if not path_s or not isinstance(content, str):
            continue
        dest = safe_join(project, path_s)
        dest.parent.mkdir(parents=True, exist_ok=True)
        tmp = dest.with_suffix(dest.suffix + ".ralph_heal_tmp")
        tmp.write_text(content, encoding="utf-8")
        tmp.replace(dest)
        written.append(dest)
    return written


SYSTEM_PROMPT = """You are a Rust healing agent (RD-Agent-style experiment feedback).

You receive the Ralph loop error, cargo check output, and excerpts of .rs files.
Respond with a single JSON object ONLY (no markdown), shape:
{"edits":[{"path":"relative/path.rs","content":"FULL NEW FILE SOURCE"}],"notes":"optional"}

Rules:
- Paths are relative to the project root; no ".." or absolute paths.
- Only change what is needed to fix compile errors suggested by cargo check.
- If you cannot fix, return {"edits":[],"notes":"reason"}.
"""


def chat_completion(cfg: HealConfig, user_content: str) -> str:
    url = f"{cfg.base_url}/chat/completions"
    payload = {
        "model": cfg.model,
        "temperature": 0.15,
        "max_tokens": cfg.max_output_tokens,
        "messages": [
            {"role": "system", "content": SYSTEM_PROMPT},
            {"role": "user", "content": user_content},
        ],
    }
    headers = {"Authorization": f"Bearer {cfg.api_key}", "Content-Type": "application/json"}
    with httpx.Client(timeout=600.0) as client:
        r = client.post(url, headers=headers, json=payload)
        r.raise_for_status()
        data = r.json()
    choices = data.get("choices") or []
    if not choices:
        raise RuntimeError(f"no choices in response: {data!r:.500}")
    msg = choices[0].get("message") or {}
    return str(msg.get("content") or "")


def heal_once(cfg: HealConfig, loop_error: str, *, dry_run: bool = False) -> int:
    if not (cfg.project / "Cargo.toml").is_file():
        print("No Cargo.toml at project root; nothing to heal.", file=sys.stderr)
        return 2

    cargo_out = run_cargo_check(cfg.project)
    prog = read_text(progress_path(cfg.project), 16_000)
    rs = collect_rs_files(cfg.project)
    ctx = file_context_block(cfg.project, rs)

    user = f"""## Loop error
{loop_error}

## cargo check
```
{cargo_out}
```

## progress tail
```
{prog}
```

## Rust file excerpts
{ctx}
"""
    if dry_run:
        print("[dry-run] Skipping LLM call. Payload preview (first 1200 chars):\n")
        print(user[:1200])
        if len(user) > 1200:
            print(f"\n… ({len(user) - 1200} more chars)\n")
        print(f"[dry-run] Would POST to {cfg.base_url}/chat/completions model={cfg.model!r}")
        return 0

    try:
        text = chat_completion(cfg, user)
    except httpx.HTTPError as e:
        print(f"HTTP error calling LLM ({cfg.base_url}): {e}", file=sys.stderr)
        return 3
    try:
        obj = parse_edits_json(text)
    except (json.JSONDecodeError, ValueError) as e:
        print(f"Failed to parse model JSON: {e}\n--- raw (first 2k) ---\n{text[:2000]}", file=sys.stderr)
        return 1

    edits = obj.get("edits") or []
    if not isinstance(edits, list) or not edits:
        print("Model returned no edits:", obj.get("notes", ""))
        return 0

    written = apply_edits(cfg.project, edits)
    print(f"Applied {len(written)} file(s):")
    for w in written:
        print(" ", w.relative_to(cfg.project.resolve()))
    return 0


def cmd_once(args: argparse.Namespace) -> int:
    project = Path(args.project).expanduser().resolve()
    err_path = last_error_path(project)
    if getattr(args, "error", "").strip():
        loop_error = args.error.strip()
    elif err_path.is_file():
        loop_error = err_path.read_text(encoding="utf-8", errors="replace")
    else:
        print(f"Missing {err_path}; pass --error or run Ralph until a loop error is recorded.", file=sys.stderr)
        return 2

    cfg = HealConfig(
        project=project,
        model=args.model or _model(),
        api_key=_api_key(),
        base_url=_openai_base_url(),
    )
    return heal_once(cfg, loop_error, dry_run=bool(args.dry_run))


def cmd_watch(args: argparse.Namespace) -> int:
    project = Path(args.project).expanduser().resolve()
    cfg = HealConfig(
        project=project,
        model=args.model or _model(),
        api_key=_api_key(),
        base_url=_openai_base_url(),
    )
    prog = progress_path(project)
    last_prog_mtime: float | None = None
    last_error_mtime: float | None = None

    print(f"Watching project={project} interval={args.interval}s", flush=True)
    while True:
        errp = last_error_path(project)
        if errp.is_file() and errp.stat().st_size > 0:
            mtime = errp.stat().st_mtime
            if last_error_mtime is None or mtime > last_error_mtime:
                loop_error = errp.read_text(encoding="utf-8", errors="replace")
                print(time.strftime("%Y-%m-%d %H:%M:%S"), "heal triggered (last_loop_error updated)", flush=True)
                rc = heal_once(cfg, loop_error, dry_run=False)
                last_error_mtime = mtime
                if rc != 0:
                    return rc
        if prog.is_file():
            mt = prog.stat().st_mtime
            if last_prog_mtime is not None and mt != last_prog_mtime:
                print(time.strftime("%Y-%m-%d %H:%M:%S"), f"progress.json updated mtime={mt}", flush=True)
            last_prog_mtime = mt
        time.sleep(args.interval)


def main() -> int:
    p = argparse.ArgumentParser(description="Python healing agent for adk-ralph loop failures.")
    sub = p.add_subparsers(dest="cmd", required=True)

    o = sub.add_parser("once", help="Run one heal pass from .ralph/last_loop_error.txt or --error")
    o.add_argument("--project", required=True, help="RALPH_PROJECT_PATH (Rust project root)")
    o.add_argument("--error", default="", help="Override loop error text instead of reading file")
    o.add_argument("--model", default="", help="Override model id")
    o.add_argument(
        "--dry-run",
        action="store_true",
        help="Build prompt and run cargo check only; do not call the LLM (no server required)",
    )

    w = sub.add_parser("watch", help="Poll progress + error file and heal when error file updates")
    w.add_argument("--project", required=True)
    w.add_argument("--interval", type=float, default=15.0, help="Poll seconds")
    w.add_argument("--model", default="")

    args = p.parse_args()
    if args.cmd == "once":
        return cmd_once(args)
    if args.cmd == "watch":
        return cmd_watch(args)
    return 2


if __name__ == "__main__":
    raise SystemExit(main())
