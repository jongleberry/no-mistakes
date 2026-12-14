CREATE TABLE public.items (id integer);
CREATE TEMP TABLE items (id integer);

DO $$
BEGIN
  IF current_setting('app.drop_items', true) = 'yes' THEN
    DROP TABLE pg_temp.items;
  END IF;
END;
$$;

CREATE TEMP TABLE IF NOT EXISTS items (id integer) ON COMMIT DROP;
ALTER TABLE items ADD COLUMN extra text;

CREATE TABLE public.tx_items (id integer);
CREATE TEMP TABLE tx_items (id integer);

DO $$
BEGIN
  IF current_setting('app.drop_tx_items', true) = 'yes' THEN
    DROP TABLE pg_temp.tx_items;
  END IF;
END;
$$;

BEGIN;
CREATE TEMP TABLE IF NOT EXISTS tx_items (id integer) ON COMMIT DROP;
ALTER TABLE tx_items ADD COLUMN inside_tx text;
-- before_commit
COMMIT;
ALTER TABLE tx_items ADD COLUMN after_commit text;
