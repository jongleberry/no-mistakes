SET search_path TO app, public;
DROP VIEW v;
CREATE TABLE IF NOT EXISTS app.v (id integer, g integer GENERATED ALWAYS AS (id + 1) STORED);
INSERT INTO app.v (id) VALUES (1);
DROP TABLE app.v;
