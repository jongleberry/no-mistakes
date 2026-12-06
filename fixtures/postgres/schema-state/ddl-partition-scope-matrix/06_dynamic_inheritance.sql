CREATE SCHEMA inheritance_scope;
CREATE TABLE inheritance_scope.parent (id int);
CREATE TABLE inheritance_scope.child () INHERITS (inheritance_scope.parent);
SELECT pg_catalog.set_config('search_path', 'inheritance_scope' || ',public', false);
ALTER TABLE inheritance_scope.child NO INHERIT parent;
