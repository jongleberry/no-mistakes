CREATE SCHEMA annex;
CREATE TABLE public.ledger (id integer CONSTRAINT ledger_id_required NOT NULL);
CREATE TABLE public.journals (id integer CONSTRAINT journals_required NOT NULL);
ALTER TABLE public.journals RENAME CONSTRAINT journals_required TO journal_id_required;
CREATE TABLE public.pamphlets (id integer NOT NULL);
CREATE TABLE public.addresses (id integer NOT NULL, email text);
CREATE TABLE public.meetings (
  slot int4range,
  CONSTRAINT meetings_exclusion EXCLUDE USING gist (slot WITH &&)
);
ALTER TABLE public.meetings RENAME CONSTRAINT meetings_exclusion TO meetings_overlap;
CREATE TABLE annex.pages (id integer);
CREATE TABLE public.notes (id integer PRIMARY KEY);
CREATE TABLE public.volumes (id integer) PARTITION BY RANGE (id);
CREATE TABLE annex.scrolls (id integer PRIMARY KEY);
CREATE TABLE annex.scroll_items (scroll_id integer REFERENCES annex.scrolls(id));
CREATE TABLE public.labels (id integer);
CREATE TABLE annex.labels (id integer CONSTRAINT labels_key UNIQUE);

DO $$ BEGIN
  IF NOT EXISTS (SELECT 1 FROM pg_catalog.pg_constraint
    WHERE conname = 'ledger_id_required' AND conrelid = 'public.ledger'::regclass) THEN
    ALTER TABLE public.ledger ADD CONSTRAINT ledger_id_required UNIQUE (id);
  END IF;
  IF NOT EXISTS (SELECT 1 FROM pg_catalog.pg_constraint
    WHERE conname = 'journal_id_required' AND conrelid = 'public.journals'::regclass) THEN
    ALTER TABLE public.journals ADD CONSTRAINT journal_id_required UNIQUE (id);
  END IF;
  IF NOT EXISTS (SELECT 1 FROM pg_catalog.pg_constraint
    WHERE conname = 'pamphlets_id_not_null' AND conrelid = 'public.pamphlets'::regclass) THEN
    ALTER TABLE public.pamphlets ADD CONSTRAINT pamphlets_id_not_null UNIQUE (id);
  END IF;
  IF NOT EXISTS (SELECT 1 FROM pg_catalog.pg_constraint
    WHERE conname = 'email_not_null' AND conrelid = 'public.addresses'::regclass) THEN
    ALTER TABLE public.addresses ADD CONSTRAINT email_not_null CHECK (email IS NOT NULL);
  END IF;
  IF current_setting('application_name') = 'archive' THEN
    CREATE TABLE public.archived_notes () INHERITS (public.notes);
    CREATE TABLE public.pages (id integer);
    CREATE TABLE public.scrolls (id integer PRIMARY KEY);
    CREATE TABLE public.volumes_first PARTITION OF public.volumes FOR VALUES FROM (0) TO (100);
  END IF;
END $$;

SET search_path TO public, annex;
ALTER TABLE pages ADD CONSTRAINT pages_key UNIQUE (id);
DROP TABLE IF EXISTS scrolls CASCADE;
ALTER TABLE notes ADD COLUMN title text;
SELECT pg_catalog.set_config('search_path', 'ann' || 'ex,public', false);
DO $$ BEGIN
  IF NOT EXISTS (SELECT 1 FROM pg_catalog.pg_constraint
    WHERE conname = 'labels_key' AND conrelid = 'labels'::regclass) THEN
    ALTER TABLE public.labels ADD CONSTRAINT labels_key UNIQUE (id);
  END IF;
END $$;
