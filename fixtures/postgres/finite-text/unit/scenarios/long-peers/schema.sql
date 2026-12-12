CREATE TABLE t0 (
  status text
);

CREATE TABLE t1 (
  status text
);

CREATE TABLE t2 (
  status text
);

CREATE TABLE t3 (
  status text
);

CREATE TABLE t4 (
  status text
);

CREATE TABLE t5 (
  status text
);

CREATE TABLE t6 (
  status text
);

ALTER TABLE t0 ADD CONSTRAINT ck CHECK ((status = ANY (ARRAY['a'::text, 'b'::text])));
ALTER TABLE t1 ADD CONSTRAINT ck CHECK ((status = ANY (ARRAY['a'::text, 'b'::text])));
ALTER TABLE t2 ADD CONSTRAINT ck CHECK ((status = ANY (ARRAY['a'::text, 'b'::text])));
ALTER TABLE t3 ADD CONSTRAINT ck CHECK ((status = ANY (ARRAY['a'::text, 'b'::text])));
ALTER TABLE t4 ADD CONSTRAINT ck CHECK ((status = ANY (ARRAY['a'::text, 'b'::text])));
ALTER TABLE t5 ADD CONSTRAINT ck CHECK ((status = ANY (ARRAY['a'::text, 'b'::text])));
ALTER TABLE t6 ADD CONSTRAINT ck CHECK ((status = ANY (ARRAY['a'::text, 'b'::text])));
