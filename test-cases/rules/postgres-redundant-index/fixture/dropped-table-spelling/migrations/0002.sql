DROP TABLE PUBLIC.removed;
DROP TABLE folded;
DROP TABLE IF EXISTS Kept;
DROP TABLE PUBLIC.rebuilt;
CREATE TABLE rebuilt (a integer, b integer);
CREATE INDEX rebuilt_a ON rebuilt (a);
