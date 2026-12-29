CREATE TABLE snapshot_missing AS SELECT r.id FROM records r;
CREATE VIEW view_missing AS SELECT r.id FROM records r;
CREATE MATERIALIZED VIEW materialized_missing AS SELECT r.id FROM records r;
COPY (SELECT r.id FROM records r) TO STDOUT;
DECLARE missing_cursor CURSOR FOR SELECT r.id FROM records r;
