-- An earlier gap hides whether these generated columns replaced another column.
ALTER TABLE guarded ADD COLUMN IF NOT EXISTS slug text GENERATED ALWAYS AS (lower(title)) STORED;
ALTER TABLE readded ADD COLUMN slug text GENERATED ALWAYS AS (lower(title)) STORED;
-- Added for certain, so the upserts are judged from the expression.
ALTER TABLE added ADD COLUMN slug text GENERATED ALWAYS AS (lower(title)) STORED UNIQUE;
