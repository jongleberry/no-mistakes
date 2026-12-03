CREATE UNIQUE INDEX accounts_email_idx ON accounts (email);
CREATE INDEX accounts_created_idx ON accounts (created_at DESC);
COMMENT ON TABLE accounts IS 'Primary account directory';
COMMENT ON COLUMN accounts.display_name IS 'Shown in UI';
