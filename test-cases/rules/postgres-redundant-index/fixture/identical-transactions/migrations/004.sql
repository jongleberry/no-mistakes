BEGIN;
DROP INDEX items_d;
CREATE INDEX unfinished_a ON items (code);
CREATE INDEX unfinished_b ON items (code);
