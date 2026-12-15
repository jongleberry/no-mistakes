CREATE TABLE public.items (id text PRIMARY KEY, g text GENERATED ALWAYS AS (lower(id)) STORED);
DO $$ BEGIN NULL; ALTER TABLE public.items RENAME TO discarded; ROLLBACK; END $$;
