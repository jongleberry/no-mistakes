CREATE SCHEMA external_tx;
CREATE PROCEDURE external_tx.finish_tx() LANGUAGE plpgsql AS $$ BEGIN COMMIT; END $$;
