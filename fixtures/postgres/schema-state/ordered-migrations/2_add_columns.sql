ALTER TABLE accounts ADD COLUMN display_name text NOT NULL DEFAULT '';
ALTER TABLE accounts ADD COLUMN created_at timestamptz NOT NULL DEFAULT now();
