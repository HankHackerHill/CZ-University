# Repository metrics

Generated from the files of the tree by `scripts/gen_metrics.py --write`. `python3 -I scripts/gen_metrics.py` fails when this file differs from what the tree gives. No date and no commit id: the same tree gives the same file. Counting rules: the header of `scripts/gen_metrics.py`. Label: TESTED by the generator for the tree that holds this file; a number quoted in another document is not checked against it.

## Summary

| Metric | Value | Counted from |
|---|---|---|
| Workspace members (crates) | 15 (13 under `crates/`; 14 default members) | `Cargo.toml` |
| Rust lines | 138,921 (src 98,143, tests 40,054, other 724) | the members' `.rs` files and `[[test]]` paths |
| `#[test]` attributes | 1,259 | the same files |
| Routed IPC operations | 53 | `OPERATIONS` in `crates/cz-app/src/ops.rs` |
| PROPOSED IPC operations | 15 (analytics 3, executive 4, research 4, teaching 4) | `PROPOSED_OPERATIONS` of the modules `crates/cz-app/src/dispatch.rs` names |
| Migrations | 18 (0001 to 0018) | `crates/cz-storage/src/migrations/` |
| `CREATE TABLE` statements in the migrations | 84 | the same files |
| Tables after the last migration | 84 (0 `DROP TABLE`, 0 renames) | the same files |
| ADRs | 23 | `docs/adr/` |
| JSON schemas | 117 (109 in `schemas/ipc/`, 8 elsewhere) | `schemas/` |
| Skill packages | 37 | `.agents/skills/` |
| Competency packs | 8 | `data/competency-packs/` |
| Frontend TS/TSX | 127 files, 27,407 lines; 41 test files | `apps/desktop/` |
| CSS | 16 files, 4,229 lines | `apps/desktop/` |
| Scripts | 25 in `scripts/`, 3 in `scripts/e2e/`, 16 test modules in `scripts/tests/` | `scripts/` |

## Rust per workspace member

| Crate | Path | Default member | Files | src lines | tests lines | other lines | `#[test]` |
|---|---|---|---|---|---|---|---|
| cz-domain | `crates/cz-domain` | yes | 19 | 3,589 | 225 | 0 | 46 |
| cz-policy | `crates/cz-policy` | yes | 11 | 4,897 | 3,210 | 0 | 87 |
| cz-storage | `crates/cz-storage` | yes | 36 | 30,009 | 4,071 | 0 | 224 |
| cz-curriculum | `crates/cz-curriculum` | yes | 12 | 2,911 | 2,401 | 0 | 47 |
| cz-calendar | `crates/cz-calendar` | yes | 10 | 3,951 | 916 | 0 | 56 |
| cz-evidence | `crates/cz-evidence` | yes | 9 | 3,756 | 369 | 0 | 40 |
| cz-competency | `crates/cz-competency` | yes | 9 | 4,006 | 0 | 0 | 38 |
| cz-assessment | `crates/cz-assessment` | yes | 14 | 3,655 | 2,051 | 0 | 54 |
| cz-retention | `crates/cz-retention` | yes | 7 | 952 | 0 | 0 | 11 |
| cz-ai-adapter | `crates/cz-ai-adapter` | yes | 11 | 2,613 | 614 | 0 | 40 |
| cz-skills | `crates/cz-skills` | yes | 15 | 4,499 | 1,423 | 0 | 63 |
| cz-app | `crates/cz-app` | yes | 84 | 15,554 | 18,694 | 46 | 344 |
| cz-evaluation | `crates/cz-evaluation` | yes | 18 | 6,764 | 1,910 | 0 | 61 |
| cz-cli | `apps/cli` | yes | 39 | 9,348 | 4,170 | 660 | 124 |
| cz-mentor-desktop | `apps/desktop/src-tauri` | no | 4 | 1,639 | 0 | 18 | 24 |
| Total | | | 298 | 98,143 | 40,054 | 724 | 1,259 |

Local dependency patch excluded from workspace-member counts: `apps/desktop/vendor/wry/`.

Rust files that no member builds: none.

## IPC operations

| Area | Routed | PROPOSED |
|---|---|---|
| `analytics` | 0 | 3 |
| `approvals` | 2 | 0 |
| `assessment` | 7 | 0 |
| `audit` | 1 | 0 |
| `backup` | 4 | 0 |
| `calendar` | 6 | 0 |
| `competency` | 3 | 0 |
| `curriculum` | 6 | 0 |
| `deletion` | 1 | 0 |
| `evidence` | 3 | 0 |
| `executive` | 0 | 4 |
| `export` | 1 | 0 |
| `interventions` | 1 | 0 |
| `notes` | 4 | 0 |
| `research` | 0 | 4 |
| `retention` | 3 | 0 |
| `session` | 9 | 0 |
| `skills` | 1 | 0 |
| `system` | 1 | 0 |
| `teaching` | 0 | 4 |
| Total | 53 | 15 |

Routed operations with a request and a response schema in `schemas/ipc/`: 53 of 53. Schemas in `schemas/ipc/`: 53 request, 53 response, 3 shared.

Cross-checks passed: operations.parse, operations.unique, operations.disjoint, operations.cli-areas, operations.test-assertion.

## Storage

| Metric | Value |
|---|---|
| Migration files | 18 |
| Migrations embedded by `crates/cz-storage/src/migrations.rs` | 18 |
| `CREATE TABLE` statements | 84 |
| `DROP TABLE` statements | 0 |
| `ALTER TABLE ... RENAME TO` statements | 0 |
| Tables after the last migration | 84 |

## Frontend

| Group | Files | Lines |
|---|---|---|
| Application source (`apps/desktop/src/`, .ts/.tsx) | 80 | 19,138 |
| Test files (`*.test.ts`, `*.test.tsx`) | 41 | 7,951 |
| Test support (`apps/desktop/src/test/`) | 5 | 292 |
| Build configuration (.ts outside `apps/desktop/src/`) | 1 | 26 |
| CSS | 16 | 4,229 |

## Content and scripts

| Metric | Value |
|---|---|
| ADRs (`docs/adr/`) | 23 |
| JSON schemas in `schemas/ipc/` | 109 |
| JSON schemas elsewhere in `schemas/` | 8 |
| Skill packages (`.agents/skills/`) | 37 |
| Competency packs (`data/competency-packs/`) | 8 |
| Files in `scripts/` | 25 (.json 1, .py 21, .sh 3) |
| Files in `scripts/e2e/` | 3 |
| Test modules `scripts/tests/test_*.py` | 16 |
