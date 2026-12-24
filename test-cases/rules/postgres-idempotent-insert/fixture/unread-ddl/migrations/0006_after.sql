-- Statements the replay models still apply to the tables above.
ALTER TABLE products ADD COLUMN IF NOT EXISTS subtitle text;
ALTER TABLE labels RENAME COLUMN title TO name;
