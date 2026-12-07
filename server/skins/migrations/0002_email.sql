-- Email verification and password reset tokens.

ALTER TABLE accounts ADD COLUMN email_verified INTEGER NOT NULL DEFAULT 0;
ALTER TABLE accounts ADD COLUMN verify_token_hash TEXT;
ALTER TABLE accounts ADD COLUMN verify_expires INTEGER;
ALTER TABLE accounts ADD COLUMN reset_token_hash TEXT;
ALTER TABLE accounts ADD COLUMN reset_expires INTEGER;

CREATE INDEX IF NOT EXISTS idx_accounts_verify ON accounts(verify_token_hash);
CREATE INDEX IF NOT EXISTS idx_accounts_reset ON accounts(reset_token_hash);
