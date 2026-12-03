CREATE SCHEMA definitions_a;
CREATE SCHEMA definitions_b;
CREATE FUNCTION definitions_a.label(integer) RETURNS integer IMMUTABLE LANGUAGE sql AS 'SELECT $1 + 1';
CREATE FUNCTION definitions_b.label(integer) RETURNS integer IMMUTABLE LANGUAGE sql AS 'SELECT $1 + 2';

CREATE TABLE expression_owner (id int) PARTITION BY RANGE (id);
CREATE TABLE expression_child PARTITION OF expression_owner DEFAULT;
CREATE TABLE predicate_owner (id int) PARTITION BY RANGE (id);
CREATE TABLE predicate_child PARTITION OF predicate_owner DEFAULT;

SET search_path TO definitions_a, public;
CREATE INDEX existing_expression ON expression_child (label(id));
CREATE INDEX existing_predicate ON predicate_child (id) WHERE label(id) > 0;

SET search_path TO definitions_b, public;
CREATE INDEX wanted_expression ON expression_owner (label(id));
CREATE INDEX wanted_predicate ON predicate_owner (id) WHERE label(id) > 0;
