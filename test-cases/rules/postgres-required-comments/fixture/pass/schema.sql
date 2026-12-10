CREATE TABLE orders (
  id uuid NOT NULL
);

COMMENT ON TABLE orders IS 'One row per checkout; immutable after payment';
