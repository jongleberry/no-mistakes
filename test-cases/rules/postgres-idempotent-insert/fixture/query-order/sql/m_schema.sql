CREATE TABLE items (
  id int PRIMARY KEY,
  a int,
  derived int GENERATED ALWAYS AS (a + 1) STORED,
  CONSTRAINT items_derived_key UNIQUE (derived)
);
CREATE TABLE watched (id int PRIMARY KEY, note text);
CREATE TRIGGER watched_stamp AFTER UPDATE ON watched FOR EACH ROW EXECUTE FUNCTION stamp();
