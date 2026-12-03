CREATE TABLE default_catalog (id integer);
CREATE TABLE first_parent (ref oid);
CREATE TABLE second_parent (ref oid DEFAULT 'default_catalog'::regclass);
CREATE TABLE inherited_default () INHERITS (first_parent, second_parent);
