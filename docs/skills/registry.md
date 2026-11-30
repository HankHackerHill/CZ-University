# Skill registry (37 logical skills)

Packages live under `.agents/skills/` (validator: `scripts/check_skill_packages.py`). Package hash = `cz_skills::package::package_sha256`: for every file in the package, sorted by relative path, SHA-256 absorbs the path, a `0x00` byte, the file length as 8 big-endian bytes and the file bytes; this table shows the first 16 hex. The same hashes (full 64 hex) are the compiled-in pin manifest `apps/desktop/src-tauri/skill-pins.json` that the desktop shell enforces through `Registry::load_pinned`. The hash column is generated, and CI-checked against both the packages and the pins, by `python3 -I scripts/skill_hashes.py --check`; after a reviewed package change run `--write` (a changed pin manifest is a change to the runtime trust anchor and needs the same review as the packages). The loader reads each package directory once (`cz_skills::package::PackageFiles`): the bytes that are validated are the bytes that are hashed. Only regular files and directories are accepted; a symlink, FIFO, socket or device, a name that is not UTF-8, a file over 1 MiB, a package over 8 MiB or 256 files, or nesting deeper than 6 directories refuses the package (`layout.io`), and `Registry::load_pinned` compares each package with its pin before parsing it (a changed or unpinned package is a hash mismatch, never loaded as a package; a symlinked package directory is refused). All packages are PROPOSED: runtime wiring and model evaluation are Stage 06/07.

