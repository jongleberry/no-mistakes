CREATE TABLE "legacy spaced name" (id text, g text GENERATED ALWAYS AS (lower(id)) STORED);
CREATE TABLE items (id text, g text GENERATED ALWAYS AS (lower(id)) STORED);
CREATE TABLE IF NOT EXISTS public.items (replacement text);
CREATE TABLE first_schema.shared (id text);
CREATE TABLE second_schema.shared (id text);
ALTER TABLE shared ADD COLUMN g text GENERATED ALWAYS AS (lower(id)) STORED;
