CREATE SCHEMA billing;
CREATE TABLE billing.invoices (id bigint NOT NULL);
ALTER TABLE billing.invoices ADD CONSTRAINT invoices_pkey PRIMARY KEY (id);
