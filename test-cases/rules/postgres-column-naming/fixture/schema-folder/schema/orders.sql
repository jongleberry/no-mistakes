CREATE TABLE orders (
  id bigint PRIMARY KEY,
  total_price numeric NOT NULL,
  created_at timestamptz NOT NULL
);
