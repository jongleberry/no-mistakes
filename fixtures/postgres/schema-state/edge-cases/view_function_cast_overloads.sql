CREATE SCHEMA view_overload;
CREATE FUNCTION view_overload.lookup(integer) RETURNS integer LANGUAGE sql RETURN 1;
-- The managed baseline can also define lookup(bigint) in this schema.
CREATE VIEW view_overload.typed_external AS
SELECT view_overload.lookup(1::bigint) AS value;
CREATE VIEW view_overload.typed_tracked AS
SELECT view_overload.lookup(1::integer) AS value;
DROP FUNCTION view_overload.lookup(integer) CASCADE;
