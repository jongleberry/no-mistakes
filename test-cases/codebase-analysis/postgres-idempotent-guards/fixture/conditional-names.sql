CREATE SCHEMA annex;
CREATE SCHEMA records_store;
CREATE TABLE public.folios (id integer PRIMARY KEY);
CREATE TABLE annex.folios (id integer PRIMARY KEY);
CREATE TABLE public.receipts (id integer PRIMARY KEY);
CREATE TABLE public.transcripts (id integer PRIMARY KEY);
CREATE TABLE annex.archived_transcripts (id integer);
CREATE TABLE annex.items (id integer);
CREATE TABLE records_store.records (id integer);
CREATE TABLE records_store.staged_a (id integer);
CREATE TABLE records_store.staged_b (id integer);
CREATE TABLE public.shelves (id integer);
CREATE TABLE annex.layout (id integer);
CREATE TABLE public.drafts (id integer PRIMARY KEY);

DO $$ BEGIN
  IF current_setting('application_name') = 'archive' THEN
    CREATE TABLE annex.archived_folios () INHERITS (annex.folios);
    CREATE TABLE public.old_receipts () INHERITS (public.receipts);
    CREATE TABLE public.archived_transcripts () INHERITS (public.transcripts);
    CREATE TEMP TABLE archived_transcripts (id integer);
    CREATE TABLE public.items (id integer);
    CREATE TABLE public.pending_a (id integer);
    CREATE TABLE annex.pending_b (id integer);
    ALTER TABLE public.shelves RENAME TO layout;
    DROP TABLE drafts;
  END IF;
END $$;

SET search_path TO public, annex, records_store;
ALTER TABLE items RENAME TO records;
ALTER TABLE records ADD CONSTRAINT records_key UNIQUE (id);
ALTER TABLE IF EXISTS public.pending_a RENAME TO staged_a;
ALTER TABLE IF EXISTS pending_b RENAME TO staged_b;
ALTER TABLE staged_a ADD CONSTRAINT staged_a_key UNIQUE (id);
ALTER TABLE staged_b ADD CONSTRAINT staged_b_key UNIQUE (id);
ALTER TABLE layout ADD CONSTRAINT layout_key UNIQUE (id);
DROP TABLE IF EXISTS archived_transcripts;
DROP TABLE IF EXISTS old_receipts;
