CREATE TABLE items (id int, derived int GENERATED ALWAYS AS (id + 1) STORED);
