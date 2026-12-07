CREATE TEMP TABLE temp_shadow (id integer);
CREATE TABLE IF NOT EXISTS temp_shadow (id integer, derived integer GENERATED ALWAYS AS (id + 1) STORED);
DROP TABLE temp_shadow;
UPDATE temp_shadow SET derived = 2;

CREATE TABLE pg_temp.explicit_temp (
    id integer,
    derived integer GENERATED ALWAYS AS (id + 1) STORED
);
UPDATE explicit_temp SET derived = 2;
