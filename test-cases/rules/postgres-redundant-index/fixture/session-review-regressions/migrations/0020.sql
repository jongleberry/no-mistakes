DISCARD TEMP;
CREATE TABLE public.cd (id integer);
CREATE TEMP TABLE cd (id integer);
DROP TABLE cd CASCADE;
CREATE INDEX cd_i ON cd (id);
