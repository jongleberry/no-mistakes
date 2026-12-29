-- Each unread query needs its own location.
CREATE TABLE archive_a AS TABLE records;
CREATE TABLE archive_b AS TABLE records;
CREATE VIEW archive_view AS TABLE records;
DECLARE archive_cursor CURSOR FOR TABLE records;
-- no-mistakes-disable-next-line postgres-required-predicates
CREATE TABLE archive_c AS TABLE records;
