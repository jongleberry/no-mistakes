CREATE TABLE payments (
  currency text,
  status text
);

ALTER TABLE payments ADD CONSTRAINT ck_currency CHECK ((currency = 'USD'::text));
ALTER TABLE payments ADD CONSTRAINT ck_status CHECK ((status = 'open'::text));
