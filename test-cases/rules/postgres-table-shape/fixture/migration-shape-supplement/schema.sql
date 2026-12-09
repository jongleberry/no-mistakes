CREATE TABLE orders (
  active boolean,
  item_count integer CHECK (item_count >= 0)
);

CREATE TABLE archived_orders AS SELECT active FROM orders;
