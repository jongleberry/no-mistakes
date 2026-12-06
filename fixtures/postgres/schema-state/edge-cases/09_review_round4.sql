CREATE TABLE public.do_ret(id int);
DO $$ BEGIN IF false THEN RETURN; END IF; ALTER TABLE public.do_ret ADD COLUMN extra text; END $$;
DO $$ BEGIN IF current_user = 'migration_role' THEN ALTER TABLE public.do_ret ADD COLUMN cond_c text; END IF; END $$;

CREATE TABLE public.nn_tbl(id int CONSTRAINT nn NOT NULL);
ALTER TABLE public.nn_tbl DROP CONSTRAINT nn;

CREATE TABLE public.t_rep(id int);
BEGIN;
CREATE TEMP TABLE t_rep(id int) ON COMMIT DROP;
DROP TABLE t_rep;
CREATE TEMP TABLE t_rep(id int);
COMMIT;
ALTER TABLE t_rep ADD COLUMN temp_only text;

CREATE TABLE public.t_part0(id int);
BEGIN;
CREATE TEMP TABLE t_part(id int) PARTITION BY RANGE (id) ON COMMIT DROP;
CREATE TEMP TABLE t_part0 PARTITION OF t_part FOR VALUES FROM (0) TO (10);
COMMIT;
ALTER TABLE t_part0 ADD COLUMN after_commit text;

CREATE TABLE public.g_root(id int) PARTITION BY RANGE (id);
CREATE TABLE public.g_mid PARTITION OF public.g_root FOR VALUES FROM (0) TO (10) PARTITION BY RANGE (id);
CREATE TABLE public.g_leaf PARTITION OF public.g_mid FOR VALUES FROM (0) TO (5);
ALTER TABLE public.g_root DETACH PARTITION public.g_mid;
DROP TABLE public.g_root;

CREATE VIEW public.v_idx_t_a_idx AS SELECT 1;
CREATE TABLE public.v_idx_t(a int);
CREATE UNIQUE INDEX ON public.v_idx_t(a);

CREATE TABLE public.mv_tbl(id int);
CREATE MATERIALIZED VIEW IF NOT EXISTS public.mv_tbl AS SELECT 1;
DROP TABLE public.mv_tbl;
CREATE TABLE IF NOT EXISTS public.mv_tbl(id int);

CREATE TABLE public.ctas_t AS SELECT 1 AS existing_col;
ALTER TABLE public.ctas_t ADD COLUMN IF NOT EXISTS id int UNIQUE;

CREATE TABLE public.trig_root(id int) PARTITION BY RANGE (id);
CREATE TABLE public.trig_unc PARTITION OF public.trig_root FOR VALUES FROM (0) TO (10);
ALTER TABLE public.trig_root DETACH PARTITION public.trig_unc;
CREATE TRIGGER trg_fn AFTER INSERT ON public.trig_root FOR EACH ROW EXECUTE FUNCTION noop();

SELECT set_config('search_path', 'public' || '', false);
CREATE TEMP TABLE temp_ok(id int);
RESET search_path;
CREATE TABLE public.temp_ok(id int);
DROP TABLE temp_ok;

CREATE SCHEMA s1;
CREATE TABLE s1.parent_fk(id int PRIMARY KEY);
CREATE TABLE public.parent_fk(id int PRIMARY KEY);
CREATE TABLE public.child_fk(id int);
DO $$
BEGIN
  SET LOCAL search_path TO s1, public;
  ALTER TABLE public.child_fk ADD COLUMN pid int REFERENCES parent_fk(id);
END $$;
