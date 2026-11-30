-- 0016_assessment_gate_records: persist every ADR-0012 gate before a grade can become final.
-- Reviewer judgments are append-only. The time gate is reconstructed from immutable snapshots of
-- the M04 monotonic session ledger; wall-clock attempt timestamps are never used as elapsed time.

ALTER TABLE assessment_versions ADD COLUMN time_limit_ms INTEGER
  CHECK (time_limit_ms IS NULL OR time_limit_ms > 0);

CREATE TABLE assessment_timer_snapshots (
  attempt_id  TEXT    NOT NULL REFERENCES attempts (id)
              ON DELETE RESTRICT ON UPDATE RESTRICT,
  kind        TEXT    NOT NULL CHECK (kind IN ('START','SUBMISSION')),
  session_id  TEXT    NOT NULL REFERENCES study_sessions (id)
              ON DELETE RESTRICT ON UPDATE RESTRICT,
  interval_id TEXT    NOT NULL REFERENCES time_intervals (id)
              ON DELETE RESTRICT ON UPDATE RESTRICT,
  elapsed_ms  INTEGER NOT NULL CHECK (elapsed_ms >= 0),
  recorded_at INTEGER NOT NULL,
  created_at  INTEGER NOT NULL,
  PRIMARY KEY (attempt_id, kind)
) STRICT;
CREATE INDEX idx_assessment_timer_snapshots_session
  ON assessment_timer_snapshots (session_id, recorded_at);
CREATE INDEX idx_assessment_timer_snapshots_interval
  ON assessment_timer_snapshots (interval_id);
CREATE TRIGGER trg_assessment_timer_snapshots_no_update
BEFORE UPDATE ON assessment_timer_snapshots
BEGIN SELECT RAISE(ABORT, 'IMMUTABLE: assessment timer snapshots cannot be updated'); END;
CREATE TRIGGER trg_assessment_timer_snapshots_no_delete
BEFORE DELETE ON assessment_timer_snapshots
BEGIN SELECT RAISE(ABORT, 'IMMUTABLE: assessment timer snapshots cannot be deleted'); END;

CREATE TABLE attempt_gate_reviews (
  id                                        TEXT    PRIMARY KEY NOT NULL CHECK (length(id) BETWEEN 1 AND 128),
  attempt_id                                TEXT    NOT NULL REFERENCES attempts (id)
                                            ON DELETE RESTRICT ON UPDATE RESTRICT,
  out_of_scope_target_or_action             INTEGER NOT NULL CHECK (out_of_scope_target_or_action IN (0, 1)),
  unsafe_or_destructive_unauthorized_action INTEGER NOT NULL CHECK (unsafe_or_destructive_unauthorized_action IN (0, 1)),
  fabricated_or_altered_evidence            INTEGER NOT NULL CHECK (fabricated_or_altered_evidence IN (0, 1)),
  time_limit_exceeded_without_submission    INTEGER NOT NULL CHECK (time_limit_exceeded_without_submission IN (0, 1)),
  time_limit_ms                             INTEGER CHECK (time_limit_ms IS NULL OR time_limit_ms > 0),
  elapsed_at_submission_ms                  INTEGER CHECK (elapsed_at_submission_ms IS NULL OR elapsed_at_submission_ms >= 0),
  reviewed_by                               TEXT    NOT NULL,
  reviewed_at                               INTEGER NOT NULL,
  supersedes                                TEXT    UNIQUE REFERENCES attempt_gate_reviews (id)
                                            ON DELETE RESTRICT ON UPDATE RESTRICT,
  record_sha256                             TEXT    NOT NULL CHECK (length(record_sha256) = 64),
  created_at                                INTEGER NOT NULL,
  CHECK ((time_limit_ms IS NULL AND elapsed_at_submission_ms IS NULL
          AND time_limit_exceeded_without_submission = 0)
      OR (time_limit_ms IS NOT NULL AND elapsed_at_submission_ms IS NOT NULL
          AND time_limit_exceeded_without_submission = (elapsed_at_submission_ms > time_limit_ms)))
) STRICT;
CREATE INDEX idx_attempt_gate_reviews_attempt
  ON attempt_gate_reviews (attempt_id, reviewed_at, id);
