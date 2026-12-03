CREATE TABLE audit.items (id text PRIMARY KEY);
CREATE TABLE IF NOT EXISTS items (id text PRIMARY KEY, g text GENERATED ALWAYS AS (lower(id)) STORED);
CREATE TABLE IF NOT EXISTS items (id text PRIMARY KEY, replacement text);

CREATE TABLE reverse_case (id text PRIMARY KEY, g text GENERATED ALWAYS AS (lower(id)) STORED);
CREATE TABLE IF NOT EXISTS audit.reverse_case (id text PRIMARY KEY, other text GENERATED ALWAYS AS (lower(id)) STORED);

CREATE TABLE cascading (a text, b text PRIMARY KEY, g text GENERATED ALWAYS AS (lower(a || 'x')) STORED);
ALTER TABLE cascading DROP COLUMN a CASCADE;
ALTER TABLE cascading ADD COLUMN IF NOT EXISTS g text GENERATED ALWAYS AS (lower(b)) STORED;

CREATE TABLE qualified (id text PRIMARY KEY, g text GENERATED ALWAYS AS (lower(id)) STORED);
ALTER TABLE public.qualified ADD COLUMN note text;
DROP TABLE IF EXISTS audit.qualified;
ALTER TABLE public.qualified ADD COLUMN another text;

SELECT * FROM public.qualified WHERE g = 'x';
SELECT * FROM qualified WHERE g = 'x';
