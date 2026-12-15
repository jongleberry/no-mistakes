CREATE TABLE "public.items" (id text PRIMARY KEY, g text GENERATED ALWAYS AS (lower(id)) STORED);
ALTER TABLE IF EXISTS public.items RENAME TO records;
