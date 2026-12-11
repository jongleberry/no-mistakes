CREATE TABLE sync (
  cursor_order_id uuid
);

CREATE TABLE orders (
  id uuid
);

ALTER TABLE orders ADD UNIQUE (id);
ALTER TABLE sync ADD CONSTRAINT fk FOREIGN KEY (cursor_order_id) REFERENCES orders (id);
