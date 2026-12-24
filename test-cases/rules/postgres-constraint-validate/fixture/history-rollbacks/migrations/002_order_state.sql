-- migrate:up
ALTER TABLE orders DROP CONSTRAINT orders_state_check;
ALTER TABLE orders ADD CONSTRAINT orders_state_check CHECK (state IN ('open', 'closed')) NOT VALID;
ALTER TABLE orders VALIDATE CONSTRAINT orders_state_check;
-- migrate:down
ALTER TABLE orders DROP CONSTRAINT orders_state_check;
ALTER TABLE orders ADD CONSTRAINT orders_state_check CHECK (state IN ('open')) NOT VALID;
