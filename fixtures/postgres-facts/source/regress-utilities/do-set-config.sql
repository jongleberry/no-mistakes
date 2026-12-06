SET default_transaction_isolation = 'read committed';
DO $$ BEGIN PERFORM set_config('default_transaction_isolation', 'serializable', false); END $$;
BEGIN;
SELECT id FROM jobs FOR UPDATE;
COMMIT;
DO $$ DECLARE c CURSOR FOR SELECT set_config('default_transaction_isolation', 'serializable', false); BEGIN PERFORM abs(1); END $$;
