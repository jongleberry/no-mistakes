ALTER TABLE carts ADD CONSTRAINT carts_total_check CHECK (total > 0) NOT VALID;
