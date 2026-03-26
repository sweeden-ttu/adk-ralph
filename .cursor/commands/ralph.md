---
description: Run the Rust ralph CLI via the installed XPC client (Mach service cloud.fronts.ralph)
parameters: ${args:-"help"}
---

```bash
RALPH_CLI="${RALPH_CLI:-/Users/sweeden/adk-ralph/target/debug/ralph}" \
  "$HOME/bin/ralph-xpc-client" run ${args:-"help"}
```
