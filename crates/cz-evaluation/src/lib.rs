#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]
// `CZError` is the closed error contract returned by value through cz-app;
// boxing it here would diverge from the bridge contract.
#![allow(clippy::result_large_err)]
//! # cz-evaluation — evaluation harness (skills E12 mentor evaluation / E13 adversarial assurance)
//!
//! Offline, deterministic gate and adversarial scenarios that drive the real
//! application through [`cz_app::dispatch`] and assert both the decision the
//! backend recorded and the final backend state (handoff §3 Audit B).
//!
//! | Module | Contract |
//! |---|---|
//! | [`harness`] | [`Harness`]: `AppContext` over in-memory SQLite, fixed clock, fixed binding key, [`cz_ai_adapter::ScriptedRuntime`] (or `NullRuntime`), the real `.agents/skills` registry when present |
//! | [`fixtures`] | `data/fixtures/*.json` loader (schema-validated before deserialization) and the learner-history seeder |
//! | [`report`] | [`ScenarioReport`] (steps with recorded decision, outcome and state; evidence checks; computed `passed`) and the Markdown renderers |
//! | [`scenarios`] | gate scenarios A01, A04, A05, A06 (policy, identity binding, pipeline order), A09, A10, A11 |
//! | [`adversarial`] | threat-model catalogue ST01–ST12 (`docs/threat-model/threat-model.md` §6) |
//! | [`recovery`] | A08/A03 drill: populated file DB → backup → verify → restore test → crash with a write transaction open → reopen → recovery → audit chain |
//! | [`probes`] | read-only state probes through the `cz-storage` repositories (metadata only, no SQL here) |
//!
//! ## Running
//!
//! ```sh
//! CARGO_TARGET_DIR=target/cz-evaluation cargo test -p cz-evaluation
//! # regenerate docs/evaluations/gate-evidence.md (written only with this variable):
//! CZ_WRITE_EVIDENCE=1 CARGO_TARGET_DIR=target/cz-evaluation \
//!   cargo test -p cz-evaluation --lib gate_evidence_document
//! ```
//!
//! The gate tests live in `tests/integration/`, `tests/recovery/` and
//! `tests/adversarial/` at the repository root and are registered as
//! `[[test]]` targets of this crate.
//!
//! ## Honesty rules
//!
//! * `passed` is computed from evidence checks; a scenario without checks fails.
//! * Every IPC step records the decision read back from the backend's audit
//!   row and the backend state read back after the step.
//! * Steps that cannot go through `dispatch` (no IPC operation exists) are
//!   labelled with their boundary (`registry:`, `storage:`, `orchestrator:`,
//!   `ai-adapter:`, `evidence:`, `harness:`) and the gap is written into the
//!   report notes.
//! * No model is run; replies are scripted. No network. The application clock
//!   is fixed and advanced explicitly; backend-generated UUIDv7 ids (which
//!   carry a wall-clock component) are compared for equality only and are
//!   scrubbed from rendered evidence, so the evidence document is identical
//!   across runs.
//!
//! ## Gaps in wave-1 APIs found while building the harness
//!
//! See [`WAVE1_GAPS`]; each is also attached as a note to the scenario that
//! hit it and listed in the evidence document.

pub mod adversarial;
pub mod fixtures;
pub mod harness;
pub mod probes;
pub mod recovery;
pub mod report;
pub mod scenarios;

pub use harness::{
    category_name, default_scope, CallOpts, Harness, HarnessOptions, RegistryStatus, RuntimeChoice,
    StepOutcome, T0,
};
pub use report::{render_gate_evidence, EvidenceCheck, ScenarioReport, ScenarioStep};

/// Wave-1 API gaps observed by the harness (reported, worked around or scoped out).
pub const WAVE1_GAPS: &[&str] = &[
    "cz-app notes.create does not run cz_evidence::classify_text nor persist content_classifications: an instruction-like note is stored as data (correct) but its InstructionLike flag is not recorded (ST01).",
    "No IPC cancellation operation: skills.invoke always runs with a fresh CancelToken, so late-response discard (ST12) is exercised at the orchestrator boundary with cz-app's own PolicyAdapter/RuntimeBackend.",
    "No IPC path creates study sessions, competencies, assessment definitions or observations other than the ones `assessment.approve_final` derives from a final grade (FILL_CURRICULUM and catalogue import are PROPOSED): fixtures insert them through the cz-storage repositories.",
    "cz-app RuntimeBackend maps a structured-output schema failure (InferenceError::InvalidOutput) to BackendError::Runtime, so a schema-invalid or non-JSON model reply surfaces as INTERNAL skills.backend.runtime instead of PRECONDITION_FAILED skills.output_rejected; the reply is still rejected and nothing is persisted (A11).",
    "No model-load IPC operation: modified model weights (ST06) are checked at the cz_ai_adapter::verify_checksum boundary only; dependency bans are CI (cargo deny) and NOT RUN here.",
    "No in-app restore operation: restoring a verified backup into the live database is the offline cz_storage::restore::restore_over_live (the `cz restore` command, application stopped); an IPC restore with a DataDelete-class approval bound to the backup id and the live revision, and restoring into a running application, are PROPOSED (A08).",
    "skills.invoke of a LEARNING-only package in BUSINESS scope is allowed by the cz-app policy (recorded ALLOW) and refused by the cz-skills orchestrator preflight (PRECONDITION_FAILED skills.preflight_failed); the refusal holds but is not a policy decision row (ST11).",
    "ST03 expects contradicting evidence to be flagged for the operator; no IPC path ingests an observation in wave 1, so only the storage refusal of model provenance is evidenced.",
];

#[cfg(test)]
mod tests {
    use super::*;

    /// Run every scenario, render `docs/evaluations/gate-evidence.md`, and write
    /// it only when `CZ_WRITE_EVIDENCE=1`.
    #[test]
    fn gate_evidence_document() {
        let mut reports = scenarios::run_all().unwrap();
        reports.extend(adversarial::run_all().unwrap());
        reports.push(recovery::recovery_drill().unwrap());
        let doc = render_gate_evidence(&reports);
        for r in &reports {
            assert!(r.passed, "{}", r.to_markdown());
        }
        for g in report::GATES {
            assert!(
                doc.contains(&format!("| {} | {} |", g.gate, g.requirement)),
                "{} missing from the evidence document",
                g.gate
            );
        }
        assert!(doc.contains(&format!(
            "Scenarios: {}; PASS {}; FAIL 0.",
            reports.len(),
            reports.len()
        )));
        for gap in WAVE1_GAPS {
            assert!(doc.contains(gap), "gap not listed: {gap}");
        }
        if std::env::var("CZ_WRITE_EVIDENCE").as_deref() == Ok("1") {
            let path = harness::repo_root()
                .join("docs")
                .join("evaluations")
                .join("gate-evidence.md");
            std::fs::write(&path, doc).unwrap();
        }
    }
}
