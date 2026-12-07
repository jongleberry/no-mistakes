CREATE VIEW items AS SELECT 1 AS id;
CREATE TABLE IF NOT EXISTS items (id integer PRIMARY KEY);

CREATE VIEW replaceable AS SELECT 1 AS id;
DROP VIEW replaceable;
CREATE TABLE IF NOT EXISTS replaceable (id integer PRIMARY KEY);
