-- Rebuilt without the constraint: the plain index is not redundant.
CREATE TABLE culls (a integer, b integer);
CREATE INDEX culls_a_idx ON culls (a);
