#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Approval-required refusals are provisional idempotency outcomes. Repeating the same protected
//! command must return its existing approval without growing any persistent ledger; after the
//! operator approves it, the same key remains the legitimate continuation and final replay key.

mod common;

use common::*;
use cz_domain::ErrorCategory;
use serde_json::json;

fn count(h: &Harness, table: &str) -> i64 {
    h.conn()
        .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))
        .unwrap()
}

fn ledger_counts(h: &Harness) -> (i64, i64, i64, i64) {
    (
        count(h, "approval_requests"),
        count(h, "policy_decisions"),
        count(h, "audit_metadata"),
        count(h, "idempotency_records"),
    )
}

#[test]
fn identical_protected_retries_reuse_one_persistent_refusal() {
    let mut h = Harness::new();
    let note = h
        .call(
            "notes.create",
            json!({ "title": "t", "body_markdown": "b", "classification": "PRIVATE", "domain": "LEARNING" }),
        )
        .unwrap()["result"]["note_id"]
        .as_str()
        .unwrap()
        .to_string();
    let payload = json!({ "resource": { "kind": "NOTE", "id": note }, "reason": "erase" });
    let opts = Opts::key("protected-once");

    let first = h
        .call_with("deletion.request", payload.clone(), &opts)
        .unwrap_err();
    assert_eq!(first.category, ErrorCategory::ApprovalRequired);
    let approval = first.approval_id.clone().unwrap();
    let after_first = ledger_counts(&h);

    let replay = h
        .call_with("deletion.request", payload.clone(), &opts)
        .unwrap_err();
    assert_eq!(replay.category, ErrorCategory::ApprovalRequired);
    assert_eq!(replay.code, first.code);
    assert_eq!(replay.details, first.details);
    assert_eq!(replay.approval_id, Some(approval.clone()));
    assert_eq!(
        ledger_counts(&h),
        after_first,
        "a refusal replay must write no approval, policy, audit or idempotency row"
    );

    let other_key = h
        .call_with(
            "deletion.request",
            payload.clone(),
            &Opts::key("same-intent-other-key"),
        )
        .unwrap_err();
    assert_eq!(other_key.category, ErrorCategory::ApprovalRequired);
    assert_eq!(other_key.approval_id, Some(approval.clone()));
    assert_eq!(
        ledger_counts(&h),
        after_first,
        "the same pending intent under another key must not grow any ledger"
    );

    let changed = json!({ "resource": { "kind": "NOTE", "id": note }, "reason": "other" });
    let conflict = h
        .call_with("deletion.request", changed, &opts)
        .unwrap_err();
    assert_eq!(conflict.category, ErrorCategory::Conflict);
    assert_eq!(conflict.code, "idempotency.key_reused");
    let after_conflict = ledger_counts(&h);
    assert_eq!(after_conflict.0, after_first.0, "no approval was added");
    assert_eq!(after_conflict.1, after_first.1, "policy was not evaluated");
    assert_eq!(after_conflict.2, after_first.2 + 1, "the conflict was audited");
    assert_eq!(
        after_conflict.3, after_first.3,
        "the stored outcome was unchanged"
    );

    let distinct = h
        .call_with(
            "deletion.request",
            json!({ "resource": { "kind": "NOTE", "id": note }, "reason": "distinct intent" }),
            &Opts::key("distinct-intent"),
        )
        .unwrap_err();
    assert_eq!(distinct.category, ErrorCategory::ApprovalRequired);
    assert_ne!(distinct.approval_id, Some(approval.clone()));
    assert_eq!(
        count(&h, "approval_requests"),
        after_first.0 + 1,
        "a distinct payload keeps its own approval request"
    );

    h.decide(approval.as_str(), "APPROVE");
    let approved = Opts {
        approval_id: Some(approval.as_str().to_string()),
        idempotency_key: Some("protected-once".to_string()),
        ..Opts::default()
    };
    let applied = h
        .call_with("deletion.request", payload.clone(), &approved)
        .unwrap();
    assert_eq!(applied["result"]["state"], "APPLIED");
    assert_eq!(applied["replayed"], false);
    let after_apply = ledger_counts(&h);

    let final_replay = h
        .call_with("deletion.request", payload, &approved)
        .unwrap();
    assert_eq!(final_replay["result"]["state"], "APPLIED");
    assert_eq!(final_replay["replayed"], true);
    assert_eq!(ledger_counts(&h), after_apply);
}

#[test]
fn restart_hydrates_only_open_approvals_and_terminal_ids_still_fail_closed() {
    let mut h = Harness::new();
    let note = h
        .call(
            "notes.create",
            json!({ "title": "t", "body_markdown": "b", "classification": "PRIVATE", "domain": "LEARNING" }),
        )
        .unwrap()["result"]["note_id"]
        .as_str()
        .unwrap()
        .to_string();
    let payload = json!({ "resource": { "kind": "NOTE", "id": note }, "reason": "erase" });
    let refused = h
        .call_with(
            "deletion.request",
            payload.clone(),
            &Opts::key("terminal-request"),
        )
        .unwrap_err();
    let approval = refused.approval_id.unwrap();
    h.decide(approval.as_str(), "REJECT");

    h.restart();
    assert!(
        h.ctx().approvals().get(&approval).is_none(),
        "terminal history is not hydrated at startup"
    );
    let listed = h
        .call("approvals.list", json!({ "state": "REJECTED" }))
        .unwrap();
    assert!(listed["result"]["approvals"]
        .as_array()
        .unwrap()
        .iter()
        .any(|row| row["approval_id"] == approval.as_str()));

    let terminal = h
        .call_with(
            "deletion.request",
            payload,
            &Opts::approval(approval.as_str()),
        )
        .unwrap_err();
    assert_eq!(terminal.code, "approval.not_approved");
    assert_eq!(
        h.ctx().approvals().get(&approval).map(|r| r.state),
        Some(cz_domain::ApprovalState::Rejected),
        "a presented terminal id is loaded on demand and remains unusable"
    );
}

#[test]
fn identical_protected_creates_reuse_the_first_generated_resource() {
    let mut h = Harness::new();
    let payload = json!({
        "title": "lab",
        "body_markdown": "protected",
        "classification": "PRIVATE",
        "domain": "SECURITY_SENSITIVE"
    });
    let first = h
        .call_with("notes.create", payload.clone(), &Opts::key("create-first"))
        .unwrap_err();
    let approval = first.approval_id.unwrap();
    let bound = cz_storage::approvals_store::get_request(h.conn(), &approval)
        .unwrap()
        .unwrap()
        .operation
        .resource
        .id;
    let after_first = ledger_counts(&h);

    let duplicate = h
        .call_with("notes.create", payload.clone(), &Opts::key("create-duplicate"))
        .unwrap_err();
    assert_eq!(duplicate.category, ErrorCategory::ApprovalRequired);
    assert_eq!(duplicate.approval_id, Some(approval.clone()));
    assert_eq!(ledger_counts(&h), after_first);

    h.decide(approval.as_str(), "APPROVE");
    let created = h
        .call_with(
            "notes.create",
            payload,
            &Opts {
                approval_id: Some(approval.as_str().to_string()),
                idempotency_key: Some("create-duplicate".to_string()),
                ..Opts::default()
            },
        )
        .unwrap();
    assert_eq!(created["result"]["note_id"], bound);
}
