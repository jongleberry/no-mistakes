CREATE TABLE snapshot_control AS SELECT r.id FROM records r JOIN visibility v ON v.record_id = r.id;
CREATE VIEW view_control AS SELECT r.id FROM records r JOIN visibility v ON v.record_id = r.id;
CREATE MATERIALIZED VIEW materialized_control AS SELECT r.id FROM records r JOIN visibility v ON v.record_id = r.id;
COPY (SELECT r.id FROM records r JOIN visibility v ON v.record_id = r.id) TO STDOUT;
DECLARE control_cursor CURSOR FOR SELECT r.id FROM records r JOIN visibility v ON v.record_id = r.id;
CREATE TABLE values_control AS VALUES (1);
