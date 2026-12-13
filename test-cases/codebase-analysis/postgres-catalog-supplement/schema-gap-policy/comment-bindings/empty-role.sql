CREATE SCHEMA tenant;
SET search_path TO "$user", public;
COMMENT ON COLUMN items.id IS 'identifier';
DROP TABLE IF EXISTS tenant.items CASCADE;
