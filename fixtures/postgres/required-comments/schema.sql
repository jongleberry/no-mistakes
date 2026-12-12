CREATE TABLE orders (
  id uuid NOT NULL,
  note text,
  secret text,
  vendor_id uuid,
  code text,
  title text
);

CREATE TABLE events (
  payload jsonb NOT NULL
) PARTITION BY RANGE (payload);

CREATE TABLE blank_rows (
  id uuid NOT NULL
);

CREATE TABLE short_rows ();

CREATE TABLE schema_migrations (
  version text NOT NULL
);

CREATE VIEW open_orders AS select 1;
CREATE MATERIALIZED VIEW paid_orders AS select 1;
CREATE VIEW titled_orders AS select 1;
CREATE VIEW tiny_view AS select 1;
CREATE VIEW blank_view AS select 1;

COMMENT ON COLUMN orders.note IS 'Free-form checkout note shown to support';
COMMENT ON COLUMN orders.code IS 'ab';
COMMENT ON COLUMN orders.title IS '   ';
COMMENT ON TABLE orders IS 'One row per checkout; immutable after payment';
COMMENT ON COLUMN events.payload IS 'Event body recorded on the partitioned parent';
COMMENT ON COLUMN blank_rows.id IS 'x';
COMMENT ON TABLE blank_rows IS '   ';
COMMENT ON TABLE short_rows IS 'ok';
COMMENT ON VIEW titled_orders IS 'Orders that already have a title';
COMMENT ON VIEW tiny_view IS 'x';
COMMENT ON VIEW blank_view IS '  ';
