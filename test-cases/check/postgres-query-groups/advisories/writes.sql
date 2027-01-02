CREATE SCHEMA a;
CREATE SCHEMA b;
CREATE TABLE a.orders (id integer, derived integer);
CREATE TABLE b.orders (id integer, derived integer GENERATED ALWAYS AS (id + 1) STORED);

SET search_path TO '$user', a, b;
UPDATE orders SET derived = 2 WHERE id = 1;
