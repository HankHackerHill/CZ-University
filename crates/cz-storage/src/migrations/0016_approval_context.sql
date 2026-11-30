-- 0016_approval_context: immutable backend-derived context for approvals of records that do not
-- exist yet. The context carries the operation digest beside staged content, so native
-- confirmation and the eventual mutation can read the same bytes.

ALTER TABLE approval_requests
  ADD COLUMN context_json TEXT CHECK (context_json IS NULL OR json_valid(context_json));

CREATE TRIGGER trg_approval_requests_context_no_update
BEFORE UPDATE OF context_json ON approval_requests
BEGIN
  SELECT RAISE(ABORT, 'IMMUTABLE: approval request context cannot be updated');
END;
