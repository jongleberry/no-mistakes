CREATE TABLE accounts (id bigint);
CREATE VIEW account_ids AS
SELECT id FROM accounts;
DO $migration$
BEGIN
    IF current_setting('app.drop_view', true) = 'on' THEN
        -- no-mistakes-disable-next-line postgres-explicit-columns: accepted conditional migration branch
        EXECUTE 'DROP VIEW account_ids';
    END IF;
END
$migration$;
