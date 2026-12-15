SET search_path TO audit;
CREATE TABLE items (id int);
CREATE TABLE archive.items (id int, g int);
ALTER TABLE audit.items ADD COLUMN g int GENERATED ALWAYS AS (id + 1) STORED;