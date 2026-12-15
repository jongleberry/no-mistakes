CREATE TABLE items (id int, g int GENERATED ALWAYS AS (id + 1) STORED);
CREATE TABLE audit.items (id int);
ALTER TABLE public.items ADD COLUMN note text;