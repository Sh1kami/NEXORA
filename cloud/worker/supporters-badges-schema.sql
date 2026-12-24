-- Additive, private D1 migration. No automatic links from payment nicknames,
-- public donor names, fixture participant IDs, or provider notification events.
CREATE TABLE IF NOT EXISTS support_profile_links (
  participant TEXT PRIMARY KEY,
  owner_id TEXT NOT NULL UNIQUE,
  linked_at INTEGER NOT NULL CHECK(linked_at>0)
);
