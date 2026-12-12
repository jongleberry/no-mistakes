CREATE TABLE archive_invoices (
  status text
);

ALTER TABLE archive_invoices ADD CONSTRAINT ck CHECK ((status = 'old'::text));
