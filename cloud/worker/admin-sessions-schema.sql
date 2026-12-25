-- Optional private-console session registry. Apply ONLY to an isolated QA D1
-- after supporters-schema.sql. This migration grants no identity or key.
CREATE TABLE IF NOT EXISTS support_admin_sessions (
  id TEXT PRIMARY KEY,
  scope TEXT NOT NULL CHECK(scope='supporters-read'),
  issued_at INTEGER NOT NULL,
  expires_at INTEGER NOT NULL CHECK(expires_at>issued_at AND expires_at-issued_at<=120),
  opened_at INTEGER NOT NULL,
  revoked_at INTEGER,
  CHECK (revoked_at IS NULL OR revoked_at>=opened_at)
);
CREATE INDEX IF NOT EXISTS support_admin_sessions_expiry ON support_admin_sessions(expires_at);
CREATE TRIGGER IF NOT EXISTS support_admin_session_opened
AFTER INSERT ON support_admin_sessions
BEGIN
  INSERT INTO support_audit(id,action,subject,created_at)
  VALUES(lower(hex(randomblob(16))), 'google_admin_session_open', 'session:'||NEW.id, NEW.opened_at);
END;
CREATE TRIGGER IF NOT EXISTS support_admin_session_revoked
AFTER UPDATE OF revoked_at ON support_admin_sessions
WHEN OLD.revoked_at IS NULL AND NEW.revoked_at IS NOT NULL
BEGIN
  INSERT INTO support_audit(id,action,subject,created_at)
  VALUES(lower(hex(randomblob(16))), 'google_admin_session_revoke', 'session:'||NEW.id, NEW.revoked_at);
END;
