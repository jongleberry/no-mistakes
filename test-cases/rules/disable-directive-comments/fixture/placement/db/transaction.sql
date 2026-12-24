BEGIN;
-- no-mistakes-disable-file postgres-no-offset: after a statement
--no-mistakes-disable-next-line postgres-no-offset: no space
SELECT id FROM users OFFSET 5;
/* no-mistakes-disable-next-line postgres-no-offset: a block */
SELECT id FROM users OFFSET 5;
COMMIT;
