CREATE SCHEMA tenant;
SET search_path TO tenant, public;
COMMENT ON TABLE items IS 'inventory';
DROP TABLE IF EXISTS tenant.items CASCADE;
