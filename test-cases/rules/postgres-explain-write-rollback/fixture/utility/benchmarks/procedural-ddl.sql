VACUUM (ANALYZE) accounts;
DO $$ BEGIN NULL; CREATE TABLE side_table (id int); END $$;
EXPLAIN ANALYZE UPDATE accounts SET active = false;
