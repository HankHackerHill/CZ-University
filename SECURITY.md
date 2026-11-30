# Security

## Model

The primary attack surface is the bridge between untrusted text and privileged host operations, not the language model alone. Untrusted surfaces: Markdown/HTML documents, PDFs, logs, screenshots, URLs, repository files, downloaded skill packages, model outputs, local notes, chat and knowledge snippets, exam submissions. Protected resources: host filesystem, executable tools, credentials, business/personal history, assessment database, curriculum versions, audit metadata, scheduling commitments, CZ-University OS controls.

Full threat model, trust boundaries, data flows and adversarial test catalogue: `docs/threat-model/`.

## Mandatory defenses (implemented or gated; status per control in `docs/threat-model/threat-model.md` §6 and `docs/evaluations/gate-evidence.md`)

| Control | Where |
|---|---|
| Deny-by-default authorization, independent of SKILL.md | `crates/cz-policy` |
| Approval binding to exact operation hash, revision and expiry; single use; constant-time MAC check | `cz-policy::approvals`, `binding` |
| No shell, network or arbitrary filesystem capability in the mentor runtime; `cargo-deny` bans HTTP stacks | `deny.toml`, policy rules |
| Tauri capability minimization (`core:default` only), strict CSP, no remote origins | `apps/desktop/src-tauri/capabilities`, `tauri.conf.json` |
| Untrusted content is data: context assembler refuses untrusted segments in instruction roles and all `Secret` content | `cz-ai-adapter::context` |
| Typed output validation (JSON Schema) before any proposal is surfaced | `cz-ai-adapter::validate`, `cz-skills` |
| Exam isolation: sealed answer keys never enter model context in EXAM mode; exposure logged | `cz-assessment::integrity` |
| Finalized grades, consumed approvals and audit rows immutable (state machines + SQL triggers) | `cz-domain::state`, `cz-storage` |
| Provenance and trust class on every record; model-sourced observations rejected | `cz-domain::trust`, `cz-competency` |
| Skill packages pinned by SHA-256; mismatches refused at load | `cz-skills::registry` |
| Model artifacts checksum-verified; load is operator-only | `cz-ai-adapter::registry` |
| Hash-chained, metadata-only audit records; raw prompts never persisted | `cz-storage::audit`, `cz-ai-adapter::record` |
| Consistent backups (Online Backup API / VACUUM INTO), integrity-checked and restore-tested | `cz-storage::backup` |
| Secret-free IPC errors (closed category set, redacted internals) | `cz-domain::envelope` |
| Sanitized Markdown rendering (allow-list; no link in rendered output) | `apps/desktop/src/lib/markdown.ts` |
| The window stays on the application (navigation guard, `form-action 'none'`) | `apps/desktop/src-tauri/src/lib.rs` (`may_load`), `tauri.conf.json` |
| The native approval confirmation says what the record is, written by the backend from storage; its words are sanitised; "Approve" is inert for 1.5 s | `cz-app::dispatch` (`ApprovalSummary`), `cz-storage::describe`, `cz-domain::text` |
| Erasure replaces every stored digest of the erased content and removes the file; exports withhold governance digests, request hashes, the audit chain's check values, deletion reasons and approval MACs (ADR-0017) | `cz-storage::deletion`, `cz-storage::export`, migration 0014 |
| Names (titles, file names, labels) are one line of visible text, refused otherwise | `cz-app::dispatch` (`refuse_unprintable_names`), `cz-domain::text` |
| Backup snapshots and their copies are `0600`; `cz` output and printed commands never carry a raw control character | `cz-storage::backup`, `apps/cli/src/output.rs` |

## Residual risks (cannot be eliminated by prompts or policy)

System-level compromise, malicious native dependencies, device theft, compromised GPU/runtime libraries, model hallucination, undetected data poisoning, prompt injection inside approved-source content, statistical overfitting of personal recommendations. Mitigations: supply-chain scanning (`cargo-deny`, `cargo-audit`, `npm audit`), full-disk encryption on the host, encrypted backups, operator review of all proposals, pre-registered evaluation protocols.

## Process

The application runs as an ordinary unprivileged Linux user. Lab orchestration, if ever added, is a separately approved adapter targeting isolated VMs/containers, never the host, and never arbitrary targets. Report suspected vulnerabilities to the CZ-University operator through the repository issue tracker with the `security` label; do not include exploit payloads against third-party systems.
