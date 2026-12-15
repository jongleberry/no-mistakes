CREATE TABLE plain_drop (id int, a int, g int GENERATED ALWAYS AS (id + 1) STORED, note text);
ALTER TABLE plain_drop DROP COLUMN a;
CREATE TABLE cascade_drop (id int, a int, g int GENERATED ALWAYS AS (a + 1) STORED, note text);
ALTER TABLE cascade_drop DROP COLUMN a CASCADE;