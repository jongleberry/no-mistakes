CREATE TABLE orders (id uuid PRIMARY KEY, total integer, state text);
DO $$ BEGIN
  IF NOT EXISTS (SELECT 1 FROM pg_constraint WHERE conname = 'orders_total_check') THEN
    ALTER TABLE orders ADD CONSTRAINT orders_total_check CHECK (total > 0) NOT VALID;
  END IF;
END $$;
DO $$ BEGIN
  ALTER TABLE orders ADD CONSTRAINT orders_state_check CHECK (state <> '') NOT VALID;
EXCEPTION WHEN duplicate_object THEN NULL;
END $$;
-- Both statements run, or neither does.
DO $$ BEGIN
  IF NOT EXISTS (SELECT 1 FROM pg_constraint WHERE conname = 'orders_id_check') THEN
    ALTER TABLE orders ADD CONSTRAINT orders_id_check CHECK (id IS NOT NULL) NOT VALID;
    ALTER TABLE orders VALIDATE CONSTRAINT orders_id_check;
  END IF;
END $$;
