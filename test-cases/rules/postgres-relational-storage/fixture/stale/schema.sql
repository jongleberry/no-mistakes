CREATE TABLE orders (
  id uuid,
  customer_id uuid,
  title text,
  note jsonb,
  coupon_ids uuid[],
  PRIMARY KEY (id)
);

CREATE TABLE customers (
  id uuid,
  PRIMARY KEY (id)
);

ALTER TABLE orders ADD CONSTRAINT orders_customer_id_fkey FOREIGN KEY (customer_id) REFERENCES customers (id);
