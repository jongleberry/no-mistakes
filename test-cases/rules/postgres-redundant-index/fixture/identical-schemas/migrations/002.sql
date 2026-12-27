RESET search_path;
CREATE TABLE ordinary (id bigint PRIMARY KEY, ref int);
CREATE INDEX ordinary_id ON ordinary (id);
CREATE INDEX ordinary_a ON ordinary (ref);
CREATE INDEX ordinary_b ON ordinary (ref);

SET search_path TO app;
CREATE TABLE t (id bigint PRIMARY KEY, ref int);
CREATE INDEX t_id ON t (id);
CREATE INDEX t_a ON t (ref);
CREATE INDEX t_b ON t (ref);
CREATE TABLE same_name (id bigint PRIMARY KEY, ref int);
CREATE INDEX app_ref ON same_name (ref);

SET search_path TO public;
CREATE TABLE same_name (id bigint, ref int);
CREATE INDEX public_id ON same_name (id);
CREATE INDEX public_ref ON same_name (ref);
