-- Additive private reconciliation inbox. Apply after the existing supporter
-- schema; never replace or reset historic support/payment/refund/claim data.
-- "payment_reported" is an authentic provider observation, NOT payout proof,
-- supporter consent or an automatic ledger entry.
CREATE TABLE IF NOT EXISTS support_provider_events (
  provider TEXT NOT NULL CHECK(provider IN ('wayforpay','kofi')),
  event_id TEXT NOT NULL CHECK(length(event_id)=64),
  transaction_id TEXT NOT NULL,
  kind TEXT NOT NULL CHECK(kind IN ('payment_reported','refund_reported','status_reported')),
  status TEXT NOT NULL,
  amount_minor INTEGER NOT NULL CHECK(amount_minor BETWEEN 0 AND 100000000),
  currency TEXT NOT NULL CHECK(currency IN ('USD','EUR','UAH','KZT')),
  provider_at INTEGER,
  test INTEGER NOT NULL CHECK(test IN (0,1)),
  received_at INTEGER NOT NULL,
  PRIMARY KEY(provider,event_id,test)
);
CREATE INDEX IF NOT EXISTS support_provider_events_transaction
  ON support_provider_events(provider,transaction_id,test,received_at);

-- Audit manually verified live entries without changing existing fixture
-- triggers or deleting old records.
CREATE TRIGGER IF NOT EXISTS support_live_payment_recorded AFTER INSERT ON support_payments
WHEN NEW.test=0
BEGIN
  INSERT INTO support_audit VALUES(lower(hex(randomblob(16))),'live_payment',NEW.provider||':'||NEW.transaction_id,unixepoch());
END;
CREATE TRIGGER IF NOT EXISTS support_live_refund_recorded AFTER INSERT ON support_refunds
WHEN EXISTS(SELECT 1 FROM support_payments WHERE provider=NEW.provider AND transaction_id=NEW.transaction_id AND test=0)
BEGIN
  INSERT INTO support_audit VALUES(lower(hex(randomblob(16))),'live_refund',NEW.provider||':'||NEW.refund_id,unixepoch());
END;
INSERT INTO support_config(key,value) VALUES('provider_reconciliation_schema','1') ON CONFLICT(key) DO UPDATE SET value=excluded.value;
