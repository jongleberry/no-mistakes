CREATE TABLE items (id text PRIMARY KEY, g text);
SET search_path TO audit, public;
CREATE TABLE IF NOT EXISTS public.items (id text PRIMARY KEY, g text GENERATED ALWAYS AS (lower(id)) STORED);