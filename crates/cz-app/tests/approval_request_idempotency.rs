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
    let conflict = h.call_with("deletion.request", changed, &opts).unwrap_err();
    assert_eq!(conflict.category, ErrorCategory::Conflict);
    assert_eq!(conflict.code, "idempotency.key_reused");
    let after_conflict = ledger_counts(&h);
    assert_eq!(after_conflict.0, after_first.0, "no approval was added");
    assert_eq!(after_conflict.1, after_first.1, "policy was not evaluated");
    assert_eq!(
        after_conflict.2,
        after_first.2 + 1,
        "the conflict was audited"
    );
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

    let final_replay = h.call_with("deletion.request", payload, &approved).unwrap();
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
        .call_with(
            "notes.create",
            payload.clone(),
            &Opts::key("create-duplicate"),
        )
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

#[test]
fn saturation_survives_restart_preserves_replays_and_allows_decisions() {
    let mut h = Harness::new();
    let mut ids = Vec::new();
    let protected = |i: usize| {
        json!({
            "title": format!("private-{i}"), "body_markdown": "b",
            "classification":"PRIVATE", "domain":"SECURITY_SENSITIVE"
        })
    };
    for i in 0..cz_storage::approvals_store::MAX_ACTOR_OPEN_APPROVALS {
        let refusal = h.call("notes.create", protected(i)).unwrap_err();
        ids.push(refusal.approval_id.unwrap());
    }
    h.restart();
    let before = ledger_counts(&h);
    for _ in 0..2 {
        let rejected = h.call("notes.create", protected(999)).unwrap_err();
        assert_eq!(rejected.code, "approval.queue_full");
        assert!(rejected.approval_id.is_none());
    }
    let replay = h.call("notes.create", protected(0)).unwrap_err();
    assert_eq!(replay.approval_id, Some(ids[0].clone()));
    assert_eq!(ledger_counts(&h), before);
    h.decide(ids[0].as_str(), "REJECT");
    assert!(h
        .call("notes.create", protected(999))
        .unwrap_err()
        .approval_id
        .is_some());
}

#[test]
fn pagination_is_stable_for_equal_times_and_filters_before_limiting() {
    let mut h = Harness::new();
    let mut ids = Vec::new();
    for i in 0..4 {
        let result = h
            .call(
                "notes.create",
                json!({
                    "title":format!("private-{i}"),"body_markdown":"b",
                    "classification":"PRIVATE","domain":"SECURITY_SENSITIVE"
                }),
            )
            .unwrap_err();
        ids.push(result.approval_id.unwrap().as_str().to_owned());
    }
    ids.sort_by(|a, b| b.cmp(a));
    h.decide(&ids[1], "REJECT");
    let pages = |h: &mut Harness, request: serde_json::Value| {
        h.call("approvals.list", request).unwrap()["result"].clone()
    };
    let first = pages(&mut h, json!({"state":"PENDING","limit":2}));
    assert_eq!(first["approvals"][0]["approval_id"], ids[0]);
    assert_eq!(first["approvals"][1]["approval_id"], ids[2]);
    assert_eq!(first["next_cursor"], ids[2]);
    let next = pages(&mut h, json!({"state":"PENDING","limit":2,"cursor":ids[2]}));
    assert_eq!(next["approvals"].as_array().unwrap().len(), 1);
    assert_eq!(next["approvals"][0]["approval_id"], ids[3]);
    assert!(next.get("next_cursor").is_none());
    assert!(
        pages(&mut h, json!({"state":"PENDING","approval_id":ids[1]}))["approvals"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        pages(&mut h, json!({"approval_id":ids[1]}))["approvals"][0]["state"],
        "REJECTED"
    );
    assert!(h.call("approvals.list", json!({"limit":101})).is_err());
    assert!(h
        .call("approvals.list", json!({"cursor":"unknown"}))
        .is_err());
    h.advance(7 * 86_400_000);
    assert!(pages(&mut h, json!({"state":"PENDING"}))["approvals"]
        .as_array()
        .unwrap()
        .is_empty());
    assert_eq!(
        pages(&mut h, json!({"state":"EXPIRED"}))["approvals"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
}

#[test]
fn admission_counts_global_open_and_rolling_terminal_evidence() {
    use cz_domain::{ActorId, UtcMillis};
    use cz_storage::approvals_store::has_admission_capacity;
    let mut h = Harness::new();
    let now = h.now();
    let other = ActorId::parse("other").unwrap();
    h.call("notes.create", json!({
        "title":"private", "body_markdown":"b", "classification":"PRIVATE","domain":"SECURITY_SENSITIVE"
    })).unwrap_err();
    // Fixed synthetic row counts exercise public constants, independently of IPC timing.
    let seed = |start: usize, end: usize, groups: usize, state: &str| {
        h.conn().execute(
            "WITH RECURSIVE nums(n) AS (VALUES(?1) UNION ALL SELECT n+1 FROM nums WHERE n<?2)
             INSERT INTO approval_requests(id,operation_json,action,parameters_sha256,resource_kind,resource_id,
             scope_domain,scope_mode,required_capability,state,requested_by,requested_at,expires_at,revision,created_at,updated_at)
             SELECT 'synthetic-'||n, r.operation_json, r.action, r.parameters_sha256, r.resource_kind,r.resource_id,
             r.scope_domain,r.scope_mode,r.required_capability,?4,'fixture-'||(n%?3),r.requested_at,r.expires_at,1,r.created_at,r.updated_at
             FROM nums CROSS JOIN (SELECT * FROM approval_requests WHERE requested_by='operator-1' LIMIT 1) r",
            rusqlite::params![start as i64, end as i64, groups as i64, state],
        ).unwrap();
    };
    seed(1, 255, 16, "PENDING");
    assert!(!has_admission_capacity(h.conn(), &other, now).unwrap());
    h.conn()
        .execute(
            "UPDATE approval_requests SET state='REJECTED' WHERE id LIKE 'synthetic-%'",
            [],
        )
        .unwrap();
    assert!(has_admission_capacity(h.conn(), &other, now).unwrap());
    // Actor fixture-0 already owns 15 rows from 1..=255, all within this day.
    seed(256, 368, 1, "REJECTED");
    assert!(!has_admission_capacity(h.conn(), &ActorId::parse("fixture-0").unwrap(), now).unwrap());
    assert!(has_admission_capacity(h.conn(), &other, now).unwrap());
    seed(369, 511, 16, "REJECTED");
    assert!(!has_admission_capacity(h.conn(), &other, now).unwrap());
    assert!(has_admission_capacity(
        h.conn(),
        &other,
        UtcMillis::from_millis(now.as_millis() + 86_400_000)
    )
    .unwrap());
}
