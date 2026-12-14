CREATE TABLE public.items (id int);
CREATE TEMP TABLE items (id int);
DO $$
BEGIN
    IF pg_is_in_recovery() THEN
        DROP TABLE pg_temp.items;
    END IF;
END
$$;
CREATE TEMP TABLE IF NOT EXISTS items (id int);
ALTER TABLE items ADD COLUMN extra text;
CREATE VIEW item_view AS SELECT id FROM items;
