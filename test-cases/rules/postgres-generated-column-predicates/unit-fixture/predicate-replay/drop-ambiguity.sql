CREATE TABLE public.items (id text PRIMARY KEY, derived text GENERATED ALWAYS AS (lower(id)) STORED);
ALTER TABLE items DROP COLUMN derived;
CREATE TABLE plain_items (id text PRIMARY KEY, derived text GENERATED ALWAYS AS (lower(id)) STORED);
ALTER TABLE public.plain_items DROP COLUMN derived;
CREATE TABLE public.shared (id text PRIMARY KEY, derived text GENERATED ALWAYS AS (lower(id)) STORED);
CREATE TABLE audit.shared (id text PRIMARY KEY, derived text);
ALTER TABLE shared DROP COLUMN derived;
CREATE TABLE temp_shadowed (id text PRIMARY KEY, derived text GENERATED ALWAYS AS (lower(id)) STORED);
CREATE TEMP TABLE temp_shadowed (id text PRIMARY KEY, derived text);
ALTER TABLE temp_shadowed DROP COLUMN derived;
CREATE TABLE recreated (id text PRIMARY KEY, derived text);
ALTER TABLE recreated
  ADD COLUMN derived text GENERATED ALWAYS AS (lower(id)) STORED,
  DROP COLUMN derived;