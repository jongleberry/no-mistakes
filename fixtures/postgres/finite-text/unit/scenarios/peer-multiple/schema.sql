CREATE TABLE a (
  status text
);

CREATE TABLE b (
  status text
);

CREATE TABLE c (
  status text
);

CREATE TABLE d (
  status text
);

ALTER TABLE a ADD CONSTRAINT ck CHECK ((status = ANY (ARRAY['a'::text, 'b'::text])));
ALTER TABLE b ADD CONSTRAINT ck CHECK ((status = ANY (ARRAY['a'::text, 'b'::text])));
ALTER TABLE c ADD CONSTRAINT ck CHECK ((status = ANY (ARRAY['a'::text, 'b'::text])));
ALTER TABLE d ADD CONSTRAINT ck CHECK ((status = ANY (ARRAY['a'::text, 'b'::text])));
