CREATE TABLE orders (
  created_by_id uuid
);

CREATE TABLE users (
  id uuid
);

ALTER TABLE users ADD UNIQUE (id);
ALTER TABLE orders ADD CONSTRAINT fk FOREIGN KEY (created_by_id) REFERENCES users (id);
