CREATE TEMP TABLE scratch_items (id text PRIMARY KEY, g text GENERATED ALWAYS AS (lower(id)) STORED);
SELECT * FROM scratch_items WHERE g = 'x';
SELECT * FROM pg_temp.scratch_items WHERE g = 'x';
DROP TABLE scratch_items;
SELECT * FROM scratch_items WHERE g = 'x';
CREATE TEMP TABLE same_line (id text PRIMARY KEY, g text GENERATED ALWAYS AS (lower(id)) STORED); SELECT * FROM same_line WHERE g = 'x'; DROP TABLE same_line; SELECT * FROM same_line WHERE g = 'x';
