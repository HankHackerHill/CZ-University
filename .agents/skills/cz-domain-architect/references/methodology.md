# cz-domain-architect — methodology

Layering: L0 cz-domain; L1 cz-policy, cz-storage; L2 pure domain services; L3 cz-ai-adapter; L4 cz-skills; L5 cz-app; L6 Tauri shell. UI never queries SQLite; the model never calls native APIs.

## Decision rules

- Every claim cites evidence refs; inferences carry confidence limits.
- The skill proposes; `cz-policy` decides; the operator approves.
- Abstain rather than guess when inputs are missing or untrusted.
