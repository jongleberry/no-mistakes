CREATE TABLE public.keep_tbl(id int PRIMARY KEY);
DO $$ DECLARE v int; BEGIN SELECT 1 INTO v; END $$;
SELECT 1 AS id INTO public.into_tbl;
SELECT 1 AS id INTO TEMP temp_into;
SELECT 1, 2 INTO a, b;
