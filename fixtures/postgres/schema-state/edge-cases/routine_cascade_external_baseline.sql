CREATE SCHEMA external_coverage;
CREATE TABLE external_coverage.earlier (id integer);
CREATE INDEX earlier_id_idx ON external_coverage.earlier (id);
CREATE SEQUENCE external_coverage.earlier_id_seq;
CREATE FUNCTION external_coverage.earlier_value(integer) RETURNS integer LANGUAGE SQL RETURN $1;
