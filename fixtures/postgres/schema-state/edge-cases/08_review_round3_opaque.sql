-- Non-literal set_config('search_path', ..., expr) emits Opaque rather than defaulting to false.
CREATE TABLE before_nonlit_cfg (id integer PRIMARY KEY);
SELECT pg_catalog.set_config('search_path', 'wrong_nonlit', true::boolean);
CREATE TABLE after_nonlit_cfg (id integer PRIMARY KEY);

RESET search_path;

-- DROP SEQUENCE CASCADE marks Columns unknown.
CREATE TABLE seq_drop_tbl (id serial PRIMARY KEY);
DROP SEQUENCE seq_drop_tbl_id_seq CASCADE;
