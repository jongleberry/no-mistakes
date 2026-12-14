CREATE TABLE public.items (id int);
CREATE TEMP VIEW items AS SELECT 1 AS id;
DO $$
BEGIN
    IF pg_is_in_recovery() THEN
        BEGIN
            DROP TABLE IF EXISTS pg_temp.items;
        EXCEPTION
            WHEN wrong_object_type THEN NULL;
        END;
    END IF;
END
$$;
CREATE VIEW item_view AS SELECT id FROM items;
