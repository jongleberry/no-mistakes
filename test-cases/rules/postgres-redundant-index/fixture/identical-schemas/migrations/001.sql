DISCARD TEMP;
SET search_path TO app;
CREATE TABLE recovered (id bigint PRIMARY KEY);
CREATE INDEX recovered_id ON recovered (id);