| Code | Name | Family | Owner | Modes | Domains | Requested capabilities | Budget (tokens/seconds/tool calls) | Depends on | Status | Package hash |
|---|---|---|---|---|---|---|---|---|---|---|
| E01 | cz-spec-assurance | engineering | M01 | MAINTENANCE,REVIEW | SYSTEM | FILESYSTEM_READ | 8000/120s/0 | — | PROPOSED | fd27e328abd6534c |
| E02 | cz-skill-engineer | engineering | M11 | MAINTENANCE,REVIEW | SYSTEM | FILESYSTEM_READ | 8000/120s/0 | cz-spec-assurance | PROPOSED | 38bcd09c4dddf922 |
| E03 | cz-curriculum-compiler | engineering | M02 | MAINTENANCE,REVIEW | SYSTEM,LEARNING | FILESYSTEM_READ | 8000/180s/0 | — | PROPOSED | bb4ea5c3df512edf |
| E04 | cz-domain-architect | engineering | M01 | MAINTENANCE,REVIEW | SYSTEM | FILESYSTEM_READ | 8000/120s/0 | cz-spec-assurance | PROPOSED | 82eac169f8199a42 |
| E05 | cz-ui-accessibility | engineering | M01 | MAINTENANCE,REVIEW | SYSTEM | FILESYSTEM_READ | 8000/120s/0 | — | PROPOSED | 8233b63bec88f53e |
| E06 | cz-security-boundaries | engineering | M16 | MAINTENANCE,REVIEW | SYSTEM,SECURITY_SENSITIVE | FILESYSTEM_READ | 8000/180s/0 | cz-domain-architect | PROPOSED | 1ff5c8c03ee38fc1 |
| E07 | cz-data-integrity | engineering | M17 | MAINTENANCE,REVIEW | SYSTEM | FILESYSTEM_READ | 8000/180s/0 | — | PROPOSED | 05b7467dcadf5270 |
| E08 | cz-scheduling-engine | engineering | M03 | MAINTENANCE,REVIEW,EXECUTIVE | SYSTEM,LEARNING | FILESYSTEM_READ | 8000/120s/0 | — | PROPOSED | 117c6b57626f298a |
| E09 | cz-learning-data-model | engineering | M06 | MAINTENANCE,REVIEW | SYSTEM,LEARNING | FILESYSTEM_READ | 8000/120s/0 | — | PROPOSED | e8d66c7b683e482c |
| E10 | cz-model-runtime-engineer | engineering | M10 | MAINTENANCE,REVIEW | SYSTEM | FILESYSTEM_READ | 8000/180s/0 | — | PROPOSED | 3bec3844c9973c01 |
| E11 | cz-knowledge-engineer | engineering | M15 | MAINTENANCE,REVIEW,RESEARCH | SYSTEM,LEARNING | FILESYSTEM_READ | 8000/180s/0 | — | PROPOSED | 78c906bf1f4006cd |
| E12 | cz-mentor-evaluation | engineering | M13 | MAINTENANCE,REVIEW | SYSTEM,LEARNING | FILESYSTEM_READ | 8000/180s/0 | — | PROPOSED | 7191d130f9c15e9a |
| E13 | cz-adversarial-assurance | engineering | M16 | MAINTENANCE,REVIEW | SYSTEM,SECURITY_SENSITIVE | FILESYSTEM_READ | 8000/180s/0 | cz-security-boundaries | PROPOSED | 7c6da152aa759336 |
| E14 | cz-release-recovery | engineering | M17 | MAINTENANCE,REVIEW | SYSTEM | FILESYSTEM_READ | 8000/180s/0 | cz-data-integrity | PROPOSED | e3e51ffb95ce2c28 |
| K01 | cz-source-curation | knowledge | M15 | RESEARCH,REVIEW | LEARNING,SYSTEM | SKILL_INVOKE,MODEL_INFERENCE | 6000/90s/0 | — | PROPOSED | 28ca50c990cbb205 |
| K02 | cz-memory-reconciliation | knowledge | M09 | REVIEW,STUDY | LEARNING | SKILL_INVOKE,MODEL_INFERENCE | 6000/90s/0 | cz-competency-evidence | PROPOSED | 7e1c90aa1f078c55 |
| K03 | cz-ct9-knowledge-export | knowledge | M14 | REVIEW,EXECUTIVE | LEARNING,BUSINESS | SKILL_INVOKE,MODEL_INFERENCE | 6000/90s/0 | cz-source-curation | PROPOSED | 86e04f7294c95241 |
| L01 | cz-misconception-analysis | learning | M09 | STUDY,REVIEW | LEARNING | SKILL_INVOKE,MODEL_INFERENCE | 6000/90s/0 | cz-competency-evidence | PROPOSED | 99310902c69f4c8c |
| L02 | cz-competency-evidence | learning | M06 | STUDY,LAB,REVIEW | LEARNING | SKILL_INVOKE,MODEL_INFERENCE | 6000/90s/0 | — | PROPOSED | 291e2d881cd931fd |
| L03 | cz-retrieval-and-transfer | learning | M08 | STUDY,REVIEW | LEARNING | SKILL_INVOKE,MODEL_INFERENCE | 4000/60s/0 | — | PROPOSED | 85294985cc2c32e6 |
| L04 | cz-intervention-designer | learning | M12 | STUDY,REVIEW | LEARNING | SKILL_INVOKE,MODEL_INFERENCE | 6000/90s/0 | cz-prerequisite-diagnosis | PROPOSED | 95275d169b3d7726 |
| L05 | cz-learning-experiment | learning | M13 | REVIEW,EXECUTIVE | LEARNING | SKILL_INVOKE,MODEL_INFERENCE | 8000/120s/0 | cz-competency-evidence | PROPOSED | b78693b7c4c5bfd6 |
| L06 | cz-confidence-calibration | learning | M13 | REVIEW,STUDY | LEARNING | SKILL_INVOKE,MODEL_INFERENCE | 4000/60s/0 | — | PROPOSED | 8f2b34d0400fe5aa |
| P01 | cz-adaptive-agenda | performance | M03 | STUDY,EXECUTIVE,REVIEW | LEARNING,BUSINESS | SKILL_INVOKE,MODEL_INFERENCE | 6000/90s/0 | — | PROPOSED | ea4dbfa207a96523 |
| P02 | cz-performance-review | performance | M13 | REVIEW,EXECUTIVE | LEARNING,BUSINESS | SKILL_INVOKE,MODEL_INFERENCE | 8000/120s/0 | cz-competency-evidence | PROPOSED | 060b81629dead969 |
| P03 | cz-goal-decomposition | performance | M14 | EXECUTIVE | BUSINESS | SKILL_INVOKE,MODEL_INFERENCE | 6000/90s/0 | — | PROPOSED | e69554537e3dd99c |
| P04 | cz-execution-diagnosis | performance | M14 | EXECUTIVE,REVIEW | BUSINESS | SKILL_INVOKE,MODEL_INFERENCE | 6000/90s/0 | cz-goal-decomposition | PROPOSED | f128cfb624dbd3a3 |
| P05 | cz-decision-review | performance | M14 | EXECUTIVE,REVIEW | BUSINESS | SKILL_INVOKE,MODEL_INFERENCE | 6000/90s/0 | — | PROPOSED | 3f94264b025f6ba8 |
| P06 | cz-reflection-coaching | performance | M14 | REVIEW | PERSONAL | SKILL_INVOKE,MODEL_INFERENCE | 3000/45s/0 | — | PROPOSED | aff967ba1e54c0fa |
| T01 | cz-session-director | teaching | M12 | STUDY,LAB | LEARNING | SKILL_INVOKE,MODEL_INFERENCE | 4000/60s/0 | — | PROPOSED | 0d055ff8670544b5 |
| T02 | cz-prerequisite-diagnosis | teaching | M12 | STUDY,LAB,REVIEW | LEARNING | SKILL_INVOKE,MODEL_INFERENCE | 6000/90s/0 | cz-competency-evidence | PROPOSED | 2d62f8942d1d987c |
| T03 | cz-adaptive-instruction | teaching | M12 | STUDY,LAB | LEARNING | SKILL_INVOKE,MODEL_INFERENCE | 8000/120s/0 | cz-session-director | PROPOSED | e189a9daaf910e99 |
| T04 | cz-socratic-coaching | teaching | M12 | STUDY,LAB | LEARNING | SKILL_INVOKE,MODEL_INFERENCE | 4000/60s/0 | — | PROPOSED | ade8d20ab29f5bba |
| T05 | cz-laboratory-coach | teaching | M12 | LAB | LEARNING,SECURITY_SENSITIVE | SKILL_INVOKE,MODEL_INFERENCE | 6000/90s/0 | — | PROPOSED | 30f6de87da140254 |
| T06 | cz-progressive-hints | teaching | M12 | STUDY,LAB | LEARNING | SKILL_INVOKE,MODEL_INFERENCE | 3000/45s/0 | cz-socratic-coaching | PROPOSED | 2f7d761abacbac7d |
| T07 | cz-teachback-review | teaching | M12 | STUDY,LAB,REVIEW | LEARNING | SKILL_INVOKE,MODEL_INFERENCE | 6000/90s/0 | — | PROPOSED | 4e67bd2c1b5dd290 |
| T08 | cz-independent-examiner | teaching | M07 | EXAM,REVIEW | LEARNING | SKILL_INVOKE,MODEL_INFERENCE | 8000/180s/0 | — | PROPOSED | 6c0074ee35576a72 |

