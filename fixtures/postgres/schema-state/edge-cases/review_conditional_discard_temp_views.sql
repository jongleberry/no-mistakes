CREATE TABLE public.items (id integer PRIMARY KEY);
CREATE TEMP TABLE items (id integer PRIMARY KEY);
DO $$
BEGIN
    IF random() < 0.5 THEN
        EXECUTE 'DISCARD TEMP';
    END IF;
END $$;
CREATE TEMP VIEW temp_item_ids AS SELECT id FROM items;
CREATE TEMP TABLE definite_temp (id integer);
CREATE VIEW definite_temp_view AS SELECT i.id FROM items i JOIN definite_temp d ON i.id = d.id;
CREATE VIEW explicit_temp_view AS SELECT id FROM pg_temp.items;
SET search_path TO public, pg_temp;
CREATE VIEW item_ids AS SELECT i.id FROM items i JOIN public.items p ON i.id = p.id;
