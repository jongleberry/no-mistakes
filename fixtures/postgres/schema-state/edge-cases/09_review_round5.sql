CREATE TABLE public.ctas_plain AS SELECT 1 AS existing_col;
ALTER TABLE public.ctas_plain ADD COLUMN IF NOT EXISTS note text;
CREATE TABLE public.ctas_unique AS SELECT 1 AS existing_col;
ALTER TABLE public.ctas_unique ADD COLUMN IF NOT EXISTS code text UNIQUE;

SELECT set_config('search_path', 'public' || '', false);
CREATE TEMP TABLE stale_t(id int);
DROP TABLE stale_t;
RESET search_path;
CREATE TABLE public.stale_t(id int);
DROP TABLE stale_t;

CREATE VIEW public.casc_idx_a_idx AS SELECT 1;
CREATE TABLE public.casc_parent(id int);
CREATE TABLE public.casc_idx(a int);
DROP TABLE public.casc_parent CASCADE;
CREATE UNIQUE INDEX ON public.casc_idx(a);

CREATE TABLE public.arm_ret(id int);
DO $$
BEGIN
  IF true THEN
    RETURN;
    ALTER TABLE public.arm_ret ADD COLUMN dead int;
  ELSE
    ALTER TABLE public.arm_ret ADD COLUMN live int;
  END IF;
  ALTER TABLE public.arm_ret ADD COLUMN after_if int;
END $$;
