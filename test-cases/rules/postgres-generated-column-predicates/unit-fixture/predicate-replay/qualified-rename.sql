SET search_path TO public;
CREATE TABLE items (id text PRIMARY KEY, g text GENERATED ALWAYS AS (lower(id)) STORED);
ALTER TABLE public.items RENAME TO records;
