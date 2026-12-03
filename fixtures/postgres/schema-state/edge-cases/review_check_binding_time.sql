CREATE SCHEMA check_overload;
-- The managed baseline contributes validate(integer, text DEFAULT 'old').
CREATE TABLE check_overload.checks (id integer CHECK (check_overload.validate(id)));
CREATE FUNCTION check_overload.validate(value integer) RETURNS boolean LANGUAGE sql RETURN true;
CREATE FUNCTION check_overload.tracked(value integer) RETURNS boolean LANGUAGE sql RETURN true;
ALTER TABLE check_overload.checks ADD CONSTRAINT after_creation CHECK (check_overload.tracked(id));
DROP FUNCTION check_overload.validate(integer) CASCADE;
DROP FUNCTION check_overload.tracked(integer) CASCADE;
