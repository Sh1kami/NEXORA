CREATE TABLE IF NOT EXISTS support_intents (
  id TEXT PRIMARY KEY,
  participant TEXT NOT NULL,
  nickname TEXT NOT NULL,
  anonymous INTEGER NOT NULL CHECK (anonymous IN (0,1)),
  hide_amount INTEGER NOT NULL CHECK (hide_amount IN (0,1)),
  currency TEXT NOT NULL CHECK(currency IN ('USD','EUR','UAH','KZT')),
  amount INTEGER NOT NULL CHECK(amount BETWEEN 1 AND 100000000),
  provider TEXT NOT NULL,
  expires INTEGER NOT NULL,
  test INTEGER NOT NULL CHECK(test IN (0,1))
);
CREATE TABLE IF NOT EXISTS support_payments (
  provider TEXT NOT NULL,
  transaction_id TEXT NOT NULL,
  intent TEXT NOT NULL UNIQUE REFERENCES support_intents(id),
  paid_at INTEGER NOT NULL,
  amount INTEGER NOT NULL CHECK(amount BETWEEN 1 AND 100000000),
  currency TEXT NOT NULL,
  rate_num INTEGER NOT NULL CHECK(rate_num BETWEEN 1 AND 1000000000),
  rate_den INTEGER NOT NULL CHECK(rate_den BETWEEN 1 AND 1000000000),
  rate_source TEXT NOT NULL,
  usd_cents INTEGER NOT NULL CHECK(usd_cents>=0),
  fee_minor INTEGER CHECK(fee_minor>=0),
  net_minor INTEGER CHECK(net_minor>=0),
  test INTEGER NOT NULL CHECK(test IN (0,1)),
  PRIMARY KEY(provider,transaction_id)
);
CREATE TABLE IF NOT EXISTS support_refunds (
  provider TEXT NOT NULL,
  refund_id TEXT NOT NULL,
  transaction_id TEXT NOT NULL,
  amount INTEGER NOT NULL CHECK(amount>0),
  refunded_at INTEGER NOT NULL,
  PRIMARY KEY(provider,refund_id),
  FOREIGN KEY(provider,transaction_id) REFERENCES support_payments(provider,transaction_id)
);
CREATE TABLE IF NOT EXISTS support_moderation (
  participant TEXT PRIMARY KEY,
  nickname TEXT,
  hidden INTEGER NOT NULL DEFAULT 0 CHECK(hidden IN (0,1))
);
CREATE TABLE IF NOT EXISTS support_config (key TEXT PRIMARY KEY,value TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS support_audit (id TEXT PRIMARY KEY,action TEXT NOT NULL,subject TEXT NOT NULL,created_at INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS support_claims (
  intent TEXT PRIMARY KEY REFERENCES support_intents(id),
  proof TEXT NOT NULL UNIQUE,
  expires INTEGER NOT NULL,
  claimed_by TEXT,
  claimed_at INTEGER
);
CREATE TRIGGER IF NOT EXISTS support_claim_accepted AFTER UPDATE OF claimed_by ON support_claims
WHEN OLD.claimed_by IS NULL AND NEW.claimed_by IS NOT NULL
BEGIN
  UPDATE support_intents SET participant=NEW.claimed_by WHERE id=NEW.intent AND test=1;
  INSERT INTO support_audit VALUES(lower(hex(randomblob(16))),'test_claim',NEW.intent,NEW.claimed_at);
END;
CREATE TRIGGER IF NOT EXISTS support_payment_recorded AFTER INSERT ON support_payments
WHEN NEW.test=1
BEGIN
  INSERT INTO support_audit VALUES(lower(hex(randomblob(16))),'test_payment',NEW.transaction_id,unixepoch());
END;
CREATE TRIGGER IF NOT EXISTS support_refund_recorded AFTER INSERT ON support_refunds
WHEN EXISTS(SELECT 1 FROM support_payments WHERE provider=NEW.provider AND transaction_id=NEW.transaction_id AND test=1)
BEGIN
  INSERT INTO support_audit VALUES(lower(hex(randomblob(16))),'test_refund',NEW.transaction_id,unixepoch());
END;
CREATE INDEX IF NOT EXISTS support_payments_date ON support_payments(test,paid_at);
CREATE INDEX IF NOT EXISTS support_refunds_payment ON support_refunds(provider,transaction_id);