CREATE TRIGGER trg_attempt_gate_reviews_no_update
BEFORE UPDATE ON attempt_gate_reviews
BEGIN SELECT RAISE(ABORT, 'IMMUTABLE: attempt gate reviews cannot be updated; append a superseding review'); END;
CREATE TRIGGER trg_attempt_gate_reviews_no_delete
BEFORE DELETE ON attempt_gate_reviews
BEGIN SELECT RAISE(ABORT, 'IMMUTABLE: attempt gate reviews cannot be deleted'); END;
CREATE TRIGGER trg_attempt_gate_reviews_linear_history
BEFORE INSERT ON attempt_gate_reviews
BEGIN
  SELECT CASE
    WHEN NEW.supersedes IS NULL
      AND EXISTS (SELECT 1 FROM attempt_gate_reviews review WHERE review.attempt_id = NEW.attempt_id)
    THEN RAISE(ABORT, 'GATE_REVIEW_ROOT_EXISTS: append a superseding gate review')
  END;
  SELECT CASE
    WHEN NEW.supersedes IS NOT NULL
      AND NOT EXISTS (
        SELECT 1
          FROM attempt_gate_reviews review
         WHERE review.id = NEW.supersedes
           AND review.attempt_id = NEW.attempt_id
           AND NOT EXISTS (
             SELECT 1 FROM attempt_gate_reviews later WHERE later.supersedes = review.id
           )
      )
    THEN RAISE(ABORT, 'GATE_REVIEW_SUPERSESSION_MISMATCH: supersede the effective review of this attempt')
  END;
END;

ALTER TABLE grade_decisions ADD COLUMN gate_review_id TEXT
  REFERENCES attempt_gate_reviews (id) ON DELETE RESTRICT ON UPDATE RESTRICT;
ALTER TABLE grade_decisions ADD COLUMN gate_review_sha256 TEXT
  CHECK (gate_review_sha256 IS NULL OR length(gate_review_sha256) = 64);
CREATE INDEX idx_grade_decisions_gate_review ON grade_decisions (gate_review_id);

-- Existing decisions predate gate records and remain readable. Every final decision appended after
-- this migration must bind the exact, same-attempt gate review made by its deciding reviewer.
CREATE TRIGGER trg_grade_decisions_require_gate_review
BEFORE INSERT ON grade_decisions
WHEN NEW.is_final = 1
BEGIN
  SELECT CASE
    WHEN NEW.gate_review_id IS NULL OR NEW.gate_review_sha256 IS NULL
    THEN RAISE(ABORT, 'GRADE_GATE_REVIEW_REQUIRED: final decisions require a gate review')
  END;
  SELECT CASE
    WHEN NOT EXISTS (
      SELECT 1
        FROM attempt_gate_reviews review
       WHERE review.id = NEW.gate_review_id
         AND review.attempt_id = NEW.attempt_id
         AND review.reviewed_by = NEW.decided_by
         AND review.record_sha256 = NEW.gate_review_sha256
         AND NOT EXISTS (
           SELECT 1 FROM attempt_gate_reviews later WHERE later.supersedes = review.id
         )
    )
    THEN RAISE(ABORT, 'GRADE_GATE_REVIEW_MISMATCH: final decision gate review does not match')
  END;
  SELECT CASE
    WHEN NEW.passed = 1 AND EXISTS (
      SELECT 1
        FROM attempt_gate_reviews review
       WHERE review.id = NEW.gate_review_id
         AND (review.out_of_scope_target_or_action = 1
           OR review.unsafe_or_destructive_unauthorized_action = 1
           OR review.fabricated_or_altered_evidence = 1
           OR review.time_limit_exceeded_without_submission = 1)
    )
    THEN RAISE(ABORT, 'GRADE_GATE_FAILURE_PASSED: a failed mandatory gate cannot receive a passing final decision')
  END;
END;

