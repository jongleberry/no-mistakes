CREATE TYPE order_kind AS ENUM ('online', 'store');

CREATE TABLE "order" (
  id text,
  active boolean,
  status text,
  sent_at timestamptz,
  failed_at timestamptz,
  target_type text,
  target_id uuid,
  retry_count integer,
  details jsonb,
  -- no-mistakes-disable-next-line postgres-array-columns
  internal_labels text[],
  dropped_labels text[]
);

CREATE VIEW orders_view AS SELECT id FROM "order";

CREATE FUNCTION touch_order() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  RETURN NEW;
END;
$$;

CREATE TRIGGER touch_order BEFORE UPDATE ON "order"
  FOR EACH ROW EXECUTE FUNCTION touch_order();
