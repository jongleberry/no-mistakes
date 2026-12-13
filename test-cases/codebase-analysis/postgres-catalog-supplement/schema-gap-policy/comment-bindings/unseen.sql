SET search_path TO "$user", public;
COMMENT ON TABLE items IS NULL;
COMMENT ON COLUMN items.id IS NULL;
CREATE SCHEMA tenant;
CREATE TABLE tenant.orders (id integer);
COMMENT ON TABLE orders IS NULL;
COMMENT ON COLUMN orders.id IS NULL;
