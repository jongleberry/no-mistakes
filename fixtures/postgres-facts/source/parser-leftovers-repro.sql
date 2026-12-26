DO $$ BEGIN IF true THEN DROP DOMAIN IF EXISTS alder_code, grove.birch_code CASCADE; END IF; END; $$;
ALTER MATERIALIZED VIEW sorrel_mv SET (toast.autovacuum_enabled = off, autovacuum_enabled);
CREATE FUNCTION yarrow_fn() RETURNS int LANGUAGE sql COST 1 AS U&'SELECT 1';
CREATE TABLE willow_copy (LIKE willow_base) USING heap;
CREATE TABLE lichen_part OF lichen_type PARTITION BY RANGE (code) WITH (fillfactor = 80) TABLESPACE lichen_ts;
