CREATE INDEX shadow_only ON pg_temp_3.items (id);
CREATE INDEX named_idx ON pg_temp_tenant.items (id);
DROP INDEX pg_temp_tenant.named_idx;
CREATE FUNCTION app.lookup(IN item_id smallint, OUT result text) LANGUAGE SQL AS 'SELECT item_id::text';
DROP FUNCTION app.lookup(pg_catalog.int2);
DROP FUNCTION app.lookup;
DROP FUNCTION app.lookup(integer) CASCADE;
