CREATE TABLE payments (
  currency text
);

ALTER TABLE payments ADD CONSTRAINT ck CHECK ((currency = 'USD'::text));
