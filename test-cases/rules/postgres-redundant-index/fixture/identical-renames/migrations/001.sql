CREATE TABLE orders (id int);
CREATE INDEX orders_a ON orders (id);
CREATE INDEX orders_b ON orders (id);
ALTER TABLE orders RENAME TO archived_orders;

CREATE TABLE items (id int, code text);
CREATE INDEX items_a ON items (id);
ALTER TABLE items RENAME TO archived_items;
CREATE INDEX items_b ON archived_items (id);
CREATE INDEX different_key ON archived_items (code);
CREATE INDEX removed ON archived_items (id);
DROP INDEX removed;
CREATE INDEX partial_a ON archived_items (id) WHERE id > 0;
CREATE INDEX partial_b ON archived_items (id) WHERE id > 1;
CREATE INDEX expression_a ON archived_items (lower(code));
CREATE INDEX expression_b ON archived_items (upper(code));

CREATE SCHEMA tenant;
CREATE TABLE tenant.archived_items (id int);
CREATE INDEX tenant_only ON tenant.archived_items (id);
CREATE TABLE items (id int);
CREATE INDEX reused_name ON items (id);
