ALTER TABLE votes ADD COLUMN post_id uuid;
ALTER TABLE reads ADD COLUMN seen_at timestamptz;
CREATE INDEX IF NOT EXISTS pins_post_id_idx ON pins (post_id);
