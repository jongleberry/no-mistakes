CREATE SCHEMA verified;
SET search_path TO verified, public;
CREATE TABLE t (id text PRIMARY KEY);
ALTER TABLE IF EXISTS verified.t ADD COLUMN g text GENERATED ALWAYS AS (lower(id)) STORED;
UPDATE verified.t SET g = 'x';