## Dependency waves (implementation order)

| Wave | Skills | Rationale |
|---|---|---|
| 1 | E01, E02, E03, E04, E05, E06, E07, E08, E09, E10, E11, E12, E13, E14 | engineering skills: build-time workflows the operator runs during Stages 00–02 |
| 2 | T01, T02, L02 | deterministic brief, diagnosis and evidence aggregation (Stage 03–05) |
| 3 | T03, T04, T05, T06, T07, L01, L03, L04 | classroom skills and remediation (Stage 07–09) |
| 4 | T08, L05, L06, P01, P02 | examiner, experiments, calibration, agenda, performance review (Stage 04/10) |
| 5 | P03, P04, P05, P06, K01, K02, K03 | executive and knowledge skills (Stage 11–12) |

## Knowledge packs

| Pack | Title | Competencies | Seed weeks |
|---|---|---|---|
| `agentic-mcp-supplychain` | Agentic AI, MCP authorization, tool misuse and AI supply chain | 8 | Weeks 10-11 |
| `detection-soc-hunting` | Detection engineering, SOC and threat hunting | 8 | Week 7 |
| `dfir-forensics-malware` | DFIR, forensic evidence and malware triage | 8 | Week 8 |
| `linux-python-systems` | Linux, Python and systems engineering | 8 | Week 1 |
| `llm-rag-security` | LLM applications, RAG, prompt injection and model evaluation | 8 | Week 9 |
| `networking-protocols-recon` | Networking, protocol analysis and scoped reconnaissance | 8 | Week 2 |
| `web-api-appsec` | Web, API and application security | 8 | Weeks 3-4 |
| `windows-identity-ad` | Windows, identity, Active Directory and access controls | 8 | Weeks 5-6 |
