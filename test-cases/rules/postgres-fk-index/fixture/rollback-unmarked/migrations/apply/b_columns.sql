ALTER TABLE votes ADD COLUMN user_id uuid;
CREATE INDEX IF NOT EXISTS pins_user_id_idx ON pins (user_id);
