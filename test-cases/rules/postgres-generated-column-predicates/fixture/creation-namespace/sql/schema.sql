CREATE TEMP TABLE items (id text);
CREATE TABLE IF NOT EXISTS items (
    id text PRIMARY KEY,
    derived text GENERATED ALWAYS AS (lower(id)) STORED
);
CREATE TABLE IF NOT EXISTS items (id text, replacement text);
DROP TABLE items;

CREATE TABLE public.qualified_items (
    id text PRIMARY KEY,
    derived text GENERATED ALWAYS AS (lower(id)) STORED
);
CREATE TEMP TABLE IF NOT EXISTS qualified_items (id text);
CREATE TABLE IF NOT EXISTS qualified_items (id text, replacement text);
ALTER TABLE qualified_items DROP COLUMN id;

SELECT * FROM items WHERE lower(id) = 'a';
SELECT * FROM public.qualified_items WHERE lower(id) = 'a';
