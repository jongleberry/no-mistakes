CREATE TABLE public.items (active boolean);
BEGIN;
DO $$ BEGIN
  IF current_setting('app.flag', true) = 'on' THEN
    CREATE TEMP TABLE items (active integer) ON COMMIT DROP;
  END IF;
END $$;
COMMENT ON TABLE items IS 'maybe';
COMMENT ON COLUMN items.active IS 'maybe';
COMMIT;
COMMENT ON TABLE items IS 'inventory';
COMMENT ON COLUMN items.active IS 'availability';
CREATE TABLE public.orders (id integer);
DO $$ BEGIN
  IF current_setting('app.flag', true) = 'on' THEN
    CREATE TEMP TABLE orders (id integer) ON COMMIT DROP;
  END IF;
END $$;
COMMENT ON TABLE orders IS 'orders';
COMMENT ON COLUMN orders.id IS 'identifier';
CREATE TABLE public.history (id integer);
BEGIN;
DO $$ BEGIN
  IF current_setting('app.flag', true) = 'on' THEN
    CREATE TEMP TABLE history (id integer);
  ELSE
    CREATE TEMP TABLE history (id integer) ON COMMIT DROP;
  END IF;
END $$;
COMMIT;
COMMENT ON TABLE history IS 'history';
COMMENT ON COLUMN history.id IS 'identifier';
