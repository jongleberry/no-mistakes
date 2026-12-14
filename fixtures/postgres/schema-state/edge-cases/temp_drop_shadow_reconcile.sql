CREATE TABLE public.items (id integer);
CREATE TEMP TABLE items (id integer);

DO $$
BEGIN
    DROP TABLE pg_temp.items;
EXCEPTION
    WHEN OTHERS THEN
        NULL;
END
$$;

ALTER TABLE items ADD COLUMN extra text;
CREATE VIEW public.item_view AS SELECT * FROM items;

CREATE TABLE public.staged (id integer);
CREATE TEMP TABLE staged (id integer);
DO $$
BEGIN
    IF current_setting('app.drop_staged', true) = 'yes' THEN
        DROP TABLE staged;
        DROP TABLE public.item_view;
    END IF;
END
$$;
ALTER TABLE staged ADD COLUMN flag boolean;
