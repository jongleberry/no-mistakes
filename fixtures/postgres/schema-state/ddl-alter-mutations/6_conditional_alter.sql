CREATE TABLE type_target (id integer);
CREATE TABLE column_target (id integer);
CREATE TABLE constraint_target (id integer CONSTRAINT positive_id CHECK (id > 0));
CREATE TABLE rename_target (id integer);
CREATE TABLE primary_target (id integer);
CREATE UNIQUE INDEX primary_candidate ON primary_target (id);
CREATE TABLE unique_target (id integer);
CREATE UNIQUE INDEX unique_candidate ON unique_target (id);
CREATE TABLE partition_target (id integer) PARTITION BY RANGE (id);
CREATE TABLE partition_candidate (id integer);
CREATE TABLE inheritance_target (id integer);
CREATE TABLE inheritance_candidate (id integer);
CREATE TABLE untouched (id integer);

DO $conditional$
BEGIN
  IF random() < 0.5 THEN
    EXECUTE 'ALTER TABLE type_target ALTER COLUMN id TYPE bigint';
    EXECUTE 'ALTER TABLE column_target RENAME COLUMN id TO new_id';
    EXECUTE 'ALTER TABLE constraint_target RENAME CONSTRAINT positive_id TO new_check';
    EXECUTE 'ALTER TABLE rename_target RENAME TO renamed';
    EXECUTE 'ALTER TABLE primary_target ADD PRIMARY KEY USING INDEX primary_candidate';
    EXECUTE 'ALTER TABLE unique_target ADD UNIQUE USING INDEX unique_candidate';
    EXECUTE 'ALTER TABLE partition_target ATTACH PARTITION partition_candidate DEFAULT';
    EXECUTE 'ALTER TABLE inheritance_target INHERIT inheritance_candidate';
  END IF;
END
$conditional$;
