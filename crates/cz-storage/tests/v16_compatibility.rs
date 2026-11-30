#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Recovery must accept both v16 histories, preserve the original ledger and data,
//! and reject unrelated layouts or checksums before making a forward migration.

use cz_domain::UtcMillis;
use cz_storage::migrations::{verify_schema, Migrator, CURRENT_SCHEMA_VERSION};
use rusqlite::{params, Connection};

const APPROVAL_SQL: &str = include_str!("../src/migrations/0016_approval_context.sql");
const GATE_SQL: &str = include_str!("../src/migrations/0016_assessment_gate_records.sql");
// Historical SQL digests at main 5aac78d and assessment branch 49c7995.
const APPROVAL_SHA: &str = "5fd2b0c2bc1dd01821425f69634ac235ee354efe358a2d39f11f81641bc537f0";
const GATE_SHA: &str = "0e47e1c716969a4ca30db37c6def739f689024b7e90637b415849036f8ff3014";

fn v16(sql: &str, recorded_name: &str, recorded_sha: &str) -> (Connection, Migrator) {
    let mut conn = Connection::open_in_memory().unwrap();
    conn.pragma_update(None, "foreign_keys", true).unwrap();
    let migrator = Migrator::new("new-build", UtcMillis::from_millis(123));
    migrator.migrate_up_to(&mut conn, 15).unwrap();
    conn.execute_batch(sql).unwrap();
    conn.execute(
        "INSERT INTO schema_migrations (version, name, sha256, applied_at, app_version)
         VALUES (16, ?1, ?2, 100, 'old-build')",
        params![recorded_name, recorded_sha],
    )
    .unwrap();
    conn.execute_batch(
        "INSERT INTO app_settings (key, value_json, data_domain, classification, revision, created_at, updated_at)
         VALUES ('v16.marker','true','SYSTEM','INTERNAL',1,100,100)",
    )
    .unwrap();
    (conn, migrator)
}

#[test]
fn both_v16_histories_upgrade_without_rewriting_data_or_the_ledger() {
    for (sql, name, sha, next) in [
        (
            APPROVAL_SQL,
            "0016_approval_context",
            APPROVAL_SHA,
            "0017_assessment_gate_records",
        ),
        (
            GATE_SQL,
            "0016_assessment_gate_records",
            GATE_SHA,
            "0017_approval_context",
        ),
    ] {
        let (mut conn, migrator) = v16(sql, name, sha);
        let history = Migrator::applied(&conn).unwrap();
        assert!(verify_schema(&conn).unwrap().ok(), "{name}");
        assert!(migrator.ensure_checksums(&conn).unwrap().ok);
        assert_eq!(
            Migrator::pending(&conn).unwrap(),
            (17..=CURRENT_SCHEMA_VERSION).collect::<Vec<_>>()
        );
        let report = migrator.migrate(&mut conn).unwrap();
        assert_eq!(report.applied[0].name, next);
        assert_eq!(report.schema_version_after, CURRENT_SCHEMA_VERSION);
        assert!(verify_schema(&conn).unwrap().ok(), "{name}");
        assert!(migrator.ensure_checksums(&conn).unwrap().ok);
        assert_eq!(&Migrator::applied(&conn).unwrap()[..16], history.as_slice());
        let marker: String = conn
            .query_row(
                "SELECT value_json FROM app_settings WHERE key='v16.marker'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(marker, "true");
        assert!(migrator.migrate(&mut conn).unwrap().applied.is_empty());
    }
}

#[test]
fn only_known_v16_name_checksum_pairs_and_their_actual_schema_are_accepted() {
    for (name, sha) in [
        ("0016_unknown", GATE_SHA),
        ("0016_approval_context", GATE_SHA),
        ("0016_assessment_gate_records", APPROVAL_SHA),
    ] {
        let (mut conn, migrator) = v16(GATE_SQL, name, sha);
        assert!(migrator.migrate(&mut conn).is_err(), "{name}");
        assert_eq!(Migrator::schema_version(&conn).unwrap(), 16);
    }
    // A valid legacy ledger does not relax snapshot/recovery schema verification.
    let (conn, _) = v16(APPROVAL_SQL, "0016_assessment_gate_records", GATE_SHA);
    assert!(!verify_schema(&conn).unwrap().ok());
}
