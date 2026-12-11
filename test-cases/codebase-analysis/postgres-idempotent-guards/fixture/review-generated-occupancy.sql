CREATE TABLE public.stable_parent (id integer PRIMARY KEY);
CREATE TABLE public.stable_serial (id serial UNIQUE);
DO $$ BEGIN
  IF NOT EXISTS (SELECT 1 FROM pg_catalog.pg_class
    WHERE relname = 'stable_serial_id_seq' AND relnamespace = 'public'::regnamespace) THEN
    CREATE TABLE public.stable_serial_id_seq () INHERITS (public.stable_parent);
  END IF;
  IF NOT EXISTS (SELECT 1 FROM pg_catalog.pg_class
    WHERE relname = 'stable_serial_id_key' AND relnamespace = 'public'::regnamespace) THEN
    CREATE TABLE public.stable_serial_id_key () INHERITS (public.stable_parent);
  END IF;
END $$;

CREATE TABLE public.sequence_parent (id integer PRIMARY KEY);
CREATE TABLE public.events_id_seq (unused integer);
DO $$ BEGIN
  IF current_setting('migration.drop_serial_collision', true) = 'on' THEN
    DROP TABLE public.events_id_seq;
  END IF;
END $$;
CREATE TABLE public.events (id serial);
DO $$ BEGIN
  IF NOT EXISTS (SELECT 1 FROM pg_catalog.pg_class
    WHERE relname = 'events_id_seq1' AND relnamespace = 'public'::regnamespace) THEN
    CREATE TABLE public.events_id_seq1 () INHERITS (public.sequence_parent);
  END IF;
END $$;

CREATE TABLE public.index_parent (id integer PRIMARY KEY);
CREATE TABLE public.items (id integer, obsolete integer);
CREATE INDEX items_id_key ON public.items (obsolete);
DO $$ BEGIN
  IF current_setting('migration.drop_obsolete', true) = 'on' THEN
    ALTER TABLE public.items DROP COLUMN obsolete;
  END IF;
END $$;
ALTER TABLE public.items ADD UNIQUE (id);
DO $$ BEGIN
  IF NOT EXISTS (SELECT 1 FROM pg_catalog.pg_class
    WHERE relname = 'items_id_key1' AND relnamespace = 'public'::regnamespace) THEN
    CREATE TABLE public.items_id_key1 () INHERITS (public.index_parent);
  END IF;
END $$;
