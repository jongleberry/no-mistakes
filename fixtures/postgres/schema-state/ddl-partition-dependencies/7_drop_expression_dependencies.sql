CREATE SCHEMA discarded;
CREATE SCHEMA retained;
CREATE TABLE discarded.target (id integer);
CREATE TABLE retained.target (id integer);
CREATE TABLE uses_default (
    id oid DEFAULT 'discarded.target'::pg_catalog.regclass
);
CREATE TABLE uses_type (
    snapshot discarded.target DEFAULT ROW(0)::discarded.target
);
CREATE TABLE uses_check (
    id oid CHECK (id <> 'discarded.target'::regclass)
);
CREATE TABLE uses_index (id oid);
CREATE INDEX expression_index ON uses_index ((id <> 'discarded.target'::regclass));
CREATE TABLE uses_predicate (id oid);
CREATE INDEX filtered_index ON uses_predicate (id) WHERE id <> 'discarded.target'::regclass;
CREATE TABLE keeps_default (
    id oid DEFAULT 'retained.target'::pg_catalog.regclass
);
DROP TABLE discarded.target CASCADE;
