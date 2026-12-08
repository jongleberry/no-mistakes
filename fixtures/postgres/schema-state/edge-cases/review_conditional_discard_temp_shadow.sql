CREATE TABLE public.items (id integer PRIMARY KEY);
CREATE TABLE public.untouched (id integer PRIMARY KEY);
CREATE TEMP TABLE items (id integer PRIMARY KEY);
DO $$
BEGIN
    IF random() < 0.5 THEN
        EXECUTE 'DISCARD TEMP';
    END IF;
END $$;
ALTER TABLE items ADD COLUMN note text;
