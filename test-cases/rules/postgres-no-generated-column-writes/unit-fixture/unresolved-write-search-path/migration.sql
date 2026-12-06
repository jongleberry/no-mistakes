CREATE SCHEMA a;
CREATE SCHEMA b;
CREATE TABLE a.orders (id integer, derived integer);
CREATE TABLE b.orders (id integer, derived integer GENERATED ALWAYS AS (id + 1) STORED);
CREATE TABLE b.temp_orders (id integer, derived integer GENERATED ALWAYS AS (id + 1) STORED);
CREATE TEMP TABLE temp_orders (id integer, derived integer);

SET search_path TO '$user', a, b;
UPDATE orders SET derived = 2 WHERE id = 1;
UPDATE orders SET id = 2 WHERE id = 1;
INSERT INTO orders VALUES (1);
INSERT INTO orders VALUES (1, 2);
INSERT INTO orders DEFAULT VALUES;
UPDATE a.orders SET derived = 2 WHERE id = 1;
UPDATE b.orders SET derived = 2 WHERE id = 1;
UPDATE unrelated SET derived = 2 WHERE id = 1;
UPDATE temp_orders SET derived = 2 WHERE id = 1;
