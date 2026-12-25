-- Rebuilt without its constraint: the drop retires the covering index, so
-- the plain index on the new table is not redundant and stays quiet.
CREATE TABLE bins (a integer, b integer, UNIQUE (a, b));
DROP TABLE bins;
CREATE TABLE bins (a integer, b integer);
CREATE INDEX bins_a_idx ON bins (a);
