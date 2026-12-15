CREATE TABLE items (id int, g int);
CREATE TABLE archive.items (id int, g int);
ALTER TABLE IF EXISTS audit.items ADD COLUMN g int GENERATED ALWAYS AS (id + 1) STORED;