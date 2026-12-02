CREATE TABLE parent (id integer, removed integer);
CREATE TABLE child () INHERITS (parent);
CREATE TABLE recreated_child (id integer, removed integer);
BEGIN;
