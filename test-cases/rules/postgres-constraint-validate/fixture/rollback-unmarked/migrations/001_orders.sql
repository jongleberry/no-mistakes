CREATE TABLE orders (id uuid PRIMARY KEY, state text);
ALTER TABLE orders ADD CONSTRAINT orders_state_check CHECK (state IN ('open')) NOT VALID;
ALTER TABLE orders VALIDATE CONSTRAINT orders_state_check;
CREATE TABLE carts (id uuid PRIMARY KEY);
