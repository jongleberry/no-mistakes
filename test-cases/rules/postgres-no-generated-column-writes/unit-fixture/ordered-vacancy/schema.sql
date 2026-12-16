ALTER TABLE IF EXISTS public.items ADD COLUMN g int GENERATED ALWAYS AS (id + 1) STORED;
ALTER TABLE IF EXISTS later.items ADD COLUMN g int GENERATED ALWAYS AS (id + 1) STORED;
SET search_path TO public, later, pg_catalog, pg_temp;
ALTER TABLE IF EXISTS items SET SCHEMA archive;
CREATE TABLE IF NOT EXISTS public.items (id int, g int);
UPDATE public.items SET g = 1;
CREATE TABLE IF NOT EXISTS later.items (id int, g int);
UPDATE later.items SET g = 1;
UPDATE archive.items SET g = 1;

ALTER TABLE IF EXISTS public.implicit_temp ADD COLUMN g int GENERATED ALWAYS AS (id + 1) STORED;
SET search_path TO public, pg_catalog;
ALTER TABLE IF EXISTS implicit_temp SET SCHEMA archive;
CREATE TABLE IF NOT EXISTS public.implicit_temp (id int, g int);
UPDATE public.implicit_temp SET g = 1;

ALTER TABLE IF EXISTS public.explicit_temp ADD COLUMN g int GENERATED ALWAYS AS (id + 1) STORED;
SET search_path TO pg_temp, public, pg_catalog;
ALTER TABLE IF EXISTS explicit_temp SET SCHEMA archive;
CREATE TABLE IF NOT EXISTS public.explicit_temp (id int, g int);
UPDATE public.explicit_temp SET g = 1;

SET search_path TO "App", pg_catalog, pg_temp;
ALTER TABLE IF EXISTS quoted SET SCHEMA "App";
ALTER TABLE IF EXISTS "App".quoted ADD COLUMN g int GENERATED ALWAYS AS (id + 1) STORED;
UPDATE "App".quoted SET g = 1;

SET search_path TO public, pg_catalog, pg_temp;
ALTER TABLE IF EXISTS returning_table SET SCHEMA archive;
ALTER TABLE IF EXISTS archive.returning_table SET SCHEMA public;
ALTER TABLE IF EXISTS public.returning_table ADD COLUMN g int GENERATED ALWAYS AS (id + 1) STORED;
UPDATE public.returning_table SET g = 1;
