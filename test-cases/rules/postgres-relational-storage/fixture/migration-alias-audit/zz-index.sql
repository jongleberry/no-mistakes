CREATE TABLE users (id uuid PRIMARY KEY);
ALTER TABLE orders ADD FOREIGN KEY (owner_id) REFERENCES users (id);
ALTER TABLE orders ADD COLUMN quantity integer;
CREATE INDEX ON orders ((quantity + 1));
