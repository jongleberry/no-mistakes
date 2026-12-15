CREATE TABLE public.items (id text PRIMARY KEY, g text);
DO $$
DECLARE ddl text := 'CREATE TABLE public.items (id text PRIMARY KEY, g text GENERATED ALWAYS AS (lower(id)) STORED)';
BEGIN
DROP TABLE public.items;
EXECUTE ddl;
END $$;
