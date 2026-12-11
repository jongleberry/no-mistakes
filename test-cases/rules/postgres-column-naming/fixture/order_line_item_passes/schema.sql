CREATE TABLE order_line_items (
  order_id uuid
);

CREATE TABLE orders (
  id uuid
);

ALTER TABLE orders ADD UNIQUE (id);
ALTER TABLE order_line_items ADD CONSTRAINT fk FOREIGN KEY (order_id) REFERENCES orders (id);
