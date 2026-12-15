CREATE TABLE public.items (id text, g text);
SET search_path TO audit, public;
CREATE TABLE IF NOT EXISTS items (id text PRIMARY KEY, g text GENERATED ALWAYS AS (lower(id)) STORED);