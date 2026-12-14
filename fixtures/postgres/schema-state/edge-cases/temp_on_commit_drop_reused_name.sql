CREATE TABLE public.items (id integer);
CREATE TEMP TABLE items (id integer);
CREATE TEMP TABLE staging (id integer);

DO $$
BEGIN
  IF current_setting('app.drop_items', true) = 'yes' THEN
    DROP TABLE pg_temp.items;
  END IF;
END;
$$;

BEGIN;
CREATE TEMP TABLE IF NOT EXISTS items (id integer) ON COMMIT DROP;
DROP TABLE pg_temp.items;
ALTER TABLE pg_temp.staging RENAME TO items;
COMMIT;

ALTER TABLE items ADD COLUMN extra text;

CREATE TABLE public.moved_items (id integer);
CREATE TEMP TABLE src_items (id integer);

DO $$
BEGIN
  IF current_setting('app.drop_src', true) = 'yes' THEN
    DROP TABLE pg_temp.src_items;
  END IF;
END;
$$;

BEGIN;
CREATE TEMP TABLE IF NOT EXISTS src_items (id integer) ON COMMIT DROP;
ALTER TABLE pg_temp.src_items RENAME TO moved_items;
COMMIT;

ALTER TABLE moved_items ADD COLUMN extra text;
