-- Keep future preview material only while the approval can use it. The immutable
-- request still carries its keyed operation digest and every binding/decision field.
CREATE TABLE approval_staging (
  approval_id TEXT PRIMARY KEY NOT NULL REFERENCES approval_requests (id) ON DELETE RESTRICT,
  context_json TEXT NOT NULL CHECK (json_valid(context_json))
) STRICT;

CREATE TRIGGER trg_approval_staging_insert BEFORE INSERT ON approval_staging
WHEN NOT EXISTS (SELECT 1 FROM approval_requests WHERE id = NEW.approval_id AND state = 'PENDING' AND context_json IS NULL)
  OR EXISTS (SELECT 1 FROM approval_staging WHERE approval_id = NEW.approval_id)
BEGIN SELECT RAISE(ABORT, 'IMMUTABLE: cannot replace or attach this approval preview'); END;

CREATE TRIGGER trg_approval_staging_no_update BEFORE UPDATE ON approval_staging
BEGIN SELECT RAISE(ABORT, 'IMMUTABLE: approval preview cannot be updated'); END;

CREATE TRIGGER trg_approval_staging_no_early_delete BEFORE DELETE ON approval_staging
WHEN EXISTS (SELECT 1 FROM approval_requests WHERE id = OLD.approval_id AND state IN ('PENDING','APPROVED'))
BEGIN SELECT RAISE(ABORT, 'IMMUTABLE: active approval preview cannot be removed'); END;

CREATE TRIGGER trg_approval_staging_release AFTER UPDATE OF state ON approval_requests
WHEN NEW.state IN ('EXPIRED','REJECTED','CONSUMED','REVOKED')
BEGIN DELETE FROM approval_staging WHERE approval_id = NEW.id; END;

CREATE INDEX idx_approval_page ON approval_requests (requested_at, id);
CREATE INDEX idx_approval_actor_recent ON approval_requests (requested_by, requested_at);
CREATE INDEX idx_approval_actor_open ON approval_requests (requested_by, state, expires_at);
CREATE INDEX idx_approval_state_page ON approval_requests (state, requested_at, id);
