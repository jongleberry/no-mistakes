CREATE TABLE jobs (
  id int,
  a int,
  b int,
  derived int GENERATED ALWAYS AS (a + b) STORED,
  CONSTRAINT jobs_pkey PRIMARY KEY (id),
  CONSTRAINT jobs_derived_key UNIQUE (derived)
);
CREATE TABLE late (id int, a int, derived int GENERATED ALWAYS AS (a + 1) STORED);
ALTER TABLE late ADD CONSTRAINT late_derived_key UNIQUE (derived);
CREATE TABLE renamed (a int, derived int GENERATED ALWAYS AS (a + 1) STORED, CONSTRAINT before_key UNIQUE (derived));
ALTER TABLE renamed RENAME CONSTRAINT before_key TO after_key;
CREATE TABLE dropped (a int, derived int GENERATED ALWAYS AS (a + 1) STORED, CONSTRAINT dropped_key UNIQUE (derived));
ALTER TABLE dropped DROP CONSTRAINT dropped_key;
CREATE TABLE plain (id int PRIMARY KEY, note text);
CREATE TABLE watched (id int, a int, derived int GENERATED ALWAYS AS (a + 1) STORED, CONSTRAINT watched_derived_key UNIQUE (derived));
CREATE TRIGGER watched_bump BEFORE INSERT ON watched FOR EACH ROW EXECUTE FUNCTION bump();
CREATE TABLE auto (id int, a int, derived int GENERATED ALWAYS AS (a + 1) STORED UNIQUE);
