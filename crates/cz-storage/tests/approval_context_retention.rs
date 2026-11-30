#![allow(clippy::unwrap_used)]
//! A v16 legacy preview is immutable evidence even after the staging change.
use cz_domain::{ApprovalId, UtcMillis};
use cz_storage::{approvals_store, migrations::Migrator};
use rusqlite::{params, Connection};
use serde_json::json;

#[test]
fn actual_v16_open_and_terminal_context_remains_readable_immutable_and_outside_new_staging() {
    let mut conn = Connection::open_in_memory().unwrap();
    let migrator = Migrator::new("test", UtcMillis::from_millis(123));
    migrator.migrate_up_to(&mut conn, 16).unwrap();
    let digest = "a".repeat(64);
    let operation =
        json!({"action":"IMPORT","resource":{"kind":"CURRICULUM_VERSION","id":"fixture"},
        "scope":{"domain":"LEARNING","mode":"STUDY"},"parameters_sha256":digest})
        .to_string();
    let context =
        json!({"parameters_sha256":digest,"value":{"marker":"legacy fixture"}}).to_string();
    for (id, state) in [("old-open", "PENDING"), ("old-terminal", "REJECTED")] {
        conn.execute("INSERT INTO approval_requests
            (id,operation_json,action,parameters_sha256,resource_kind,resource_id,scope_domain,scope_mode,state,requested_by,
             requested_at,expires_at,revision,created_at,updated_at,context_json)
             VALUES (?1,?2,'IMPORT',?3,'CURRICULUM_VERSION','fixture','LEARNING','STUDY',?4,'operator',1,50,1,1,1,?5)",
             params![id,operation,digest,state,context]).unwrap();
    }
    let check = |conn: &Connection, id: &str| {
        let id = ApprovalId::parse(id).unwrap();
        let row = approvals_store::get_request(conn, &id).unwrap().unwrap();
        assert_eq!(row.context.unwrap().value["marker"], "legacy fixture");
        let metadata = approvals_store::get_request_metadata(conn, &id)
            .unwrap()
            .unwrap();
        assert!(metadata.context.is_none());
    };
    check(&conn, "old-open");
    migrator.migrate(&mut conn).unwrap();
    conn.execute(
        "UPDATE approval_requests SET state='EXPIRED' WHERE id='old-open'",
        [],
    )
    .unwrap();
    for id in ["old-open", "old-terminal"] {
        check(&conn, id);
        let bytes: String = conn
            .query_row(
                "SELECT context_json FROM approval_requests WHERE id=?1",
                [id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(bytes, context);
        assert!(conn
            .execute(
                "UPDATE approval_requests SET context_json=NULL WHERE id=?1",
                [id]
            )
            .is_err());
    }
    let staged: i64 = conn
        .query_row("SELECT count(*) FROM approval_staging", [], |r| r.get(0))
        .unwrap();
    assert_eq!(staged, 0);
}
