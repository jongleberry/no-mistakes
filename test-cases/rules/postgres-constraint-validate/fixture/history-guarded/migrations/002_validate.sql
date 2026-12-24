ALTER TABLE orders VALIDATE CONSTRAINT orders_total_check;
ALTER TABLE IF EXISTS orders VALIDATE CONSTRAINT orders_state_check;
