CREATE TEMP TABLE seed (id int);
SET search_path TO public, pg_temp;
CREATE VIEW v AS SELECT id FROM seed;
CREATE VIEW vq AS SELECT id FROM seed;
CREATE VIEW absent_v AS SELECT id FROM seed;