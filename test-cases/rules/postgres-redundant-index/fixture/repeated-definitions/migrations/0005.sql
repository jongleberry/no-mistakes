CREATE OR REPLACE FUNCTION pending_control() RETURNS integer LANGUAGE sql AS $$ SELECT 2 $$;

DO 'BEGIN
    IF EXISTS (SELECT 1 FROM pg_indexes WHERE indexname = ''pending_rebuilt_idx'') THEN
        DROP INDEX pending_rebuilt_idx;
    END IF;
    ALTER INDEX pending_renamed_idx RENAME TO pending_prior_idx;
    EXECUTE ''DROP FUNCTION pending_lookup(integer)'';
END'; CREATE INDEX pending_rebuilt_idx ON pending_items (name);
CREATE INDEX pending_renamed_idx ON pending_items (id);
CREATE FUNCTION pending_lookup(integer) RETURNS integer LANGUAGE sql AS $$ SELECT 2 $$;
CREATE FUNCTION post_barrier_control() RETURNS integer LANGUAGE sql AS $$ SELECT 1 $$;
