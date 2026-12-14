-- Skins published by offline accounts without a Lunex registration.
-- Kept separate from `accounts` so a nickname can still be registered later.
CREATE TABLE IF NOT EXISTS offline_skins (
  uuid TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  name_key TEXT NOT NULL UNIQUE,
  hash TEXT NOT NULL,
  model TEXT NOT NULL,
  updated_at INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_offline_skins_updated
  ON offline_skins (updated_at DESC, uuid DESC);
