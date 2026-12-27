SET search_path TO public;
CREATE TABLE scoped (id bigint PRIMARY KEY, ref int);
CREATE INDEX scoped_id ON scoped (id);
CREATE INDEX scoped_a ON scoped (ref);
CREATE INDEX scoped_b ON scoped (ref);
