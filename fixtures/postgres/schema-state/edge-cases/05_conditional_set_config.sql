CREATE TABLE before_cond_cfg (id integer PRIMARY KEY);
SELECT pg_catalog.set_config('search_path', 'wrong_schema', false) WHERE false;
CREATE TABLE after_cond_cfg (id integer PRIMARY KEY);
