-- The external partition index is outside the analyzed migration set.
CREATE TABLE IF NOT EXISTS sites (id integer) PARTITION BY LIST (id);
CREATE INDEX IF NOT EXISTS sites_id ON ONLY sites (id);
CREATE TABLE retained (id integer);
ALTER INDEX sites_id ATTACH PARTITION external.site_id;
