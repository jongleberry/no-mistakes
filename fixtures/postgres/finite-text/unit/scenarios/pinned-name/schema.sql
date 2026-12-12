CREATE TABLE accounts (
  status text
);

ALTER TABLE accounts ADD CONSTRAINT ck CHECK ((status = ANY (ARRAY['draft'::text])));
