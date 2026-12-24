-- migrate:up
CREATE TABLE orders (id uuid PRIMARY KEY, total integer, state text);
ALTER TABLE orders ADD CONSTRAINT orders_total_check CHECK (total > 0) NOT VALID;
ALTER TABLE orders ADD CONSTRAINT orders_state_check CHECK (state IN ('open')) NOT VALID;
ALTER TABLE orders VALIDATE CONSTRAINT orders_state_check;
-- migrate:down
ALTER TABLE orders DROP CONSTRAINT orders_total_check;
