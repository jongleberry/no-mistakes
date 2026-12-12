CREATE TABLE bills (
  status text
);

CREATE TABLE invoices (
  status text
);

ALTER TABLE bills ADD CONSTRAINT ck CHECK ((status = ANY (ARRAY['a'::text, 'b'::text])));
ALTER TABLE invoices ADD CONSTRAINT ck CHECK ((status = ANY (ARRAY['a'::text, 'b'::text])));
