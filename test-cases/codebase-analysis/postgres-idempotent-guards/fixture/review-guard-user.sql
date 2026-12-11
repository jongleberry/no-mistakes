CREATE SCHEMA migration_role;
CREATE TABLE migration_role.items (id integer);
CREATE TABLE public.items (id integer);
CREATE TABLE public.readers (id integer);
SET search_path TO "$user", public;

DO $$
BEGIN
  IF NOT EXISTS (SELECT 1 FROM pg_catalog.pg_constraint
                 WHERE conname = 'items_pk' AND conrelid = 'public.items'::regclass) THEN
    ALTER TABLE items ADD CONSTRAINT items_pk PRIMARY KEY (id);
  END IF;
END
$$;
