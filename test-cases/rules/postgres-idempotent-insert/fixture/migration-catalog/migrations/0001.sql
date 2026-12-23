CREATE TABLE deletions (
  shop_id text NOT NULL,
  ref text NOT NULL,
  files boolean NOT NULL DEFAULT false,
  CONSTRAINT d_pk PRIMARY KEY (shop_id, ref)
);
CREATE TABLE jobs (
  id int,
  a int,
  b int,
  derived int GENERATED ALWAYS AS (a + b) STORED,
  CONSTRAINT jobs_pkey PRIMARY KEY (id),
  CONSTRAINT jobs_derived_key UNIQUE (derived)
);
CREATE TABLE audited (id int PRIMARY KEY, note text);
CREATE FUNCTION stamp() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RETURN NEW; END $$;
CREATE TRIGGER audited_stamp AFTER UPDATE ON audited FOR EACH ROW EXECUTE FUNCTION stamp();
