CREATE PROCEDURE policy_kinds() LANGUAGE SQL
BEGIN ATOMIC
  CREATE TABLE target (id integer);
  ALTER TABLE target ADD COLUMN value integer;
  CREATE INDEX target_idx ON target (id);
  CREATE VIEW target_view AS SELECT id FROM target;
  TRUNCATE target;
  DROP INDEX target_idx;
  DROP VIEW target_view;
  DROP MATERIALIZED VIEW target_summary;
  START TRANSACTION;
  COMMIT;
  ROLLBACK;
  ABORT;
  SAVEPOINT point;
  ROLLBACK TO SAVEPOINT point;
  RELEASE SAVEPOINT point;
END;
