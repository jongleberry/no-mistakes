CREATE TABLE accounts (id uuid PRIMARY KEY, note external_note);
COMMENT ON COLUMN accounts.id IS 'Account identifier';
