CREATE SCHEMA tenant;
CREATE TABLE tenant.products (id integer);
COMMENT ON TABLE tenant.products IS 'products';
COMMENT ON COLUMN tenant.products.id IS 'identifier';
