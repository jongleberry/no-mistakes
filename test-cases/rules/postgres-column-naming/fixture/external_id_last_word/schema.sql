CREATE TABLE payments (
  external_id text
);

CREATE TABLE orders (
  external_id text
);

ALTER TABLE orders ADD UNIQUE (external_id);
ALTER TABLE payments ADD CONSTRAINT fk FOREIGN KEY (external_id) REFERENCES orders (external_id);
