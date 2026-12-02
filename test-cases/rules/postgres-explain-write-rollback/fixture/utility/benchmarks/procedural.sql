VACUUM (ANALYZE) accounts;
DO $$ BEGIN PERFORM set_config('transaction_read_only', 'off', false); END $$;
EXPLAIN ANALYZE UPDATE accounts SET active = false;
